use crate::{
    browser::{self, Cover},
    project::Project,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use headless_chrome::{Tab, protocol::cdp::Page};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use std::{net::TcpStream, time::Duration};
use tungstenite::{Message, WebSocket};

const FPS: u64 = 30;
fn millis(frames: u64) -> u64 {
    (frames * 1000 + FPS / 2) / FPS
}
const LIMIT: u64 = 180 * FPS;

fn executable(name: &str) -> PathBuf {
    if let Some(path) = std::env::var_os(name.to_uppercase()) {
        return path.into();
    }
    #[cfg(windows)]
    if let Ok(program) = std::env::current_exe()
        && let Some(directory) = program.parent()
    {
        let bundled = directory.join("media-tools").join(format!("{name}.exe"));
        if bundled.is_file() {
            return bundled;
        }
    }
    #[cfg(target_os = "macos")]
    for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
        let path = Path::new(dir).join(name);
        if path.is_file() {
            return path;
        }
    }
    name.into()
}

pub(crate) fn media_command(name: &str) -> Command {
    let command = Command::new(executable(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        // A GUI export starts several console tools per slide. Keep their windows out of the presentation.
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
    #[cfg(not(windows))]
    command
}

#[derive(Deserialize)]
struct Init {
    count: usize,
    address: String,
}
#[derive(Deserialize)]
struct Meta {
    x: f64,
    y: f64,
    notes: String,
}
#[derive(Deserialize)]
struct Frame {
    index: usize,
    audio: Vec<Audio>,
}
#[derive(Deserialize)]
struct Audio {
    id: u64,
    src: String,
    at: f64,
    rate: f64,
    gain: f64,
}
#[derive(Deserialize)]
struct Schedule {
    remaining: f64,
    periods: Vec<u64>,
}

pub(crate) struct Clip {
    pub file: Option<PathBuf>,
    pub first_frame: Vec<u8>,
    pub ms: u64,
}
pub(crate) struct Scene {
    pub entry: Clip,
    pub repeat: Option<Clip>,
    pub auto: bool,
    pub notes: String,
}
pub(crate) struct Recording {
    pub slides: Vec<Scene>,
    pub cover_auto: Option<u64>,
    pub notes: Vec<String>,
}

struct AudioSpan {
    source: Audio,
    first: u64,
    end: u64,
}
struct Encoder {
    child: Child,
    path: PathBuf,
    frames: u64,
    first_frame: Vec<u8>,
    audio: Vec<AudioSpan>,
    last: HashMap<u64, usize>,
}

impl Encoder {
    fn open(path: PathBuf) -> Result<Self> {
        let child = media_command("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "image2pipe",
                "-framerate",
                "30",
                "-vcodec",
                "mjpeg",
                "-i",
                "pipe:0",
                "-an",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "17",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-y",
            ])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context(
                "전체 발표를 녹화하려면 FFmpeg를 설치하거나 FFMPEG에 실행 파일 경로를 지정하세요.",
            )?;
        Ok(Self {
            child,
            path,
            frames: 0,
            first_frame: Vec::new(),
            audio: Vec::new(),
            last: HashMap::new(),
        })
    }
    fn push(&mut self, jpeg: Vec<u8>, sources: Vec<Audio>) -> Result<()> {
        self.child
            .stdin
            .as_mut()
            .context("인코더가 종료됐습니다.")?
            .write_all(&jpeg)?;
        if self.frames == 0 {
            self.first_frame = jpeg;
        }
        for source in sources {
            if let Some(span) = self.last.get(&source.id).map(|i| &mut self.audio[*i]) {
                let expected = span.source.at
                    + (self.frames - span.first) as f64 * span.source.rate / FPS as f64;
                if span.end == self.frames
                    && (source.at - expected).abs() < 0.002
                    && source.src == span.source.src
                    && source.gain == span.source.gain
                    && source.rate == span.source.rate
                {
                    span.end += 1;
                    continue;
                }
            }
            self.last.insert(source.id, self.audio.len());
            self.audio.push(AudioSpan {
                source,
                first: self.frames,
                end: self.frames + 1,
            });
        }
        self.frames += 1;
        Ok(())
    }
    fn finish(mut self, project: &Project, streams: &mut HashMap<PathBuf, bool>) -> Result<Clip> {
        drop(self.child.stdin.take());
        let status = self.child.wait()?;
        if !status.success() {
            use std::io::Read;
            let mut error = String::new();
            if let Some(mut pipe) = self.child.stderr.take() {
                pipe.read_to_string(&mut error)?;
            }
            bail!("장면 인코딩 실패. {error}");
        }
        ensure!(self.frames > 0, "녹화한 프레임이 없습니다.");
        let file = if self.frames == 1 && self.audio.is_empty() {
            None
        } else {
            Some(self.mix(project, streams)?)
        };
        Ok(Clip {
            file,
            first_frame: std::mem::take(&mut self.first_frame),
            ms: millis(self.frames),
        })
    }
    fn mix(&self, project: &Project, streams: &mut HashMap<PathBuf, bool>) -> Result<PathBuf> {
        let mut cmd = media_command("ffmpeg");
        cmd.args(["-nostdin", "-v", "error", "-i"]).arg(&self.path);
        let mut filters = Vec::new();
        for span in &self.audio {
            let file = project.file(&span.source.src)?;
            if !streams.contains_key(&file) {
                let info = media_command("ffprobe")
                    .args([
                        "-v",
                        "error",
                        "-select_streams",
                        "a:0",
                        "-show_entries",
                        "stream=index",
                        "-of",
                        "csv=p=0",
                    ])
                    .arg(&file)
                    .output()
                    .context("오디오 확인에 ffprobe가 필요합니다.")?;
                ensure!(
                    info.status.success(),
                    "오디오를 확인할 수 없습니다. {}",
                    file.display()
                );
                streams.insert(file.clone(), !info.stdout.is_empty());
            }
            if !streams[&file] {
                continue;
            }
            let index = filters.len() + 1;
            let rate = span.source.rate;
            ensure!(
                (0.5..=100.0).contains(&rate),
                "오디오 재생 속도를 지원하지 않습니다. {rate}배"
            );
            ensure!(
                index <= 256,
                "한 장면에서 오디오 재생 구간이 256개를 넘었습니다."
            );
            let duration = (span.end - span.first) as f64 / FPS as f64 * rate;
            cmd.arg("-ss")
                .arg(span.source.at.to_string())
                .arg("-t")
                .arg(duration.to_string())
                .arg("-i")
                .arg(file);
            filters.push(format!("[{index}:a:0]asetpts=PTS-STARTPTS,atempo={rate},volume={},adelay={}:all=1[a{index}]",span.source.gain,millis(span.first)));
        }
        if filters.is_empty() {
            return Ok(self.path.clone());
        }
        let count = filters.len();
        let labels = (1..=count).map(|i| format!("[a{i}]")).collect::<String>();
        filters.push(format!("{labels}amix=inputs={count}:normalize=0,apad[mix]"));
        let out = self.path.with_extension("audio.mp4");
        let output = cmd
            .arg("-filter_complex")
            .arg(filters.join(";"))
            .args([
                "-map", "0:v:0", "-map", "[mix]", "-c:v", "copy", "-c:a", "aac", "-t",
            ])
            .arg((self.frames as f64 / FPS as f64).to_string())
            .args(["-movflags", "+faststart", "-y"])
            .arg(&out)
            .output()?;
        ensure!(
            output.status.success(),
            "오디오 합성 실패. {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(out)
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// A synchronous connection directly to the private tab avoids the browser controller's
// 100 ms event-poll wait on every frame. Asset requests remain on the intercepted session.
struct Frames {
    socket: WebSocket<TcpStream>,
    id: u64,
}
impl Frames {
    fn connect(browser_url: &str, tab: &Tab) -> Result<Self> {
        let mut url = url::Url::parse(browser_url)?;
        let stream = TcpStream::connect((
            url.host_str().context("Chrome 디버깅 호스트가 없습니다.")?,
            url.port().context("Chrome 디버깅 포트가 없습니다.")?,
        ))?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;
        url.set_path(&format!("/devtools/page/{}", tab.get_target_id()));
        let (socket, _) = tungstenite::client(url.as_str(), stream)?;
        Ok(Self { socket, id: 0 })
    }
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.id += 1;
        self.socket.send(Message::text(
            json!({"id":self.id,"method":method,"params":params}).to_string(),
        ))?;
        loop {
            match self.socket.read()? {
                Message::Text(text) => {
                    let mut message: Value = serde_json::from_str(&text)?;
                    if message["id"].as_u64() != Some(self.id) {
                        continue;
                    }
                    if !message["error"].is_null() {
                        bail!("Chrome · {}", message["error"]);
                    }
                    return Ok(message["result"].take());
                }
                Message::Close(_) => bail!("녹화 중 브라우저 연결이 닫혔습니다."),
                _ => {}
            }
        }
    }
    fn eval<T: serde::de::DeserializeOwned>(&mut self, call: &str) -> Result<T> {
        let mut result=self.call("Runtime.evaluate",json!({"expression":format!("window.__pptxMotion.{call}"),"awaitPromise":true,"returnByValue":true,"timeout":30000}))?;
        if let Some(error) = result.get("exceptionDetails") {
            bail!(
                "{}",
                error["exception"]["description"]
                    .as_str()
                    .or(error["text"].as_str())
                    .unwrap_or("장면 스크립트 오류")
            );
        }
        Ok(serde_json::from_value(result["result"]["value"].take())?)
    }
    fn tick(&mut self, frame: u64) -> Result<Frame> {
        self.eval(&format!("tick({})", frame as f64 * 1000.0 / FPS as f64))
    }
    fn shot(&mut self, meta: &Meta, cover: &Cover) -> Result<Vec<u8>> {
        let mut options =
            json!({"format":"jpeg","quality":92,"fromSurface":true,"optimizeForSpeed":true});
        if meta.x != 0.0 || meta.y != 0.0 || cover.width != 1280.0 || cover.height != 720.0 {
            options["clip"] = json!({"x":meta.x,"y":meta.y,"width":cover.width,"height":cover.height,"scale":1.0});
            options["captureBeyondViewport"] = json!(true);
        }
        let result = self.call("Page.captureScreenshot", options)?;
        Ok(BASE64_STANDARD.decode(
            result["data"]
                .as_str()
                .context("녹화 프레임이 비어 있습니다.")?,
        )?)
    }
}
fn repeat_duration(periods: &[u64]) -> (u64, bool) {
    fn gcd(a: u64, b: u64) -> u64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let mut common = 1u64;
    for &p in periods.iter().filter(|p| **p > 0) {
        common = common.saturating_mul(p / gcd(common, p));
    }
    if common <= 60_000 || periods.len() == 1 {
        (common, false)
    } else {
        // shortcut: independent long cycles share one excerpt until we render separate layers.
        let longest = periods.iter().copied().max().unwrap_or(1);
        if longest >= 30_000 {
            (longest, true)
        } else {
            (30_000, true)
        }
    }
}

pub(crate) fn record(
    tab: &Tab,
    browser_url: &str,
    project: &Project,
    cover: &Cover,
    temp: &Path,
    progress: &impl Fn(&str),
) -> Result<Recording> {
    tab.navigate_to("about:blank")?.wait_until_navigated()?;
    tab.call_method(serde_json::from_value::<
        Page::AddScriptToEvaluateOnNewDocument,
    >(
        serde_json::json!({"source":include_str!("motion.js")})
    )?)?;
    let mut frames = Frames::connect(browser_url, tab)?;
    // Chrome restores the capturing CDP session's viewport after a clipped screenshot.
    frames.call("Emulation.setDeviceMetricsOverride", browser::metrics())?;
    browser::navigate(tab, project)?;
    let init: Init = frames.eval("prepare()")?;
    ensure!(
        url::Url::parse(&init.address)?.origin() == project.entry.origin()
            && init.count == cover.scenes,
        "표지와 전체 발표의 장면 목록이 다릅니다."
    );
    let mut streams = HashMap::new();
    let mut recording = Recording {
        slides: Vec::new(),
        cover_auto: None,
        notes: Vec::new(),
    };
    let mut absolute = 0;
    let mut state = frames.tick(absolute)?;
    ensure!(state.index == 0, "첫 장에서 시작하는 HTML이 필요합니다.");
    // Native cover media can play for any length. Follow finite startup effects to catch a timed advance.
    while state.index == 0 && frames.eval::<Schedule>("schedule()")?.remaining > 0.01 {
        ensure!(absolute < LIMIT, "표지 연출이 180초를 넘습니다.");
        absolute += 1;
        state = frames.tick(absolute)?;
    }
    if state.index != 0 {
        recording.cover_auto = Some(millis(absolute));
    } else if frames.eval::<bool>("next()")? {
        state = frames.tick(absolute)?;
    } else {
        ensure!(
            init.count == 1,
            "표지에서 두 번째 장으로 진행할 수 없습니다."
        );
        return Ok(recording);
    }
    let mut steps = 0;
    let mut previous = 0;
    loop {
        let source = state.index;
        if source != previous {
            ensure!(
                source == previous + 1,
                "원본 {}장에서 {}장으로 건너뛰었습니다.",
                previous + 1,
                source + 1
            );
            steps = 0;
        }
        steps += 1;
        ensure!(
            steps <= 32,
            "원본 {}장의 클릭 단계가 32개를 넘습니다.",
            source + 1
        );
        previous = source;
        let label = format!(
            "원본 {} / {}장 · {}번째 단계",
            source + 1,
            init.count,
            steps
        );
        progress(&label);
        let meta: Meta = frames.eval("meta()").with_context(|| label.clone())?;
        let filename = format!("slide-{}", recording.slides.len() + 2);
        let mut entry = Encoder::open(temp.join(format!("{filename}.mp4")))?;
        let mut schedule: Schedule;
        loop {
            entry.push(frames.shot(&meta, cover)?, std::mem::take(&mut state.audio))?;
            schedule = frames.eval("schedule()")?;
            if entry.frames.is_multiple_of(FPS * 5) {
                progress(&format!("{label} · 도입 {}초 녹화", entry.frames / FPS));
            }
            if schedule.remaining <= 0.01 {
                break;
            }
            ensure!(
                entry.frames < LIMIT,
                "{label} · 도입 연출이 180초를 넘습니다."
            );
            absolute += 1;
            state = frames.tick(absolute)?;
            if state.index != source {
                break;
            }
        }
        let entry = entry.finish(project, &mut streams)?;
        let mut repeat = None;
        if state.index == source && !schedule.periods.is_empty() {
            let (duration, approx) = repeat_duration(&schedule.periods);
            if approx {
                recording.notes.push(format!(
                    "원본 {}장 · 주기가 다른 반복 효과를 {:.1}초마다 함께 반복합니다.",
                    source + 1,
                    duration as f64 / 1000.0
                ));
            }
            let count = duration.saturating_mul(FPS).div_ceil(1000).max(1);
            ensure!(count <= LIMIT, "{label} · 반복 구간이 180초를 넘습니다.");
            progress(&format!(
                "{label} · {:.1}초 반복 영상",
                duration as f64 / 1000.0
            ));
            let mut encoder = Encoder::open(temp.join(format!("{filename}-repeat.mp4")))?;
            for offset in 0..count {
                if offset > 0 && offset.is_multiple_of(FPS * 5) {
                    progress(&format!(
                        "{label} · 반복 {} / {:.1}초 녹화",
                        offset / FPS,
                        duration as f64 / 1000.0
                    ));
                }
                absolute += 1;
                state = frames.tick(absolute)?;
                if state.index != source {
                    break;
                }
                encoder.push(frames.shot(&meta, cover)?, std::mem::take(&mut state.audio))?;
            }
            if encoder.frames > 0 {
                repeat = Some(encoder.finish(project, &mut streams)?);
            }
        }
        let auto = state.index != source;
        recording.slides.push(Scene {
            entry,
            repeat,
            auto,
            notes: meta.notes,
        });
        if !auto {
            if !frames.eval::<bool>("next()")? {
                ensure!(
                    source + 1 == init.count,
                    "{label} · 다음 장으로 진행할 수 없습니다."
                );
                break;
            }
            state = frames.tick(absolute)?;
        }
    }
    Ok(recording)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loops_keep_exact_shared_period_or_report_the_seam() {
        assert_eq!(repeat_duration(&[1100, 2200]), (2200, false));
        assert_eq!(repeat_duration(&[6500, 7500, 9000, 10500]), (30000, true));
        assert_eq!(repeat_duration(&[40000]), (40000, false));
    }
}

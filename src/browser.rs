use crate::project::Project;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, prelude::BASE64_STANDARD};
use headless_chrome::{
    Browser, LaunchOptions, Tab,
    browser::{default_executable, tab::RequestPausedDecision},
    protocol::cdp::{Emulation, Fetch, Network, Page, Runtime},
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    env,
    ffi::OsStr,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Debug, Deserialize)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Layer {
    Text {
        text: String,
        #[serde(rename = "box")]
        bounds: Rect,
        font: String,
        size: f64,
        bold: bool,
        italic: bool,
        color: [u8; 3],
        spacing: f64,
        wrap: bool,
    },
    Image {
        src: String,
        #[serde(rename = "box")]
        bounds: Rect,
        crop: [f64; 4],
    },
    Video {
        src: String,
        poster: String,
        #[serde(rename = "box")]
        bounds: Rect,
        crop: [f64; 4],
        autoplay: bool,
        looped: bool,
        volume: f64,
        duration: f64,
    },
}

#[derive(Deserialize)]
pub(crate) struct WebFont {
    pub family: String,
    pub src: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Deserialize)]
pub(crate) struct Cover {
    address: String,
    x: f64,
    y: f64,
    pub width: f64,
    pub height: f64,
    pub scenes: usize,
    pub fonts: Vec<WebFont>,
    pub layers: Vec<Layer>,
}

fn chrome_path(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(binary) = explicit {
        ensure!(
            binary.is_file(),
            "Chromium 실행 파일을 찾을 수 없습니다. {}",
            binary.display()
        );
        return Ok(binary.into());
    }
    if let Ok(binary) = default_executable() {
        return Ok(binary);
    }
    #[cfg(windows)]
    for directory in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(env::var_os)
    {
        for app in [
            "Microsoft/Edge/Application/msedge.exe",
            "Google/Chrome/Application/chrome.exe",
        ] {
            let binary = Path::new(&directory).join(app);
            if binary.is_file() {
                return Ok(binary);
            }
        }
    }
    let cache = env::var_os("PLAYWRIGHT_BROWSERS_PATH")
        .map(PathBuf::from)
        .or_else(|| {
            if cfg!(target_os = "windows") {
                env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("ms-playwright"))
            } else {
                env::var_os("HOME").map(|p| {
                    PathBuf::from(p).join(if cfg!(target_os = "macos") {
                        "Library/Caches/ms-playwright"
                    } else {
                        ".cache/ms-playwright"
                    })
                })
            }
        });
    if let Some(entries) = cache.and_then(|dir| fs::read_dir(dir).ok()) {
        let mut builds: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let revision = e
                    .file_name()
                    .to_str()?
                    .strip_prefix("chromium-")?
                    .parse::<u32>()
                    .ok()?;
                Some((revision, e.path()))
            })
            .collect();
        builds.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        for (_, build) in builds {
            for name in [
                "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
                "chrome-mac-x64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
                "chrome-mac/Chromium.app/Contents/MacOS/Chromium",
                "chrome-linux64/chrome",
                "chrome-linux/chrome",
                "chrome-win64/chrome.exe",
                "chrome-win/chrome.exe",
            ] {
                let binary = build.join(name);
                if binary.is_file() {
                    return Ok(binary);
                }
            }
        }
    }
    bail!(
        "Chrome 또는 Edge를 설치하거나 CHROME 환경 변수에 브라우저 실행 파일의 경로를 지정하세요."
    )
}

fn header(name: &str, value: impl Into<String>) -> Fetch::HeaderEntry {
    Fetch::HeaderEntry {
        name: name.into(),
        value: value.into(),
    }
}

// Chrome asks for large videos in byte ranges. Limit each partial response while retaining seek support.
fn range(value: &str, len: u64) -> Option<(u64, u64)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if len == 0 {
        return None;
    }
    let (start, end) = if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        (len.saturating_sub(suffix), len - 1)
    } else {
        let start: u64 = start.parse().ok()?;
        (
            start,
            if end.is_empty() {
                len - 1
            } else {
                end.parse::<u64>().ok()?.min(len - 1)
            },
        )
    };
    (start <= end).then(|| (start, end.min(start.saturating_add(2 * 1024 * 1024 - 1))))
}

fn serve(
    project: &Project,
    request: &Network::Request,
) -> Result<(u32, Vec<Fetch::HeaderEntry>, Vec<u8>)> {
    ensure!(
        matches!(request.method.as_str(), "GET" | "HEAD"),
        "읽기 요청만 지원합니다."
    );
    let path = project.file(&request.url)?;
    let mut file = fs::File::open(&path)?;
    let size = file.metadata()?.len();
    let mut headers = vec![
        header(
            "Content-Type",
            mime_guess::from_path(&path)
                .first_or_octet_stream()
                .to_string(),
        ),
        header("Accept-Ranges", "bytes"),
        header(
            "Content-Security-Policy",
            "sandbox allow-scripts allow-same-origin; default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self' data:; font-src 'self' data:; connect-src 'self'; frame-src 'none'; object-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'self'",
        ),
    ];
    let requested_range = request
        .headers
        .0
        .as_ref()
        .and_then(|h| h.as_object())
        .and_then(|h| {
            h.iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("Range"))
        })
        .and_then(|(_, value)| value.as_str());
    let (status, count) = if let Some(value) = requested_range {
        let Some((first, last)) = range(value, size) else {
            headers.push(header("Content-Range", format!("bytes */{size}")));
            return Ok((416, headers, Vec::new()));
        };
        file.seek(SeekFrom::Start(first))?;
        headers.push(header(
            "Content-Range",
            format!("bytes {first}-{last}/{size}"),
        ));
        (206, last - first + 1)
    } else {
        (200, size)
    };
    headers.push(header("Content-Length", count.to_string()));
    let mut bytes = Vec::new();
    if request.method != "HEAD" {
        file.take(count).read_to_end(&mut bytes)?;
    }
    Ok((status, headers, bytes))
}

pub(crate) fn metrics() -> serde_json::Value {
    serde_json::json!({"width":1280,"height":720,"screenWidth":1280,"screenHeight":720,"deviceScaleFactor":1.0,"mobile":false})
}

pub(crate) fn with_tab<T>(
    project: &Project,
    chrome: Option<&Path>,
    run: impl FnOnce(&Tab, &str) -> Result<T>,
) -> Result<T> {
    let mut options = LaunchOptions::default_builder();
    options
        .path(Some(chrome_path(chrome)?))
        .sandbox(true)
        .enable_gpu(true)
        .window_size(Some((1280, 720)))
        .idle_browser_timeout(Duration::from_secs(300))
        .args(vec![
            OsStr::new("--autoplay-policy=no-user-gesture-required"),
            OsStr::new("--proxy-bypass-list=<-loopback>"),
            OsStr::new("--disable-background-networking"),
        ])
        .proxy_server(Some("http://127.0.0.1:9"));
    let browser =
        Browser::new(options.build()?).context("격리된 Chromium을 시작할 수 없습니다.")?;
    let tab = browser.new_tab()?;
    tab.set_default_timeout(Duration::from_secs(30));
    tab.call_method(serde_json::from_value::<Emulation::SetDeviceMetricsOverride>(metrics())?)?;
    let scope = project.clone();
    let missing = Arc::new(Mutex::new(BTreeSet::<String>::new()));
    let missing_for_request = Arc::clone(&missing);
    tab.enable_request_interception(Arc::new(
        move |_, _, event: Fetch::events::RequestPausedEvent| {
            let params = event.params;
            let (code, headers, body) = match serve(&scope, &params.request) {
                Ok(response) => response,
                Err(error) => {
                    if matches!(
                        params.resource_Type,
                        Network::ResourceType::Stylesheet
                            | Network::ResourceType::Script
                            | Network::ResourceType::Font
                    ) {
                        missing_for_request
                            .lock()
                            .unwrap()
                            .insert(format!("{error:#}"));
                    }
                    (404, Vec::new(), Vec::new())
                }
            };
            RequestPausedDecision::Fulfill(Fetch::FulfillRequest {
                request_id: params.request_id,
                response_code: code,
                response_headers: Some(headers),
                binary_response_headers: None,
                body: Some(BASE64_STANDARD.encode(body)),
                response_phrase: None,
            })
        },
    ))?;
    tab.enable_fetch(None, None)?;
    let result = run(&tab, &browser.get_ws_url())?;
    let missing = missing.lock().unwrap();
    ensure!(
        missing.is_empty(),
        "필요한 리소스를 열 수 없습니다.\n{}",
        missing.iter().cloned().collect::<Vec<_>>().join("\n")
    );
    Ok(result)
}

pub(crate) fn navigate(tab: &Tab, project: &Project) -> Result<Page::FrameId> {
    let navigation = tab.call_method(serde_json::from_value::<Page::Navigate>(
        serde_json::json!({
            "url": project.entry.as_str()
        }),
    )?)?;
    if let Some(error) = navigation.error_text {
        bail!("시작 HTML을 열 수 없습니다. {error}");
    }
    Ok(navigation.frame_id)
}

pub(crate) fn evaluate<T: DeserializeOwned>(
    tab: &Tab,
    expression: &str,
    context: Option<Runtime::ExecutionContextId>,
) -> Result<T> {
    let result = tab.call_method(serde_json::from_value::<Runtime::Evaluate>(serde_json::json!({
        "expression": expression, "contextId": context, "awaitPromise": true, "returnByValue": true, "timeout": 30000
    }))?)?;
    if let Some(error) = result.exception_details {
        bail!(
            "{}",
            error
                .exception
                .and_then(|e| e.description)
                .unwrap_or(error.text)
        );
    }
    Ok(serde_json::from_value(
        result
            .result
            .value
            .context("브라우저 응답이 비어 있습니다.")?,
    )?)
}

pub(crate) fn capture(tab: &Tab, project: &Project) -> Result<(Cover, Vec<u8>)> {
    let frame = navigate(tab, project)?;
    // Read the rendered DOM with clean browser APIs. The page's own JS has a different global object.
    let world = tab.call_method(Page::CreateIsolatedWorld {
        frame_id: frame,
        world_name: Some("Cover export".into()),
        grant_univeral_access: None,
    })?;
    let cover: Cover = evaluate(
        tab,
        include_str!("cover.js"),
        Some(world.execution_context_id),
    )
    .context("표지 개체를 읽을 수 없습니다.")?;
    ensure!(
        url::Url::parse(&cover.address)?.origin() == project.entry.origin(),
        "HTML이 로컬 프로젝트 밖으로 이동했습니다."
    );
    let clip = Page::Viewport {
        x: cover.x,
        y: cover.y,
        width: cover.width,
        height: cover.height,
        scale: 1.0,
    };
    let background = tab.capture_screenshot(
        Page::CaptureScreenshotFormatOption::Png,
        None,
        Some(clip),
        true,
    )?;
    Ok((cover, background))
}

#[cfg(test)]
mod tests {
    use super::range;
    #[test]
    fn media_ranges_support_seeking_and_eof() {
        assert_eq!(range("bytes=2-300", 12), Some((2, 11)));
        assert_eq!(range("bytes=-3", 12), Some((9, 11)));
        assert_eq!(range("bytes=9-", 12), Some((9, 11)));
        assert_eq!(range("bytes=12-", 12), None);
        assert_eq!(range("bytes=0-", 0), None);
        assert_eq!(
            range("bytes=0-", 10_000_000),
            Some((0, 2 * 1024 * 1024 - 1))
        );
    }
}

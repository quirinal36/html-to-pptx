use anyhow::{Context, Result};
use rpptx::Presentation;
use std::{fs, path::Path, process::Command};

fn corner_pixel(path: &Path, seek: &[&str]) -> Result<Vec<u8>> {
    let frame = Command::new("ffmpeg")
        .args(["-v", "error"])
        .args(seek)
        .arg("-i")
        .arg(path)
        .args([
            "-vf",
            "crop=16:16:iw-16:ih-16,scale=1:1,format=rgb24",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .output()?;
    assert!(frame.status.success() && frame.stdout.len() == 3);
    Ok(frame.stdout)
}

#[test]
#[ignore = "uses real Chromium, ffmpeg and ffprobe"]
fn motion_export_preserves_auto_advance_click_reveal_loop_and_audio() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let audio = dir.path().join("sound.wav");
    let tone = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.4",
        ])
        .arg(&audio)
        .status()?;
    assert!(tone.success());
    let html = dir.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><meta charset="utf-8"><style>
    *{margin:0}.deck,section{width:100vw;height:100vh}.deck{position:relative}section{position:absolute;inset:0;display:none;background:white}
    section:nth-child(2){background:rgb(20,200,100)}.on{display:block}#details{visibility:hidden}.open #details{visibility:visible}.open{animation:intro .2s linear both}.open b{animation:pulse .3s infinite alternate}@keyframes pulse{to{opacity:.5}}@keyframes intro{from{background:navy}to{background:white}}
    </style><main class="deck" data-at="0"><section class="on"><h1>표지</h1></section><section><p>10프레임 장면</p><audio src="sound.wav"></audio></section>
    <section><h2>마지막 장</h2><b id="details">클릭으로 공개</b></section></main><script>
    const deck=document.querySelector('main'),slides=[...deck.children],sound=document.querySelector('audio');
    function show(i){slides[+deck.dataset.at].classList.remove('on');deck.dataset.at=i;slides[i].classList.add('on');
      if(i===1){slides[i].animate([{backgroundColor:"rgb(230,35,60)"},{backgroundColor:"rgb(20,200,100)"}],{duration:160,fill:"both"});sound.play();setTimeout(()=>{sound.pause();show(2)},333.3);}}
    addEventListener('keydown',e=>{if(e.key!=='ArrowRight')return;e.preventDefault();
      const i=+deck.dataset.at;if(i<2)show(i+1);else if(!slides[2].classList.contains('open'))slides[2].classList.add('open')});
    </script>"#,
    )?;
    let output = dir.path().join("result.pptx");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_html-to-pptx"))
            .arg(&html)
            .args(["--full", "--replace", "-o"])
            .arg(&output)
            .output()
    };
    let result = run()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let previous = fs::read(&output)?;
    let deck = Presentation::from_bytes(&previous)?;
    assert_eq!(deck.len(), 4);
    assert!(deck.validate().is_empty());
    let movie = deck.media(1)?;
    assert_eq!(movie.len(), 1);
    let mp4 = dir.path().join("exported.mp4");
    fs::write(
        &mp4,
        deck.extract_media(1, movie[0].shape_id)?
            .context("missing movie bytes")?,
    )?;
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(&mp4)
        .output()?;
    assert!(probe.status.success());
    let codecs = String::from_utf8(probe.stdout)?;
    assert!(
        codecs.contains("h264") && codecs.contains("aac"),
        "{codecs}"
    );
    let opening = corner_pixel(&mp4, &[])?;
    let ending = corner_pixel(&mp4, &["-sseof", "-0.05"])?;
    assert!(opening[0] > 205 && opening[1] < 50, "{opening:?}");
    assert!(ending[0] < 40 && ending[1] > 180, "{ending:?}");
    let base_id = deck
        .slide(1)
        .unwrap()
        .shape(0)
        .unwrap()
        .non_visual_id()
        .unwrap();
    let base = deck.picture_image(1, base_id)?.bytes;
    assert_eq!(base, deck.picture_image(1, movie[0].shape_id)?.bytes);
    let jpg = dir.path().join("opening.jpg");
    fs::write(&jpg, base)?;
    assert!(
        corner_pixel(&jpg, &[])?
            .iter()
            .zip(&opening)
            .all(|(p, q)| p.abs_diff(*q) < 8)
    );
    let audible = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&mp4)
        .args(["-map", "0:a:0", "-f", "s16le", "pipe:1"])
        .output()?;
    assert!(audible.status.success());
    assert!(
        audible
            .stdout
            .chunks_exact(2)
            .any(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 100)
    );
    let timed = String::from_utf8(deck.slide_xml(1)?)?;
    let timed = roxmltree::Document::parse(&timed)?;
    assert!(
        timed
            .descendants()
            .any(|n| n.attribute("advTm") == Some("333"))
    );
    let still = String::from_utf8(deck.slide_xml(2)?)?;
    assert!(!still.contains("advTm="));
    let reveal = String::from_utf8(deck.slide_xml(3)?)?;
    assert!(
        reveal.contains("repeatCount=\"indefinite\"") && reveal.contains("ppaction://hlinksldjump")
    );
    assert!(
        deck.slide(3)
            .unwrap()
            .notes_text()
            .unwrap_or_default()
            .contains("클릭으로 공개")
    );
    let tracks = deck.media(3)?;
    assert_eq!(tracks.len(), 2);
    let timing = roxmltree::Document::parse(&reveal)?;
    for (index, media) in timing
        .descendants()
        .filter(|n| n.tag_name().name() == "cMediaNode")
        .enumerate()
    {
        let target = media
            .descendants()
            .find_map(|n| n.attribute("spid"))
            .unwrap()
            .parse::<u32>()?;
        assert_eq!(target, tracks[index].shape_id);
        let start = media
            .descendants()
            .find_map(|n| n.attribute("delay"))
            .unwrap()
            .parse::<u64>()?;
        assert_eq!(start == 0, index == 0);
        assert_eq!(
            media.attribute("showWhenStopped"),
            Some(if index == 0 { "1" } else { "0" })
        );
    }
    let png = dir.path().join("delayed.png");
    fs::write(&png, deck.picture_image(3, tracks[1].shape_id)?.bytes)?;
    let rgba = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(png)
        .args(["-pix_fmt", "rgba", "-f", "rawvideo", "pipe:1"])
        .output()?;
    assert!(rgba.status.success() && rgba.stdout == [0, 0, 0, 0]);
    for i in 0..deck.len() {
        let xml = String::from_utf8(deck.slide_xml(i)?)?;
        let doc = roxmltree::Document::parse(&xml)?;
        assert!(
            doc.descendants()
                .any(|n| n.attribute("advClick") == Some("1"))
        );
        assert!(
            !doc.descendants()
                .any(|n| n.attribute("nodeType") == Some("mainSeq")
                    || matches!(n.attribute("evt"), Some("onNext" | "onPrev" | "onClick")))
        );
        let nav = doc
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "hlinkClick")
            .collect::<Vec<_>>();
        assert_eq!(nav.len(), if i + 1 == deck.len() { 1 } else { 2 });
        for link in nav {
            assert!(
                link.attribute((
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
                    "id"
                ))
                .is_some_and(|s| !s.is_empty())
            );
            let shape = link.parent_element().unwrap();
            let target = if shape.attribute("name") == Some("다음") {
                i + 1
            } else {
                i.saturating_sub(1)
            };
            assert_eq!(
                deck.shape_target_slide(i, shape.attribute("id").unwrap().parse()?)?,
                Some(target)
            );
        }
    }
    fs::remove_file(audio)?;
    let missing = run()?;
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("sound.wav"));
    assert_eq!(fs::read(output)?, previous);
    Ok(())
}

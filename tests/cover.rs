use anyhow::{Context, Result};
use base64::{Engine, prelude::BASE64_STANDARD};
use rpptx::Presentation;
use std::{fs, process::Command};

#[test]
#[ignore = "uses a real Chromium browser, ffmpeg and ffprobe"]
fn export_real_media_and_keep_previous_output_when_a_source_disappears() -> Result<()> {
    let project = tempfile::tempdir()?;
    let assets = project.path().join("공유 자산");
    let pages = project.path().join("발표");
    fs::create_dir(&assets)?;
    fs::create_dir(&pages)?;
    let mp4 = assets.join("clip.mp4");
    let status = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=32x24:r=4",
            "-t",
            "0.5",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-an",
        ])
        .arg(&mp4)
        .status()?;
    assert!(status.success(), "ffmpeg fixture");
    fs::write(assets.join("icon.png"), BASE64_STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAIAAAASFvFNAAAAFElEQVR4nGO8FBDFAAZMEIqBgQEAG2wBgBzs93AAAAAASUVORK5CYII=")?)?;
    let html = pages.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><meta charset="utf-8"><style>
        *{margin:0}section{width:640px;height:360px}video{width:80px;height:60px}img{width:12px;height:12px}
        </style><main class="deck"><section><h1>연습 &amp; 발표</h1>
        <video autoplay muted loop poster="../공유%20자산/icon.png"><source src="../공유%20자산/clip.mp4"></video>
        <video src="../공유%20자산/clip.mp4" muted></video><img src="../공유%20자산/icon.png">
        </section><section><h1>두 번째 장</h1></section></main>"#,
    )?;
    let output = project.path().join("result.pptx");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_html-to-pptx"))
            .arg(&html)
            .arg("--root")
            .arg(project.path())
            .arg("--output")
            .arg(&output)
            .arg("--replace")
            .output()
    };
    let success = run()?;
    assert!(
        success.status.success(),
        "{}",
        String::from_utf8_lossy(&success.stderr)
    );
    let before = fs::read(&output)?;
    let deck = Presentation::from_bytes(&before)?;
    assert_eq!(deck.len(), 1);
    assert!(deck.validate().is_empty());
    let media = deck.media(0)?;
    assert_eq!(media.len(), 2);
    let expected = fs::read(&mp4)?;
    for video in &media {
        assert_eq!(
            deck.extract_media(0, video.shape_id)?.as_deref(),
            Some(expected.as_slice())
        );
    }
    let xml = String::from_utf8(deck.slide_xml(0)?)?;
    let doc = roxmltree::Document::parse(&xml)?;
    let nodes: Vec<_> = doc.descendants().filter(|n| n.is_element()).collect();
    assert!(nodes.iter().any(|n| n.text() == Some("연습 & 발표")));
    assert!(!nodes.iter().any(|n| n.text() == Some("두 번째 장")));
    for value in ["tmRoot", "interactiveSeq"] {
        assert!(nodes.iter().any(|n| n.attribute("nodeType") == Some(value)));
    }
    assert!(
        !nodes
            .iter()
            .any(|n| n.attribute("nodeType") == Some("mainSeq"))
    );
    let click = nodes
        .iter()
        .find(|n| n.attribute("evt") == Some("onClick"))
        .unwrap();
    assert_eq!(
        click
            .descendants()
            .find_map(|n| n.attribute("spid"))
            .unwrap()
            .parse::<u32>()?,
        media[1].shape_id
    );
    let starts: Vec<_> = nodes
        .iter()
        .filter(|n| n.tag_name().name() == "cMediaNode")
        .map(|n| n.descendants().find_map(|e| e.attribute("delay")).unwrap())
        .collect();
    assert_eq!(starts, ["0", "indefinite"]);
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.attribute("repeatCount") == Some("indefinite"))
            .count(),
        1
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.attribute("cmd") == Some("playFrom(0.0)"))
            .count(),
        1
    );
    fs::remove_file(mp4)?;
    let failed = run()?;
    assert!(!failed.status.success());
    assert!(std::str::from_utf8(&failed.stderr)?.contains("clip.mp4"));
    assert_eq!(
        fs::read(output).context("previous output survived")?,
        before
    );
    Ok(())
}

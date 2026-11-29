//! Local HTML to PowerPoint exporter.
mod browser;
mod motion;
mod powerpoint;
mod project;

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{io::Write, path::Path};

#[derive(Debug, Default, Serialize)]
pub struct ExportReport {
    pub source_scenes: usize,
    pub slides: usize,
    pub motion_notes: Vec<String>,
    pub text_boxes: usize,
    pub images: usize,
    pub videos: usize,
    pub embedded_fonts: usize,
    pub font_notes: Vec<String>,
}

/// Saves the first HTML scene as a self-contained slide. The destination is changed only
/// after the generated package has passed its checks.
pub fn export_cover(
    html: &Path,
    root: Option<&Path>,
    output: &Path,
    chrome: Option<&Path>,
    replace: bool,
) -> Result<ExportReport> {
    export(html, root, output, chrome, replace, false, |_| {})
}

/// Export the whole presentation or its editable first slide, preserving an existing output on failure.
pub fn export(
    html: &Path,
    root: Option<&Path>,
    output: &Path,
    chrome: Option<&Path>,
    replace: bool,
    full: bool,
    progress: impl Fn(&str),
) -> Result<ExportReport> {
    ensure!(
        output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pptx")),
        "출력 파일 이름은 .pptx로 끝나야 합니다."
    );
    ensure!(
        replace || !output.exists(),
        "같은 이름의 파일이 있습니다. 다른 이름으로 저장하세요. {}",
        output.display()
    );
    let directory = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut pending = tempfile::NamedTempFile::new_in(directory)
        .context("저장 폴더에 임시 파일을 만들 수 없습니다.")?;
    let project = project::Project::open(html, root)?;
    progress("표지의 글자·그림·영상을 읽는 중");
    let (bytes, report) = browser::with_tab(&project, chrome, |tab, browser_url| {
        let (cover, background) = browser::capture(tab, &project)?;
        let temp = tempfile::tempdir()?;
        let recording = if full {
            Some(motion::record(
                tab,
                browser_url,
                &project,
                &cover,
                temp.path(),
                &progress,
            )?)
        } else {
            None
        };
        progress("PowerPoint 파일 작성 및 검사 중");
        powerpoint::build(&project, cover, &background, recording)
    })?;
    pending.write_all(&bytes)?;
    pending.as_file().sync_all()?;
    if replace {
        pending.persist(output)?;
    } else {
        pending.persist_noclobber(output)?;
    }
    Ok(report)
}

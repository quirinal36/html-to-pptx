use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    version,
    about = "로컬 HTML 발표를 영상과 함께 PowerPoint로 저장합니다."
)]
struct Args {
    /// 시작 HTML 파일
    html: PathBuf,
    /// 이미지·영상·폰트를 포함하는 프로젝트 폴더 (기본값은 HTML의 폴더)
    #[arg(long)]
    root: Option<PathBuf>,
    /// 저장할 .pptx 경로
    #[arg(short, long)]
    output: PathBuf,
    /// Chrome 또는 Edge 실행 파일
    #[arg(long)]
    chrome: Option<PathBuf>,
    /// 표지와 이후 모든 장면 및 클릭 단계를 저장
    #[arg(long)]
    full: bool,
    /// 같은 이름의 PPTX를 변환 성공 후 교체
    #[arg(long)]
    replace: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let report = html_to_pptx::export(
        &args.html,
        args.root.as_deref(),
        &args.output,
        args.chrome.as_deref(),
        args.replace,
        args.full,
        |message| eprintln!("{message}"),
    )?;
    println!(
        "{} 저장 완료\n원본 {}장 → PPTX {}장 · 표지 글상자 {}개 · 표지 그림 {}개 · 내장 영상 {}개 · 내장 글꼴 {}개",
        args.output.display(),
        report.source_scenes,
        report.slides,
        report.text_boxes,
        report.images,
        report.videos,
        report.embedded_fonts
    );
    for note in report.font_notes.into_iter().chain(report.motion_notes) {
        eprintln!("{note}");
    }
    Ok(())
}

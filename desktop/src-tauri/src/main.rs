#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use html_to_pptx::ExportReport;
use std::path::PathBuf;
use tauri::ipc::Channel;

#[tauri::command]
async fn export_presentation(
    html: PathBuf,
    root: Option<PathBuf>,
    output: PathBuf,
    full: bool,
    progress: Channel<String>,
) -> Result<ExportReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // The native Save dialog confirms replacement of an existing destination.
        html_to_pptx::export(
            &html,
            root.as_deref(),
            &output,
            None,
            true,
            full,
            |message| {
                let _ = progress.send(message.to_owned());
            },
        )
        .map_err(|error| format!("{error:#}"))
    })
    .await
    .map_err(|error| error.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![export_presentation])
        .run(tauri::generate_context!())
        .expect("데스크톱 앱을 시작할 수 없습니다.");
}

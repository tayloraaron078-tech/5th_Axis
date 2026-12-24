#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop shell. All work happens in helix-core; this file only passes calls and files through.
use serde_json::Value;
use std::path::PathBuf;
use tauri::Manager;

/// Runs off the UI thread: planning a job can take a second or two.
#[tauri::command]
async fn call(cmd: String, args: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        std::panic::catch_unwind(|| helix_core::api::call(&cmd, &args))
            .unwrap_or_else(|_| Err("Internal error. Please keep this project file; it shows how to repeat the problem.".into()))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn is_project(p: &str) -> bool {
    [".hforge", ".cfg"].iter().any(|e| p.to_lowercase().ends_with(e))
}

/// Text files the app may read: projects, and Klipper configurations for the comparison.
#[tauri::command]
fn read_text(path: String) -> Result<String, String> {
    if !is_project(&path) {
        return Err("Only .hforge and .cfg files can be opened.".into());
    }
    std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
fn write_project(path: String, text: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".hforge") {
        return Err("Projects are saved as .hforge files.".into());
    }
    let tmp = format!("{path}.part");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
fn default_folder(app: tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().document_dir().map(|d| d.join("HelixForge")).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![call, read_text, write_project, default_folder])
        .run(tauri::generate_context!())
        .expect("HelixForge could not start");
}

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use sha1::{Digest, Sha1};
use tauri::{AppHandle, Manager, State};

const NOTES_EXT: &str = ".pwn";
const DATABASES_EXT: &str = ".pdb";
const ASSETS_DIR: &str = "assets";

pub struct WorkspaceState {
    path: Mutex<PathBuf>,
}

impl WorkspaceState {
    fn ensure_path(&self) -> PathBuf {
        let path = self.path.lock().unwrap().clone();
        if !path.exists() {
            let _ = fs::create_dir_all(&path);
        }
        path
    }
}

fn workspace_dir() -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join("Pulsar Workspace"))
        .unwrap_or_else(|| PathBuf::from("Pulsar Workspace"))
}

fn read_json_files(ext: &str, dir: &Path) -> Vec<serde_json::Value> {
    let mut items = Vec::new();

    if !dir.exists() {
        return items;
    }

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return items,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some(&ext[1..]) {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
                    items.push(value);
                }
            }
        }
    }

    items
}

fn atomic_write_json(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let temp_path = path.with_extension("tmp");
    {
        let mut file = fs::File::create(&temp_path).map_err(|e| e.to_string())?;
        file.write_all(raw.as_bytes()).map_err(|e| e.to_string())?;
    }
    fs::rename(&temp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn detect_mime(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

#[tauri::command]
fn get_workspace_path(state: State<'_, WorkspaceState>) -> String {
    state.ensure_path().to_string_lossy().to_string()
}

#[tauri::command]
fn get_all_notes(state: State<'_, WorkspaceState>) -> Vec<serde_json::Value> {
    read_json_files(NOTES_EXT, &state.ensure_path())
}

#[tauri::command]
fn save_note(state: State<'_, WorkspaceState>, note: serde_json::Value) -> Result<(), String> {
    let id = note
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or("note.id is required")?;
    let path = state.ensure_path().join(format!("{}{}", id, NOTES_EXT));
    atomic_write_json(&path, &note)
}

#[tauri::command]
fn delete_note(state: State<'_, WorkspaceState>, note_id: String) -> Result<(), String> {
    let path = state.ensure_path().join(format!("{}{}", note_id, NOTES_EXT));
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn get_all_databases(state: State<'_, WorkspaceState>) -> Vec<serde_json::Value> {
    read_json_files(DATABASES_EXT, &state.ensure_path())
}

#[tauri::command]
fn save_database(
    state: State<'_, WorkspaceState>,
    database: serde_json::Value,
) -> Result<(), String> {
    let id = database
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or("database.id is required")?;
    let path = state.ensure_path().join(format!("{}{}", id, DATABASES_EXT));
    atomic_write_json(&path, &database)
}

#[tauri::command]
fn delete_database(
    state: State<'_, WorkspaceState>,
    database_id: String,
) -> Result<(), String> {
    let path = state
        .ensure_path()
        .join(format!("{}{}", database_id, DATABASES_EXT));
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn save_asset(
    state: State<'_, WorkspaceState>,
    filename: String,
    _mime_type: String,
    buffer: Vec<u8>,
) -> Result<String, String> {
    let workspace = state.ensure_path();
    let assets_dir = workspace.join(ASSETS_DIR);
    if !assets_dir.exists() {
        fs::create_dir_all(&assets_dir).map_err(|e| e.to_string())?;
    }

    let hash = format!("{:x}", Sha1::digest(&buffer));
    let ext = Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();
    let asset_filename = format!("{}{}", hash, ext);
    let asset_path = assets_dir.join(&asset_filename);

    if !asset_path.exists() {
        fs::write(&asset_path, &buffer).map_err(|e| e.to_string())?;
    }

    Ok(asset_filename)
}

#[tauri::command]
fn get_asset_data_url(
    state: State<'_, WorkspaceState>,
    asset_id: String,
) -> Result<Option<String>, String> {
    let workspace = state.ensure_path();
    let asset_path = workspace.join(ASSETS_DIR).join(&asset_id);

    if !asset_path.exists() {
        return Ok(None);
    }

    let buffer = fs::read(&asset_path).map_err(|e| e.to_string())?;
    let ext = asset_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();
    let mime = detect_mime(&ext);
    let base64 = BASE64.encode(&buffer);

    Ok(Some(format!("data:{};base64,{}", mime, base64)))
}

fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
        let _ = window.unminimize();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main_window(app);
        }))
        .setup(|app| {
            let workspace = workspace_dir();
            let _ = fs::create_dir_all(&workspace);

            app.manage(WorkspaceState {
                path: Mutex::new(workspace),
            });

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_workspace_path,
            get_all_notes,
            save_note,
            delete_note,
            get_all_databases,
            save_database,
            delete_database,
            save_asset,
            get_asset_data_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

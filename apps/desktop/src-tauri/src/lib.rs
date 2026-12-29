// SA-059 (M6): Tauri 2 desktop shell for Sanad Arc.
//
// The shell wraps the exact same web application (apps/web) that ships
// to GitHub Pages — one UI, one Rust/WASM core, one Command Bus. The
// native layer only adds what a browser cannot: real file dialogs for
// the native `.sanad` project format, a native menu/window, and OS
// file association. No engineering logic lives here.

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct OpenedFile {
    path: String,
    text: String,
}

/// Native open dialog filtered to Sanad project files, then read the
/// chosen file as UTF-8 text. Returns `None` when the user cancels.
/// The frontend still verifies the SA-057 envelope/checksum.
#[tauri::command]
async fn open_sanad_file(app: tauri::AppHandle) -> Result<Option<OpenedFile>, String> {
    let app2 = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app2.dialog()
            .file()
            .set_title("Open Sanad Arc project")
            .add_filter("Sanad Arc project", &["sanad", "json"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .into_path()
        .map_err(|e| format!("invalid path: {e}"))?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok(Some(OpenedFile {
        path: path.display().to_string(),
        text,
    }))
}

/// Native save dialog (default name `<project>.sanad`), then write the
/// SA-057 envelope text the frontend produced. Returns the saved path,
/// or `None` when the user cancels.
#[tauri::command]
async fn save_sanad_file(
    app: tauri::AppHandle,
    default_name: String,
    text: String,
) -> Result<Option<String>, String> {
    let app2 = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app2.dialog()
            .file()
            .set_title("Save Sanad Arc project")
            .set_file_name(&default_name)
            .add_filter("Sanad Arc project", &["sanad"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .into_path()
        .map_err(|e| format!("invalid path: {e}"))?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

fn build_menu(app: &tauri::AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "menu-open", "Open Project…", true, Some("CmdOrCtrl+O"))?;
    let save = MenuItem::with_id(
        app,
        "menu-save",
        "Save Project As…",
        true,
        Some("CmdOrCtrl+Shift+S"),
    )?;
    let quit = PredefinedMenuItem::quit(app, Some("Quit Sanad Arc"))?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[&open, &save, &PredefinedMenuItem::separator(app)?, &quit],
    )?;
    let undo = MenuItem::with_id(app, "menu-undo", "Undo", true, Some("CmdOrCtrl+Z"))?;
    let redo = MenuItem::with_id(app, "menu-redo", "Redo", true, Some("CmdOrCtrl+Y"))?;
    let edit = Submenu::with_items(app, "Edit", true, &[&undo, &redo])?;
    let about = MenuItem::with_id(app, "menu-about", "About Sanad Arc", true, None::<&str>)?;
    let help = Submenu::with_items(app, "Help", true, &[&about])?;
    Menu::with_items(app, &[&file, &edit, &help])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![open_sanad_file, save_sanad_file])
        .setup(|app| {
            let menu = build_menu(app.handle())?;
            app.set_menu(menu)?;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("Sanad Arc — سند آرك");
            }
            Ok(())
        })
        .on_menu_event(|app, event| {
            // Forward to the web UI, which owns all project state and
            // dispatches through the same Command Bus as the ribbon.
            let _ = app.emit("sanad-menu", event.id().as_ref());
        })
        .run(tauri::generate_context!())
        .expect("error while running Sanad Arc desktop");
}

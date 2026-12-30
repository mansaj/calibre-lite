//! Tauri shell: exposes core operations as commands to the Svelte front end.

pub mod service;

use calibre_lite_core::{Book, Candidate, CoreError, KindleSettings, MetaPatch};
use serde::Serialize;
use service::Service;
use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

type Svc<'a> = tauri::State<'a, Arc<Service>>;

fn err(e: CoreError) -> String {
    e.to_string()
}

/// Return the remembered library folder, if any.
#[tauri::command]
fn library_path(state: Svc<'_>) -> Result<Option<String>, String> {
    state.library_path().map_err(err)
}

/// Open or create a library at `path`, remember it and return its books.
#[tauri::command]
fn set_library(state: Svc<'_>, path: String) -> Result<Vec<Book>, String> {
    state.set_library(&path).map_err(err)
}

/// List all books in the open library.
#[tauri::command]
fn list_books(state: Svc<'_>) -> Result<Vec<Book>, String> {
    state.list_books().map_err(err)
}

/// Import files (blocking file I/O runs off the UI thread).
#[tauri::command]
async fn import_files(state: Svc<'_>, paths: Vec<String>) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.import_files(&paths))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Import every book file under a folder.
#[tauri::command]
async fn import_folder(state: Svc<'_>, path: String) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.import_folder(&path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Rebuild the SQLite index from the library folder.
#[tauri::command]
fn rebuild_index(state: Svc<'_>) -> Result<Vec<Book>, String> {
    state.rebuild_index().map_err(err)
}

/// Open a book's primary file in the OS default reader and return its path.
#[tauri::command]
fn open_book(app: tauri::AppHandle, state: Svc<'_>, id: String) -> Result<String, String> {
    let path = state.open_book(&id).map_err(err)?;
    app.opener()
        .open_path(&path, None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// Remove books: their folders move into the library's hidden trash.
#[tauri::command]
async fn delete_books(state: Svc<'_>, ids: Vec<String>) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.delete_books(&ids))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Apply one metadata patch to many books.
#[tauri::command]
async fn update_books(
    state: Svc<'_>,
    ids: Vec<String>,
    patch: MetaPatch,
) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.update_books(&ids, patch))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Apply a metadata edit to a book.
#[tauri::command]
fn update_book(state: Svc<'_>, id: String, patch: MetaPatch) -> Result<Book, String> {
    state.update_book(&id, patch).map_err(err)
}

/// Fetch metadata candidates from the bibliographic sources.
#[tauri::command]
async fn fetch_metadata(state: Svc<'_>, id: String) -> Result<Vec<Candidate>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.fetch_metadata(&id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// `data:` URL of a book's cover, when present.
#[tauri::command]
fn cover_data_url(state: Svc<'_>, id: String) -> Result<Option<String>, String> {
    state.cover_data_url(&id).map_err(err)
}

/// Kindle delivery settings as the UI needs them.
#[derive(Serialize)]
struct KindleSettingsView {
    settings: KindleSettings,
    has_password: bool,
}

/// Current Kindle settings and whether a password is stored.
#[tauri::command]
fn get_kindle_settings(state: Svc<'_>) -> Result<KindleSettingsView, String> {
    let (settings, has_password) = state.get_kindle_settings().map_err(err)?;
    Ok(KindleSettingsView {
        settings,
        has_password,
    })
}

/// Validate and store Kindle settings (and the SMTP password when one is given).
#[tauri::command]
async fn save_kindle_settings(
    state: Svc<'_>,
    settings: KindleSettings,
    password: Option<String>,
) -> Result<(), String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.save_kindle_settings(settings, password))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Try an SMTP connection with draft settings (or the stored ones when none are given).
#[tauri::command]
async fn test_smtp(
    state: Svc<'_>,
    settings: KindleSettings,
    password: Option<String>,
) -> Result<(), String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.test_smtp_with(settings, password))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Send one format of a book to the user's Kindle address.
#[tauri::command]
async fn send_to_kindle(state: Svc<'_>, book_id: String, ext: String) -> Result<(), String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.send_to_kindle(&book_id, &ext))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Start the Tauri application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            let config_dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
            let service = Service::open(&config_dir)
                .map_err(|e| format!("could not initialize Calibre Lite: {e}"))?;
            app.manage(Arc::new(service));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            library_path,
            set_library,
            list_books,
            import_files,
            import_folder,
            rebuild_index,
            open_book,
            update_book,
            delete_books,
            update_books,
            fetch_metadata,
            cover_data_url,
            get_kindle_settings,
            save_kindle_settings,
            test_smtp,
            send_to_kindle
        ])
        .run(tauri::generate_context!())
        .expect("error while running Calibre Lite");
}

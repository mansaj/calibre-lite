//! Tauri shell: exposes core operations as commands to the Svelte front end.

pub mod service;
pub mod updater;

use calibre_lite_core::duplicates::DuplicateGroup;
use calibre_lite_core::update::{self, UpdateInfo};
use calibre_lite_core::{
    AppSettings, Book, CoreError, CoverFetchOutcome, FetchOutcome, KindleSettings, MetaPatch,
    MetadataSources, TrashEntry,
};
use serde::Serialize;
use service::{ApplyOutcome, CalibreOutcome, ImportOutcome, Service};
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
async fn set_library(state: Svc<'_>, path: String) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.set_library(&path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// List all books in the open library.
#[tauri::command]
fn list_books(state: Svc<'_>) -> Result<Vec<Book>, String> {
    state.list_books().map_err(err)
}

/// Import files (blocking file I/O runs off the UI thread).
#[tauri::command]
async fn import_files(state: Svc<'_>, paths: Vec<String>) -> Result<ImportOutcome, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.import_files(&paths))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Import every book file under a folder.
#[tauri::command]
async fn import_folder(state: Svc<'_>, path: String) -> Result<ImportOutcome, String> {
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

/// Current app version.
#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Check GitHub Releases for a newer version and pick this platform's asset.
#[tauri::command]
async fn check_for_update() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        update::fetch_latest_release(
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Download, verify, install the update and relaunch the app.
#[tauri::command]
async fn install_update(
    asset_url: String,
    asset_name: String,
    asset_digest: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        updater::install(&asset_url, &asset_name, asset_digest.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Open the GitHub release page for an available update.
#[tauri::command]
fn open_update_page(app: tauri::AppHandle, url: String) -> Result<(), String> {
    if !update::is_release_page(&url) {
        return Err("refusing to open an unexpected link".to_string());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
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

/// Download a suggested cover URL and apply it to a book.
#[tauri::command]
async fn apply_cover_url(state: Svc<'_>, id: String, url: String) -> Result<ApplyOutcome, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.apply_cover_url(&id, &url))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// App settings for the Settings sheet.
#[tauri::command]
fn get_settings(state: Svc<'_>) -> Result<AppSettings, String> {
    state.get_settings().map_err(err)
}

/// Toggle auto-fetch of metadata for new imports.
#[tauri::command]
fn set_auto_fetch_metadata(state: Svc<'_>, enabled: bool) -> Result<(), String> {
    state.set_auto_fetch_metadata(enabled).map_err(err)
}

/// Set or clear the watched folder (imports existing files immediately).
#[tauri::command]
async fn set_watch_folder(state: Svc<'_>, folder: Option<String>) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.set_watch_folder(folder))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Import a calibre library folder into a new/existing library at `library_path`.
#[tauri::command]
async fn import_calibre(
    state: Svc<'_>,
    calibre_folder: String,
    library_path: String,
) -> Result<CalibreOutcome, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.import_calibre(&calibre_folder, &library_path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Duplicate groups in the open library.
#[tauri::command]
async fn find_duplicates(state: Svc<'_>) -> Result<Vec<DuplicateGroup>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.find_duplicates())
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Merge duplicate entries into the kept book.
#[tauri::command]
async fn merge_books(
    state: Svc<'_>,
    keep_id: String,
    merge_ids: Vec<String>,
) -> Result<Book, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.merge_books(&keep_id, &merge_ids))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Copy a book's file to a USB-connected Kindle.
#[tauri::command]
async fn send_to_kindle_usb(state: Svc<'_>, id: String, ext: String) -> Result<String, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.send_to_kindle_usb(&id, &ext))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Convert the book's EPUB to MOBI and attach it as a format.
#[tauri::command]
async fn convert_to_kindle(state: Svc<'_>, id: String) -> Result<Book, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.convert_to_kindle(&id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Apply a metadata edit to a book.
#[tauri::command]
fn update_book(state: Svc<'_>, id: String, patch: MetaPatch) -> Result<Book, String> {
    state.update_book(&id, patch).map_err(err)
}

/// Fetch metadata candidates, cover options and per-source errors.
#[tauri::command]
async fn fetch_metadata(state: Svc<'_>, id: String) -> Result<FetchOutcome, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.fetch_metadata(&id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Cached small JPEG thumbnail of a book's cover as a `data:` URL, when present.
#[tauri::command]
async fn cover_thumb_url(state: Svc<'_>, id: String) -> Result<Option<String>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.cover_thumb_url(&id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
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

/// Folders currently in the library trash.
#[tauri::command]
async fn list_trash(state: Svc<'_>) -> Result<Vec<TrashEntry>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.list_trash())
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Restore one trashed folder and return the refreshed library list.
#[tauri::command]
async fn restore_trash(state: Svc<'_>, entry: String) -> Result<Vec<Book>, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.restore_trash(&entry))
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Permanently delete every folder in the trash.
#[tauri::command]
async fn empty_trash(state: Svc<'_>) -> Result<usize, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.empty_trash())
        .await
        .map_err(|e| e.to_string())?
        .map_err(err)
}

/// Persist the enabled metadata sources.
#[tauri::command]
fn set_metadata_sources(state: Svc<'_>, sources: MetadataSources) -> Result<(), String> {
    state.set_metadata_sources(sources).map_err(err)
}

/// Apply a local image file as a book's cover.
#[tauri::command]
async fn apply_cover_file(state: Svc<'_>, id: String, path: String) -> Result<Book, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.apply_cover_file(&id, &path).map_err(err))
        .await
        .map_err(|e| e.to_string())?
}

/// Remove a book's cover image.
#[tauri::command]
async fn remove_cover(state: Svc<'_>, id: String) -> Result<Book, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.remove_cover(&id).map_err(err))
        .await
        .map_err(|e| e.to_string())?
}

/// Fetch cover candidates only for a book.
#[tauri::command]
async fn fetch_covers(state: Svc<'_>, id: String) -> Result<CoverFetchOutcome, String> {
    let svc = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.fetch_covers(&id).map_err(err))
        .await
        .map_err(|e| e.to_string())?
}

/// Persist the optional Google Books API key.
#[tauri::command]
fn set_google_api_key(state: Svc<'_>, key: Option<String>) -> Result<(), String> {
    state.set_google_api_key(key).map_err(err)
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
            // Watch-folder poller: every 5 seconds import new files and tell the UI.
            let svc = app.state::<Arc<Service>>().inner().clone();
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if svc
                    .get_settings()
                    .ok()
                    .and_then(|s| s.watch_folder)
                    .is_none()
                {
                    continue;
                }
                use tauri::Emitter;
                match svc.watch_poll() {
                    Ok(Some(books)) => {
                        let _ = handle.emit("library-changed", books);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let _ = handle.emit("watch-error", e.to_string());
                    }
                }
            });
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
            app_version,
            check_for_update,
            install_update,
            open_update_page,
            update_book,
            delete_books,
            update_books,
            apply_cover_url,
            get_settings,
            set_auto_fetch_metadata,
            set_watch_folder,
            import_calibre,
            find_duplicates,
            merge_books,
            send_to_kindle_usb,
            convert_to_kindle,
            fetch_metadata,
            fetch_covers,
            apply_cover_file,
            remove_cover,
            set_metadata_sources,
            set_google_api_key,
            cover_thumb_url,
            list_trash,
            restore_trash,
            empty_trash,
            get_kindle_settings,
            save_kindle_settings,
            test_smtp,
            send_to_kindle
        ])
        .run(tauri::generate_context!())
        .expect("error while running Calibre Lite");
}

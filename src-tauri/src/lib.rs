//! Tauri shell: exposes core operations as commands to the Svelte front end.

#[tauri::command]
fn app_ready() -> String {
    "calibre-lite".to_string()
}

/// Start the Tauri application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .invoke_handler(tauri::generate_handler![app_ready])
        .run(tauri::generate_context!())
        .expect("error while running Calibre Lite");
}

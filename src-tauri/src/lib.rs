use tauri::{AppHandle, Manager};

#[tauri::command]
fn read_task1_probe(app: AppHandle) -> Result<Option<String>, &'static str> {
    let directory = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "app-private directory unavailable")?;
    let path = directory.join("task1.redb");
    chess_store::native::read_probe(&path).map_err(|_| "probe record unavailable")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            let path = directory.join("task1.redb");
            if !path.try_exists()? {
                chess_store::native::write_probe(&path, "retained-value")?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![read_task1_probe])
        .run(tauri::generate_context!())
}

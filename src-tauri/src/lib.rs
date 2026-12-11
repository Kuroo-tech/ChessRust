use chess_store::{Repository, StorageError, ipc, native::Redb, receipt::ReceiptTrust};
use tauri::{AppHandle, Manager, State, WebviewWindow};

#[tauri::command]
async fn local_repository(
    window: WebviewWindow,
    repository: State<'_, Repository<Redb>>,
    payload: String,
) -> Result<String, StorageError> {
    if window.label() != "main" {
        return Err(StorageError::Permission);
    }
    ipc::execute(&repository, &payload).await
}

#[tauri::command]
fn read_task1_probe(app: AppHandle) -> Result<Option<String>, &'static str> {
    let directory = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "app-private directory unavailable")?;
    let path = directory.join("task1.redb");
    chess_store::native::read_probe(&path).map_err(|_| "probe record unavailable")
}

fn private_repository_directory(parent: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    let directory = parent.join("repository");
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(directory)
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
            let repository =
                Redb::open(&private_repository_directory(&directory)?.join("chess_rust.redb"))?;
            app.manage(Repository::new(repository, ReceiptTrust::default()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![read_task1_probe, local_repository])
        .run(tauri::generate_context!())
}

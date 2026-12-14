use chess_store::{Repository, StorageError, ipc, native::Redb, receipt::ReceiptTrust};
use tauri::{Manager, State, WebviewWindow, WebviewWindowBuilder};

#[tauri::command]
async fn local_repository(
    window: WebviewWindow,
    repository: State<'_, Repository<Redb>>,
    payload: String,
) -> Result<String, StorageError> {
    if window.label() != "main" || !window.url().is_ok_and(|url| local_document(&url)) {
        return Err(StorageError::Permission);
    }
    ipc::execute(&repository, &payload).await
}

fn local_document(url: &tauri::Url) -> bool {
    let origin = if cfg!(any(windows, target_os = "android")) {
        ("http", Some("tauri.localhost"))
    } else {
        ("tauri", Some("localhost"))
    };
    (url.scheme(), url.host_str()) == origin
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.query().is_none()
        && (matches!(url.path(), "/" | "/index.html")
            || url.path().strip_prefix("/opponents/").is_some_and(|slug| {
                (1..=80).contains(&slug.len())
                    && slug
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }))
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
            let repository =
                Redb::open(&private_repository_directory(&directory)?.join("chess_rust.redb"))?;
            app.manage(Repository::new(repository, ReceiptTrust::default()));
            let config = app
                .config()
                .app
                .windows
                .first()
                .ok_or("missing main window")?;
            let window =
                WebviewWindowBuilder::from_config(app, config)?.on_navigation(local_document);
            #[cfg(desktop)]
            let window = window.on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![local_repository])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod tests {
    use super::local_document;
    use tauri::Url;

    #[test]
    fn only_bundled_routes() {
        let origin = if cfg!(any(windows, target_os = "android")) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        for suffix in ["/", "/index.html", "/#library", "/opponents/example-1"] {
            assert!(local_document(
                &Url::parse(&format!("{origin}{suffix}")).unwrap()
            ));
        }
        for suffix in [
            ".example/",
            ":8080/",
            "/?remote",
            "/other",
            "/opponents/",
            "/opponents/x/y",
            "/opponents/%2f",
            "@example.org/",
        ] {
            assert!(!local_document(
                &Url::parse(&format!("{origin}{suffix}")).unwrap()
            ));
        }
        for other in [
            "https://example.org/",
            "file:///index.html",
            "data:text/html,test",
            "http://ipc.localhost/",
        ] {
            assert!(!local_document(&Url::parse(other).unwrap()));
        }
    }
}

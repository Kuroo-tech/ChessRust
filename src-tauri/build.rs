fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["read_task1_probe", "local_repository"]),
    ))
    .expect("Tauri build metadata");
}

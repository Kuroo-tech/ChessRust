//! Explicit connected entry point. No engine or local game import.
#[cfg(target_arch = "wasm32")]
#[path = "../board.rs"]
mod board;
#[cfg(target_arch = "wasm32")]
#[path = "../board_model.rs"]
mod board_model;
#[cfg(target_arch = "wasm32")]
#[path = "../online/mod.rs"]
mod online;
#[cfg(target_arch = "wasm32")]
#[path = "../settings.rs"]
mod settings;

#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(online::page);
}
#[cfg(not(target_arch = "wasm32"))]
fn main() {}

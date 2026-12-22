//! Shared ChessRust client.

#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod analysis;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod audio;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod board;
#[cfg(any(test, all(feature = "web", target_arch = "wasm32")))]
mod board_model;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod explorer;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod game_lease;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod history;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod home;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod library;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod local_game;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod local_review;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod opponents;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod router;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod settings;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod study;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod study_marks;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod study_workspace;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod trainer;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod ui;
#[cfg(any(test, all(feature = "web", target_arch = "wasm32")))]
mod update;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod web;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod worker_client;
#[cfg(all(feature = "world-explorer", target_arch = "wasm32"))]
mod world_explorer;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn main() {
    web::mount();
}

#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
fn main() {
    eprintln!("Build the ChessRust client with Trunk.");
}

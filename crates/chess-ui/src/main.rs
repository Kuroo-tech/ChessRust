//! Shared ChessRust client.

#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod audio;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod board;
#[cfg(any(test, all(feature = "web", target_arch = "wasm32")))]
mod board_model;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod game_lease;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod history;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod local_game;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod local_review;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod opponents;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod personal;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod settings;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod study_marks;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod universe_nav;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
mod web;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod worker_client;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn main() {
    web::mount();
}

#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
fn main() {
    eprintln!("Build the ChessRust client with Trunk.");
}

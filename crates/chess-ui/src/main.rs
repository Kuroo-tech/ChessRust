//! Local Leptos CSR feasibility page.

#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod web;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod worker_client;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn main() {
    web::mount();
}

#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
fn main() {
    eprintln!("Build the Task 1 Leptos page with Trunk.");
}

//! Opt-in account surface. Offline clients never mount or import this module.
#[cfg(target_arch = "wasm32")]
#[path = "../account.rs"]
mod account;

#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(account::page);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

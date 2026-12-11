//! Task 1 persistence fixtures with one key and separate platform adapters.

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub mod web;

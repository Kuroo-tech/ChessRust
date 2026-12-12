//! Native and browser replay of the same board-interaction commands.
#[path = "../tests/support/interaction_trace.rs"]
mod interaction_trace;

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    println!("{}", interaction_trace::trace());
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn reducer_trace() -> String {
    interaction_trace::trace()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    #[cfg(not(feature = "web"))]
    let _ = interaction_trace::trace();
}

#[path = "../tests/support/task14.rs"]
mod suite;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn run_trainer_suite() -> String {
    suite::attempts_and_idempotency();
    suite::history_and_migration();
    suite::queue_boundaries();
    suite::id_entropy();
    suite::replay_properties();
    serde_json::to_string(&suite::reference_vectors()).unwrap()
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn measure_trainer() -> String {
    serde_json::to_string(&suite::benchmark()).unwrap()
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("bench") {
        println!("{}", measure_trainer());
    } else {
        println!("{}", run_trainer_suite());
    }
}

#[path = "support/interaction_trace.rs"]
mod interaction_trace;

#[test]
fn board_interaction_contract() {
    println!("{}", interaction_trace::trace());
}

//! Bot policy and the preserved worker transport fixture.

mod eval;
mod matchmaking;
mod policy;
pub mod review;
mod search;
pub mod universe;
pub mod worker;

pub use eval::*;
pub use matchmaking::*;
pub use policy::*;
pub use search::*;
pub fn probe(message: &str) -> String {
    if message != "task1:ping:v1" {
        return "task1:reject".to_owned();
    }
    match chess_core::probe_rules() {
        Ok(rules) => {
            #[cfg(feature = "pgn-spike")]
            match chess_core::probe_pgn() {
                Ok(pgn) => format!("task1:ready:{rules}:{pgn}"),
                Err(error) => format!("task1:error:{error}"),
            }
            #[cfg(not(feature = "pgn-spike"))]
            format!("task1:ready:{rules}")
        }
        Err(error) => format!("task1:error:{error}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_unsupported_command() {
        assert_eq!(super::probe("task1:ping:v2"), "task1:reject");
    }
}

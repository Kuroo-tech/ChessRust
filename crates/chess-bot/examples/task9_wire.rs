//! Development bridge for the schema parity and browser/native parity checks.

use std::io::{self, BufRead};

use chess_bot::worker::{cancelled, execute};
use chess_core::worker::{Body, Message};

fn main() -> io::Result<()> {
    let execute_job = std::env::args().nth(1).as_deref() == Some("execute");
    for line in io::stdin().lock().lines() {
        let raw = line?;
        match Message::decode(&raw) {
            Ok(Message { identity, body, .. }) if execute_job => {
                let reply = match body {
                    Body::Search(job) => match execute(&identity, job, || 0, |_| {}) {
                        Ok(result) => Body::Result(result),
                        Err(error) => Body::Error(error),
                    },
                    Body::Cancel(_) => Body::Result(cancelled()),
                    body => body,
                };
                println!("{}", Message::new(identity, reply).encode().unwrap());
            }
            Ok(message) => println!("{}", message.encode().unwrap()),
            Err(error) => println!("reject:{}", error.fault.reply().code),
        }
    }
    Ok(())
}

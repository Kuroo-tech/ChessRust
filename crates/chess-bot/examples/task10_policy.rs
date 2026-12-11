//! Native counterpart of the dedicated-worker transport for offline calibration.

use chess_bot::worker::execute_bot;
use chess_core::worker::{Body, Message};
use std::{io, time::Instant};

fn main() -> io::Result<()> {
    let mode = std::env::args().nth(1);
    for line in io::stdin().lines() {
        let line = line?;
        let Ok(message) = Message::decode(&line) else {
            println!("reject");
            continue;
        };
        let output = if mode.as_deref() == Some("decode") {
            message.encode()
        } else if let Body::BotTurn(job) = message.body {
            let start = Instant::now();
            let clock_origin = job.options.turn_started_ms;
            let now = || {
                clock_origin
                    + if mode.as_deref() == Some("fixed-node") {
                        0
                    } else {
                        start.elapsed().as_millis() as u64
                    }
            };
            let response = match execute_bot(&message.identity, job, now, |_| {}) {
                Ok(result) => Body::BotDecision(result),
                Err(error) => Body::Error(error),
            };
            Message::new(message.identity, response).encode()
        } else {
            println!("reject");
            continue;
        };
        match output {
            Ok(wire) => println!("{wire}"),
            Err(_) => println!("reject"),
        }
    }
    Ok(())
}

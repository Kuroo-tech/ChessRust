#[cfg(target_arch = "wasm32")]
fn main() {
    use chess_bot::{
        SearchSignal,
        review::{Checkpoint, ReviewJob},
        worker::{cancelled, execute, execute_bot},
    };
    use chess_core::worker::{Body, HELLO, LOADED, MESSAGE_BYTES, Message, ready_frame};
    use chess_core::{MonotonicMs, RecordedGame, review_data::browser_job};
    use js_sys::JsString;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

    let scope = js_sys::global().unchecked_into::<DedicatedWorkerGlobalScope>();
    let Some(clock) = scope.performance() else {
        return;
    };
    let replies = scope.clone();
    let mut ready = false;
    let handler = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let Ok(value) = event.data().dyn_into::<JsString>() else {
            return;
        };
        if value.length() as usize > browser_job::MAX_BYTES {
            return;
        }
        let Some(text) = value.as_string() else {
            return;
        };
        if text == HELLO {
            ready = replies
                .post_message(&JsValue::from_str(&ready_frame()))
                .is_ok();
            return;
        }
        if !ready {
            return;
        }

        if text.starts_with(browser_job::PREFIX) {
            if let Some(request) = browser_job::decode::<browser_job::Request>(&text) {
                let sequence = request.sequence;
                let checkpoint = (|| {
                    let game = RecordedGame::from_dto(request.game).ok()?;
                    if game.dto().outcome.result == chess_core::GameResult::Unfinished {
                        return None;
                    }
                    let checkpoint = request
                        .checkpoint
                        .map(Checkpoint::from_portable)
                        .transpose()
                        .ok()?;
                    let mut job = ReviewJob::mainline(&game, request.profile, checkpoint).ok()?;
                    job.step(|| SearchSignal {
                        now: MonotonicMs(clock.now() as u64),
                        cancelled: false,
                    })
                    .ok()?;
                    Some(job.into_checkpoint().to_portable())
                })();
                let frame = browser_job::encode(&browser_job::Reply {
                    sequence,
                    checkpoint,
                })
                .or_else(|| {
                    browser_job::encode(&browser_job::Reply {
                        sequence,
                        checkpoint: None,
                    })
                });
                if let Some(frame) = frame {
                    let _ = replies.post_message(&JsValue::from_str(&frame));
                }
            }
            return;
        }
        if text.len() > MESSAGE_BYTES {
            return;
        }
        let send = |message: Message| {
            if let Ok(response) = message.encode() {
                let _ = replies.post_message(&JsValue::from_str(&response));
            }
        };
        match Message::decode(&text) {
            Ok(Message { identity, body, .. }) => {
                let response = match body {
                    Body::Search(job) => match execute(
                        &identity,
                        job,
                        || (clock.time_origin() + clock.now()) as u64,
                        |progress| send(Message::new(identity.clone(), Body::Progress(progress))),
                    ) {
                        Ok(result) => Body::Result(result),
                        Err(error) => Body::Error(error),
                    },
                    Body::BotTurn(job) => match execute_bot(
                        &identity,
                        job,
                        || (clock.time_origin() + clock.now()) as u64,
                        |progress| send(Message::new(identity.clone(), Body::Progress(progress))),
                    ) {
                        Ok(result) => Body::BotDecision(result),
                        Err(error) => Body::Error(error),
                    },
                    Body::Cancel(_) => Body::Result(cancelled()),
                    _ => Body::Error(chess_core::worker::Fault::Payload.reply()),
                };
                send(Message::new(identity, response));
            }
            Err(error) => {
                if let Some(identity) = error.identity {
                    send(Message::new(identity, Body::Error(error.fault.reply())));
                }
            }
        }
    });
    scope.set_onmessage(Some(handler.as_ref().unchecked_ref()));
    handler.forget(); // The handler lifetime is the dedicated worker lifetime.
    let _ = scope.post_message(&JsValue::from_str(LOADED));
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

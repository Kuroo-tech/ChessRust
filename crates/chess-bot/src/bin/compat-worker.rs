#[cfg(target_arch = "wasm32")]
fn main() {
    use chess_bot::worker::{cancelled, execute, execute_bot};
    use chess_core::worker::{Body, HELLO, LOADED, MESSAGE_BYTES, Message, ready_frame};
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
        if value.length() as usize > MESSAGE_BYTES {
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

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

    let scope = js_sys::global().unchecked_into::<DedicatedWorkerGlobalScope>();
    let replies = scope.clone();
    let handler = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let response = chess_bot::probe(&event.data().as_string().unwrap_or_default());
        if replies.post_message(&JsValue::from_str(&response)).is_err() {
            web_sys::console::error_1(&JsValue::from_str("worker reply failed"));
        }
    });
    scope.set_onmessage(Some(handler.as_ref().unchecked_ref()));
    handler.forget();
    let _ = scope.post_message(&JsValue::from_str("task1:loaded"));
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("The Task 1 worker runs inside a browser Worker.");
}

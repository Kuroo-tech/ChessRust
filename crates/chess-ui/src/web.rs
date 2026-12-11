use leptos::{mount::mount_to_body, prelude::*, task::spawn_local};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{ErrorEvent, MessageEvent, Worker, WorkerOptions, WorkerType};

const POSITIVE: &str = "task1:ready:standard+chess960:pgn+rav";

pub fn mount() {
    mount_to_body(|| {
        let storage = RwSignal::new("opening");
        let worker = RwSignal::new("starting");
        let worker_ms = RwSignal::new(0.0);
        let ready_at = now();

        spawn_local(async move {
            storage.set(chess_store::web::probe().await.unwrap_or("error"));
        });
        if start_worker(worker, worker_ms).is_err() {
            worker.set("error");
        }

        view! {
            <main>
                <h1>"ChessRust Task 1 feasibility"</h1>
                <dl>
                    <dt>"IndexedDB"</dt><dd id="storage">{storage}</dd>
                    <dt>"WASM worker"</dt><dd id="worker">{worker}</dd>
                </dl>
                <output id="ui-ms" hidden>{ready_at}</output>
                <output id="worker-ms" hidden>{worker_ms}</output>
            </main>
        }
    });
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |clock| clock.now())
}

fn start_worker(status: RwSignal<&'static str>, duration: RwSignal<f64>) -> Result<(), JsValue> {
    let started = now();
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    let worker = Worker::new_with_options("./task1-worker_loader.js", &options)?;
    let handle = worker.clone();
    let mut positive_seen = false;
    let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let send = |message| handle.post_message(&JsValue::from_str(message));
        match event.data().as_string().as_deref() {
            Some("task1:loaded") if !positive_seen && send("task1:ping:v1").is_ok() => {}
            Some(POSITIVE) if !positive_seen && send("task1:ping:v2").is_ok() => {
                positive_seen = true;
                duration.set(now() - started);
            }
            Some("task1:reject") if positive_seen => {
                status.set("standard+chess960+pgn+rav; rejected unknown version");
                handle.terminate();
            }
            _ => {
                status.set("error");
                handle.terminate();
            }
        }
    });
    worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
    message.forget();

    let handle = worker.clone();
    let error = Closure::<dyn FnMut(ErrorEvent)>::new(move |_: ErrorEvent| {
        status.set("error");
        handle.terminate();
    });
    worker.set_onerror(Some(error.as_ref().unchecked_ref()));
    error.forget();
    Ok(())
}

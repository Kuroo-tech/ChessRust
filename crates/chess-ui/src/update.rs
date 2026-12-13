//! The browser holds the final activation barrier until every old client closes.
#[derive(Clone, Copy, Default)]
pub struct Readiness {
    pub local_game: bool,
    pub pending_write: bool,
    pub online_match: bool,
}

impl Readiness {
    pub fn can_update(self) -> bool {
        !(self.local_game || self.pending_write || self.online_match)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_blocker_defers() {
        for mask in 0..8 {
            let port = Readiness {
                local_game: mask & 1 != 0,
                pending_write: mask & 2 != 0,
                online_match: mask & 4 != 0,
            };
            assert_eq!(port.can_update(), mask == 0);
        }
    }
}

#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub mod browser {
    use super::Readiness;
    use js_sys::futures::JsFuture;
    use leptos::{prelude::*, task::spawn_local};
    use wasm_bindgen::JsCast;
    use web_sys::ServiceWorkerRegistration;

    #[derive(Clone, Copy)]
    pub struct Pending(RwSignal<usize>);

    // Root-owned count survives route changes while IndexedDB completes.
    pub struct Write(Pending);
    impl Drop for Write {
        fn drop(&mut self) {
            let Pending(writes) = self.0;
            let _ = writes.try_update(|count| *count -= 1);
        }
    }
    pub fn begin(pending: Pending) -> Write {
        pending.0.update(|count| *count += 1);
        Write(pending)
    }

    pub fn panel(game: RwSignal<bool>) -> Option<impl IntoView> {
        let lang = crate::settings::display_language();
        let writes = RwSignal::new(0);
        provide_context(Pending(writes));
        document().get_element_by_id("offline-preview")?;
        let ready = move || {
            Readiness {
                local_game: game.get(),
                pending_write: writes.get() != 0,
                online_match: false,
            }
            .can_update()
        };
        let status =
            RwSignal::new(lang.label("Offline copy not installed", "Chưa cài bản ngoại tuyến"));
        let checking = RwSignal::new(false);
        let failed = RwSignal::new(false);
        let refresh = move |request: bool| {
            let navigator = window().navigator();
            if !js_sys::Reflect::has(&navigator, &"serviceWorker".into()).unwrap_or(false) {
                status.set(lang.label(
                    "Installation unavailable in this browser",
                    "Trình duyệt này không hỗ trợ cài đặt",
                ));
                return;
            }
            checking.set(true);
            spawn_local(async move {
                let service = navigator.service_worker();
                let mut registration = JsFuture::from(service.get_registration())
                    .await
                    .ok()
                    .and_then(|value| value.dyn_into::<ServiceWorkerRegistration>().ok());
                if request && untrack(ready) {
                    let result = match &registration {
                        Some(current) => current.update(),
                        None => Ok(service.register("/sw.js")),
                    };
                    registration = match result {
                        Ok(promise) => JsFuture::from(promise)
                            .await
                            .ok()
                            .and_then(|value| value.dyn_into::<ServiceWorkerRegistration>().ok()),
                        Err(_) => None,
                    };
                }
                if request {
                    failed.set(registration.is_none());
                }
                status.set(match registration {
                    Some(r) if r.waiting().is_some() => lang.label(
                        "Update waiting. Finish work and close every ChessRust tab.",
                        "Đã có bản cập nhật. Hãy hoàn tất thao tác và đóng mọi thẻ ChessRust.",
                    ),
                    Some(r) if r.installing().is_some() => {
                        lang.label("Verifying offline files…", "Đang kiểm tra tệp ngoại tuyến…")
                    }
                    Some(r) if r.active().is_some() => {
                        lang.label("Offline copy installed", "Đã cài bản ngoại tuyến")
                    }
                    _ if request => lang.label(
                        "Installation or update failed. Retry when connected.",
                        "Cài đặt hoặc cập nhật thất bại. Hãy thử lại khi có mạng.",
                    ),
                    _ => lang.label("Offline copy not installed", "Chưa cài bản ngoại tuyến"),
                });
                checking.set(false);
            });
        };
        refresh(false);
        // Local registration inspection only. Never poll the network.
        let timer = set_interval_with_handle(
            move || {
                if !checking.get_untracked() {
                    refresh(false);
                }
            },
            std::time::Duration::from_secs(2),
        )
        .ok();
        on_cleanup(move || {
            if let Some(handle) = timer {
                handle.clear();
            }
        });
        Some(view! {
            <section class="panel" id="offline-install">
                <h2>{lang.label("Offline preview", "Bản xem trước ngoại tuyến")}</h2>
                <p>{lang.label(
                    "Browser storage can be cleared or evicted. Keep a backup from Library.",
                    "Bộ nhớ trình duyệt có thể bị xóa hoặc thu hồi. Hãy giữ bản sao lưu từ Thư viện.",
                )}</p>
                <p role="status" id="install-status">{move || if ready() {
                    if failed.get() { lang.label("Could not check files. Retry when connected.", "Không thể kiểm tra tệp. Hãy thử lại khi có mạng.") } else { status.get() }
                } else {
                    lang.label("Update deferred during play, transfer or grading.", "Hoãn cập nhật khi đang đấu, nhập/xuất hoặc chấm điểm.")
                }}</p>
                <button id="install" disabled=move || !ready() || checking.get()
                    on:click=move |_| refresh(true)>{lang.label("Install offline or check for updates", "Cài ngoại tuyến hoặc kiểm tra cập nhật")}</button>
            </section>
        })
    }
}

//! Web Locks coordinate editors on the same origin. Repository CAS remains authoritative.
use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

pub(super) struct GameLease(Function);

impl Drop for GameLease {
    fn drop(&mut self) {
        let _ = self.0.call0(&JsValue::UNDEFINED);
    }
}

impl GameLease {
    pub async fn acquire(id: &str) -> Result<Option<Self>, ()> {
        let locks = Reflect::get(&leptos::prelude::window().navigator(), &"locks".into())
            .map_err(|_| ())?;
        if locks.is_undefined() {
            return Ok(None);
        }
        let request = Reflect::get(&locks, &"request".into())
            .and_then(JsValue::dyn_into::<Function>)
            .map_err(|_| ())?;
        let options = Object::new();
        Reflect::set(&options, &"ifAvailable".into(), &JsValue::TRUE).map_err(|_| ())?;
        let mut acquired = None;
        let ready = Promise::new(&mut |resolve, _| acquired = Some(resolve));
        let acquired = acquired.ok_or(())?;
        let hold = Closure::once_into_js(move |lock: JsValue| -> Promise {
            if lock.is_null() || lock.is_undefined() {
                let _ = acquired.call1(&JsValue::UNDEFINED, &JsValue::NULL);
                return Promise::resolve(&JsValue::UNDEFINED);
            }
            Promise::new(&mut |release, _| {
                let _ = acquired.call1(&JsValue::UNDEFINED, &release);
            })
        });
        let pending = request
            .call3(
                &locks,
                &format!("chessrust/active/{id}").into(),
                &options,
                &hold,
            )
            .map_err(|_| ())?;
        let contenders = Array::of2(&ready, &pending);
        let release = Promise::race(&contenders).await.map_err(|_| ())?;
        release
            .dyn_into::<Function>()
            .map(|release| Some(Self(release)))
            .map_err(|_| ())
    }
}

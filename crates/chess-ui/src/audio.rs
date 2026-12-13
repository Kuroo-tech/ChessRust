use leptos::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{AudioContext, OscillatorType};

#[derive(Clone, Copy)]
pub enum Cue {
    Start,
    Move,
    Capture,
    Check,
    Castle,
    Promote,
    End,
    LowTime,
}

#[derive(Clone, Copy)]
pub struct Audio {
    context: StoredValue<Option<AudioContext>, LocalStorage>,
    muted: RwSignal<bool>,
    volume: RwSignal<f32>,
    haptic: RwSignal<bool>,
}

impl Audio {
    pub fn new() -> Self {
        let context = StoredValue::new_local(None::<AudioContext>);
        on_cleanup(move || {
            if let Some(context) = context.try_update_value(Option::take).flatten() {
                let _ = context.close();
            }
        });
        Self {
            context,
            muted: RwSignal::new(false),
            volume: RwSignal::new(0.35),
            haptic: RwSignal::new(false),
        }
    }

    pub fn unlock(self) {
        self.context.update_value(|context| {
            if context.is_none() {
                *context = AudioContext::new().ok();
            }
            if let Some(context) = context {
                let _ = context.resume();
            }
        });
    }

    pub fn play(self, cue: Cue) {
        if self.haptic.get_untracked()
            && matches!(cue, Cue::Capture | Cue::Check | Cue::End | Cue::LowTime)
        {
            let _ = window().navigator().vibrate_with_duration(25);
        }
        let volume = self.volume.get_untracked();
        if self.muted.get_untracked() || volume == 0.0 {
            return;
        }
        self.context.with_value(|context| {
            let Some(context) = context else { return };
            let (Ok(tone), Ok(gain)) = (context.create_oscillator(), context.create_gain()) else {
                return;
            };
            let (frequency, duration) = match cue {
                Cue::Start => (392.0, 0.09),
                Cue::Move => (245.0, 0.045),
                Cue::Capture => (155.0, 0.07),
                Cue::Check => (523.0, 0.1),
                Cue::Castle => (329.0, 0.08),
                Cue::Promote => (659.0, 0.10),
                Cue::End => (349.0, 0.16),
                Cue::LowTime => (440.0, 0.10),
            };
            let now = context.current_time();
            tone.set_type(OscillatorType::Sine);
            tone.frequency().set_value(frequency);
            gain.gain().set_value(volume * 0.16);
            let _ = gain
                .gain()
                .linear_ramp_to_value_at_time(0.0, now + duration);
            if tone.connect_with_audio_node(&gain).is_err() {
                return;
            }
            if gain
                .connect_with_audio_node(&context.destination())
                .is_err()
            {
                let _ = tone.disconnect();
                return;
            }
            if tone.start().is_err() || tone.stop_with_when(now + duration).is_err() {
                let _ = tone.disconnect();
                let _ = gain.disconnect();
                return;
            }
            let source = tone.clone();
            tone.set_onended(Some(
                Closure::once_into_js(move || {
                    source.set_onended(None);
                    let _ = source.disconnect();
                    let _ = gain.disconnect();
                })
                .unchecked_ref(),
            ));
        });
    }

    pub fn controls(self) -> impl IntoView {
        let lang = crate::settings::display_language();
        let haptics =
            js_sys::Reflect::has(&window().navigator(), &"vibrate".into()).unwrap_or(false);
        view! {
            <label><input type="checkbox" prop:checked=move || self.muted.get()
                on:change=move |event| { self.unlock(); self.muted.set(event_target_checked(&event)); }/>
                {lang.label(" Mute game sounds", " Tắt âm thanh ván cờ")}</label>
            <label>{lang.label("Volume ", "Âm lượng ")}<input aria-label=lang.label("Volume", "Âm lượng") type="range" min="0" max="100"
                prop:value=move || (self.volume.get() * 100.0).round().to_string()
                on:input=move |event| {
                    self.unlock();
                    if let Ok(value) = event_target_value(&event).parse::<u8>() {
                        self.volume.set(f32::from(value.min(100)) / 100.0);
                    }
                }/></label>
            <label><input type="checkbox" disabled=!haptics prop:checked=move || self.haptic.get()
                on:change=move |event| self.haptic.set(event_target_checked(&event))/>
                {lang.label(" Vibration", " Rung")}</label>
            {(!haptics).then_some(lang.label("Vibration unavailable on this device", "Thiết bị này không hỗ trợ rung"))}
        }
    }
}

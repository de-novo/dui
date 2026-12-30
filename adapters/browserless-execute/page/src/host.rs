//! What the host of the page gives, and how a run ends that this module cannot go on with.
use crate::object;
use js_sys::Object;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../host/sandbox.mjs")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = window)]
    static WINDOW: JsValue;
    #[wasm_bindgen(catch)]
    pub fn define(name: &str, value: &JsValue) -> Result<(), JsValue>;
}
#[wasm_bindgen(raw_module = "../host/memory.mts")]
extern "C" {
    #[wasm_bindgen(js_name = endRun)]
    fn end_run(code: &str, error: &Object);
}

pub fn window() -> JsValue {
    WINDOW.with(JsValue::clone)
}

/// A panic ends the process with a report that names it. As an exception the page could catch it,
/// and would then show a screen that no browser shows.
pub fn watch_panics() {
    std::panic::set_hook(Box::new(|panic| {
        crate::interface::lose_call();
        let message = panic.to_string();
        let fields = [
            ("name", "HostCodeFailed".into()),
            ("message", message.into()),
        ];
        end_run("host-code-failed", &object(&fields).unwrap_or_default());
    }));
}

//! What the host of the page gives, and how a run ends that this module cannot go on with.
use crate::object;
use js_sys::{JsString, Object, Promise};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

/// What needs the window of the document. An import of it would make this module wait for the window,
/// and the document asks for its first files before that.
#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    pub type Host;
    #[wasm_bindgen(method, getter)]
    fn window(this: &Host) -> JsValue;
    #[wasm_bindgen(method, catch)]
    fn define(this: &Host, name: &str, value: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(method, js_name = scheduledAnswer, catch)]
    fn scheduled(
        this: &Host,
        url: &JsString,
        signal: &JsValue,
        answer: &JsValue,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, js_name = updateAnswer, catch)]
    fn update(
        this: &Host,
        url: &JsString,
        facts: &Object,
        headers: &JsValue,
        redirects: u32,
    ) -> Result<Option<Promise>, JsValue>;
}
#[wasm_bindgen(raw_module = "../host/memory.mts")]
extern "C" {
    #[wasm_bindgen(js_name = endRun)]
    fn end_run(code: &str, error: &Object);
}

thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
pub fn bind(host: Host) {
    HOST.set(Some(host));
}
fn host() -> Host {
    HOST.with_borrow(Clone::clone)
        .expect("the window comes before the first call of a page")
}
pub fn window() -> JsValue {
    host().window()
}
pub fn define(name: &str, value: &JsValue) -> Result<(), JsValue> {
    host().define(name, value)
}
pub fn scheduled(url: &JsString, signal: &JsValue, answer: &JsValue) -> Result<JsValue, JsValue> {
    host().scheduled(url, signal, answer)
}
/// None when the request does not follow from a message of the server.
pub fn update(
    url: &JsString,
    facts: &Object,
    headers: &JsValue,
    redirects: u32,
) -> Result<Option<Promise>, JsValue> {
    host().update(url, facts, headers, redirects)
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

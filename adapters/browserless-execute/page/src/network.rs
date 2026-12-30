//! Requests of the page: their facts, what the selected state and the build answer, and the record of
//! both. `fetch` and `XMLHttpRequest` share it.
pub mod declared;
pub mod facts;
pub mod record;
pub mod rules;
pub mod stored;

/// Reads the values of the host now. One whose first use ends with a used up stack is lost for good.
pub fn prepare() {
    declared::prepare();
    stored::prepare();
    record::prepare();
}

#[wasm_bindgen::prelude::wasm_bindgen(raw_module = "../network/served-resources.mts")]
extern "C" {
    /// Null when the text is no address.
    #[wasm_bindgen(js_name = absoluteRequestUrl, catch)]
    pub fn absolute_url(url: &js_sys::JsString) -> Result<js_sys::JsString, wasm_bindgen::JsValue>;
    #[wasm_bindgen(js_name = executedOrigin, catch)]
    fn executed_origin() -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;
}

pub fn is_same(one: &wasm_bindgen::JsValue, other: &wasm_bindgen::JsValue) -> bool {
    one == other
}

//! Strings of the page. They are UTF-16 and may hold lone surrogates, which a Rust `String` would
//! replace, so only decisions read them here.
use crate::Output;
use js_sys::{JsString, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = String, catch)]
    fn string(value: &JsValue) -> Result<JsString, JsValue>;
}

/// `String(value)`: it can run code of the page.
pub fn text(value: &JsValue) -> Output<JsString> {
    string(value)
}
pub fn units(text: &JsString) -> Vec<u16> {
    text.iter().collect()
}
/// `value >>> 0`: it can run code of the page.
pub fn unsigned(value: &JsValue) -> Output<u32> {
    let number = f64::try_from(value.clone())?;
    Ok(if number.is_finite() {
        number.trunc().rem_euclid(4_294_967_296.0) as u32
    } else {
        0
    })
}
/// `Number(value) || 0`
pub fn number_or_zero(value: &JsValue) -> f64 {
    f64::try_from(value.clone()).map_or(0.0, |number| if number.is_nan() { 0.0 } else { number })
}
/// The length in UTF-8, where a lone surrogate takes the place of U+FFFD.
pub fn encoded_length(text: &JsString) -> usize {
    text.as_string().map_or(0, |text| text.len())
}

#[wasm_bindgen]
extern "C" {
    pub type TextDecoder;
    #[wasm_bindgen(constructor, catch)]
    pub fn new(label: &JsString) -> Result<TextDecoder, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn decode(this: &TextDecoder, bytes: &Uint8Array) -> Result<JsString, JsValue>;
}
pub fn decode_utf8(bytes: &Uint8Array) -> Output<JsString> {
    TextDecoder::new(&"utf-8".into())?.decode(bytes)
}

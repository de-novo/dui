//! Interfaces that a page sees, written in Rust. The page calls them, and they call the page.
//!
//! A value of the page that can refer back to an object of ours stays in a `WeakMap`. Held here,
//! it would be a root for the collector and keep both alive.
#[cfg(feature = "checks")]
mod checks;
mod exports;
mod fetch;
mod handlers;
mod host;
mod interface;
mod network;
mod request;
mod text;

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::{intern, prelude::*};

type Output<T = JsValue> = Result<T, JsValue>;

/// A fixed text. The engine keeps it after the first use, so that it crosses as a reference.
fn fixed(text: &'static str) -> JsValue {
    JsValue::from_str(intern(text))
}
fn get(object: &JsValue, key: &'static str) -> Output {
    Reflect::get(object, &fixed(key))
}
/// `value?.key`, without a property of a text or a number.
fn field(value: &JsValue, key: &'static str) -> Output {
    if value.is_object() || value.is_function() {
        get(value, key)
    } else {
        Ok(JsValue::UNDEFINED)
    }
}
fn function(object: &JsValue, key: &'static str) -> Output<Function> {
    get(object, key)?.dyn_into()
}
fn call(object: &JsValue, key: &'static str, args: &[JsValue]) -> Output {
    function(object, key)?.apply(object, &args.iter().collect())
}
fn construct(class: &Function, args: &[JsValue]) -> Output {
    Reflect::construct(class, &args.iter().collect::<Array>())
}
/// A plain object, without the fields that are undefined.
fn object(fields: &[(&'static str, JsValue)]) -> Output<Object> {
    let object = Object::new();
    for (name, value) in fields {
        if !value.is_undefined() {
            Reflect::set(&object, &fixed(name), value)?;
        }
    }
    Ok(object)
}

/// The document asks for its first files before anything is installed.
#[wasm_bindgen(start)]
pub fn start() {
    host::watch_panics();
}

/// Installs `fetch` on the window of the document, before the first call of any interface.
#[wasm_bindgen(js_name = installFetch)]
pub fn install_fetch(host: host::Host) -> Output<()> {
    host::bind(host);
    interface::bind_classes()?;
    network::prepare();
    fetch::install()
}
#[wasm_bindgen(js_name = installXhr)]
pub fn install_xhr() -> Output<()> {
    request::install()?;
    #[cfg(feature = "checks")]
    checks::install()?;
    Ok(())
}

/// Whether a call of the page trapped. The stack of this module can then be used up, so the host ends
/// the run, not Rust.
#[wasm_bindgen(js_name = hasLostCall)]
pub fn has_lost_call() -> bool {
    interface::has_lost_call()
}

// `adapters/rust-dom` calls the exports of the document.
#[cfg(feature = "dom")]
use dui_dom as _;

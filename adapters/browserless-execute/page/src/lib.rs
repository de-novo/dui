//! Interfaces that a page sees, written in Rust. The page calls them, and they call the page.
//!
//! A value of the page that can refer back to an object of ours stays in a `WeakMap`. Held here,
//! it would be a root for the collector and keep both alive.
#[cfg(feature = "checks")]
mod checks;
mod handlers;
mod host;
mod interface;
mod request;
mod text;

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;

type Output<T = JsValue> = Result<T, JsValue>;

fn get(object: &JsValue, key: &str) -> Output {
    Reflect::get(object, &key.into())
}
fn function(object: &JsValue, key: &str) -> Output<Function> {
    get(object, key)?.dyn_into()
}
fn call(object: &JsValue, key: &str, args: &[JsValue]) -> Output {
    function(object, key)?.apply(object, &args.iter().collect())
}
fn construct(class: &Function, args: &[JsValue]) -> Output {
    Reflect::construct(class, &args.iter().collect::<Array>())
}
/// A plain object, without the fields that are undefined.
fn object(fields: &[(&str, JsValue)]) -> Output<Object> {
    let object = Object::new();
    for (name, value) in fields {
        if !value.is_undefined() {
            Reflect::set(&object, &(*name).into(), value)?;
        }
    }
    Ok(object)
}

/// Installs the interfaces on the window of the document.
#[wasm_bindgen(js_name = installXhr)]
pub fn install_xhr() -> Output<()> {
    host::watch_panics();
    request::install()?;
    #[cfg(feature = "checks")]
    checks::install()?;
    Ok(())
}

/// The calls of the page that did not come back. Outside of the page there are none, unless one
/// trapped. The stack of this module can then be used up, so the host ends the run, not Rust.
#[wasm_bindgen(js_name = unfinishedCalls)]
pub fn unfinished_calls() -> u32 {
    interface::entered()
}

//! Borrow live module objects from the project without copying their identities.
mod app;
mod bundle;
mod capture;
#[cfg(feature = "checks")]
mod checks;
mod host;
mod lazy;
mod navigation;
mod observation;
mod records;
mod router;
mod session;
mod table;

use session::state;

use js_sys::{Array, Function, Reflect};
use wasm_bindgen::prelude::*;

type Output = Result<JsValue, JsValue>;

fn optional(value: &JsValue, key: &str) -> Output {
    if value.is_null_or_undefined() {
        Ok(JsValue::UNDEFINED)
    } else {
        get(value, key)
    }
}

fn is_element(value: &JsValue) -> bool {
    value.is_object()
        && ["type", "props"]
            .iter()
            .all(|name| Reflect::has(value, &JsValue::from_str(name)) == Ok(true))
}

fn object(fields: &[(&str, JsValue)]) -> Output {
    let value = js_sys::Object::new();
    for (name, field) in fields {
        set(&value, name, field)?;
    }
    Ok(value.into())
}

fn js_string(value: &JsValue) -> Result<String, JsValue> {
    call(&js_sys::global(), "String", std::slice::from_ref(value))?
        .as_string()
        .ok_or_else(|| "expected a string".into())
}

fn error_message(value: &JsValue) -> String {
    if value.is_instance_of::<js_sys::Error>()
        && let Some(message) = get(value, "message").ok().and_then(|v| v.as_string())
    {
        return message;
    }
    js_string(value).unwrap_or_else(|_| "route probe failed".into())
}

// Source owners and matching paths use the same JS host collation as the
// project, with Rust stable ordering for equivalent Unicode strings.
fn compare_labels(a: &str, b: &str) -> std::cmp::Ordering {
    js_sys::JsString::from(a)
        .locale_compare(b, &Array::new(), &js_sys::Object::new())
        .cmp(&0)
}

fn get(object: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    Reflect::get(object, &JsValue::from_str(key))
}

fn set(object: &JsValue, key: &str, value: &JsValue) -> Result<(), JsValue> {
    if Reflect::set(object, &JsValue::from_str(key), value)? {
        Ok(())
    } else {
        Err(format!("failed to set {key}").into())
    }
}

fn call(object: &JsValue, key: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let function = get(object, key)?
        .dyn_into::<Function>()
        .map_err(|_| JsValue::from_str(&format!("expected {key} to be callable")))?;
    let values = args.iter().collect::<Array>();
    function.apply(object, &values)
}

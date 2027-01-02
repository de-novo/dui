//! Event handler IDL attributes (HTML §8.1.8.1): `request.onload = …` on an interface.
use crate::{
    Output, call,
    interface::{Interface, method},
};
use js_sys::{Function, WeakMap};
use wasm_bindgen::prelude::*;

/// Adds `on<name>` for each name. A handler keeps the place in the order of listeners it was first
/// set at. One listener serves every object: it finds the handler by the object of the event, so
/// that nothing here holds the object.
pub fn handler_attributes(interface: &Interface, names: &[&'static str]) -> Output<()> {
    for &name in names {
        let handlers: WeakMap = WeakMap::new();
        let known = handlers.clone();
        let listener = method("", 1, move |event| {
            let target = crate::get(&event.arg(0), "currentTarget")?;
            match known.get(target.unchecked_ref()).dyn_ref::<Function>() {
                Some(handler) => handler.call1(&target, &event.arg(0)),
                None => Ok(JsValue::UNDEFINED),
            }
        })?;
        let known = handlers.clone();
        let read = move |page: crate::interface::Call| {
            let handler = known.get(page.this.unchecked_ref());
            Ok(if handler.is_undefined() {
                JsValue::NULL
            } else {
                handler
            })
        };
        let write = move |page: crate::interface::Call| {
            let key = page.this.unchecked_ref();
            if !handlers.has(key) {
                call(
                    &page.this,
                    "addEventListener",
                    &[name.into(), listener.clone().into()],
                )?;
            }
            let mut value = page.arg(0);
            if !value.is_function() {
                value = JsValue::NULL;
            }
            handlers.set(key, &value);
            Ok(JsValue::UNDEFINED)
        };
        interface.listed(&format!("on{name}"), read, write)?;
    }
    Ok(())
}

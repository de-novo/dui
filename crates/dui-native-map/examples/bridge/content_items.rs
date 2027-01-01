//! Small steps on live values that the content rules share.
use super::collection::{as_number, extend, is_string, string_value};
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn is_object(v: Js) -> bool;
    safe fn integer(v: Js) -> bool;
    safe fn js_string(v: Js) -> Js;
}
fn valid_node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
fn slot(found: Js, key: Js) -> Js {
    let slots = found.field("slots");
    let current = strict_get(slots, key);
    if current == NONE || null(current) {
        let items = array();
        set(slots, key, items);
        items
    } else {
        current
    }
}
fn last_name(v: Js) -> Js {
    if is_string(v) {
        let name = string_value(v);
        text(name.rsplit('.').next().unwrap_or_default())
    } else {
        v
    }
}

#[path = "device/mod.rs"]
mod device;

#[path = "surroundings/mod.rs"]
mod surroundings;
// What the device rules ask of their host. bridge/plain.rs has the same names.
use surroundings::{Outcome, builtins, callback, includes, returned, said};

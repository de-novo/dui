//! Reads and writes on records that several content actions share.
use super::*;

pub(super) fn no() -> Js {
    boolean(false)
}
pub(super) fn member(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
/// The named fields of a record, in this order. An absent one is `undefined`.
pub(super) fn pick<const N: usize>(v: Js, names: [&str; N]) -> Js {
    object(names.map(|name| (name, v.field(name))))
}
pub(super) fn unreadable(message: &str) -> Js {
    builtins::failure("TypeError", message)
}
/// Read a member of a required record. A host exception must not cross the
/// Rust frames, because each one that does leaks a part of the Wasm stack.
pub(crate) fn required(v: Js, key: Js) -> Outcome {
    if !absent(v) {
        return Ok(get(v, key));
    }
    Err(unreadable(&format!(
        "Cannot read properties of {} (reading '{}')",
        string_value(js_string(v)),
        string_value(js_string(key)),
    )))
}
/// A name that no caller may use. It must not pass as an empty answer.
pub(crate) fn unknown(op: &str) -> Js {
    unreadable(&format!("{op} is not an operation"))
}
pub(super) fn push_slots(found: Js, slots: Js) {
    for key in slots.fields() {
        extend(slot(found, key), get(slots, key))
    }
}

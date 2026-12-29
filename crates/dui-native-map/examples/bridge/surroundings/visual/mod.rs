//! Resolve measured appearance, direction and constraint rules while retaining
//! each original SDK handle for callback invocation and object identity.
use super::*;
mod apple;
mod direction;
mod edges;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn apply_three(f: Js, a: Js, b: Js, c: Js) -> Js;
}
fn field(k: &str) -> Js {
    Js(2).field(k)
}
fn rule(k: &str) -> Js {
    field("rule").field(k)
}
fn port(k: &str) -> Js {
    Js(3).field(k)
}
fn first() -> Js {
    at(field("read"), 0)
}
fn last() -> Js {
    entries(field("read")).next_back().unwrap_or(NONE)
}
fn near(k: &str) -> Js {
    apply_one(field("near"), rule(k))
}
fn like(k: Js, v: Js) -> Js {
    apply_pair(field("like"), k, v)
}
fn before(v: Js) -> Js {
    object([("gives", list(&[v]))])
}
fn after(v: Js) -> Js {
    object([("last", list(&[v]))])
}
fn emit(v: Js) -> Js {
    before(like(rule("gives"), v))
}
fn issue(reason: &str) -> Js {
    object([("error", text(reason))])
}
fn node(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
fn fallback(v: Js, other: Js) -> Js {
    if v == NONE || null(v) { other } else { v }
}
fn defaulted(v: Js, other: Js) -> Js {
    if v == NONE { other } else { v }
}
fn transient(k: &str) -> Js {
    apply_one(field("given"), text(k))
}
fn around(k: &str, reason: &str) -> Js {
    apply_pair(field("around"), rule(k), text(reason))
}
#[unsafe(no_mangle)]
pub extern "C" fn visual_context() -> u32 {
    let name = string_value(Js(1));
    match name.as_str() {
        "constraints" | "guides" | "anchors" => edges::apply(&name),
        "ownSides" | "ownOrder" | "ownPicture" | "ownColumns" | "ownOffset" | "scrollbarSide" => {
            direction::apply(&name)
        }
        _ => apple::apply(&name),
    }
    .0
}

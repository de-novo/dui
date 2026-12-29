//! Android builder helpers share object identities with the registered
//! emitters. Keep callbacks scoped to the current invocation.
use super::*;
mod actions;
mod bindings;
mod buttons;
mod choices;
mod compose;
mod entries_cli;
mod facts;
mod fields;
mod lists;
mod material;
mod material2;
mod panels;
mod pickers;
mod ranges;
mod registry;
mod surfaces;
mod table;
mod theme;
mod tokens;
mod views;
mod windows;
fn clone_value(v: Js) -> Outcome {
    single(port("parse"), single(port("serialize"), v)?)
}
fn fail(reason: &str) -> Outcome {
    Err(single(port("error"), text(reason))?)
}
fn part(root: Js, name: Js) -> Outcome {
    let mut stack = vec![root];
    while let Some(value) = stack.pop() {
        if equal(value.field("name"), name) {
            return Ok(value);
        }
        let parts = value.field("parts");
        if truth(parts) {
            stack.extend(entries(parts).rev())
        }
    }
    fail(&format!("no part {}", string_value(name)))
}
fn rule(conditions: Js, style: Js) -> Js {
    object([("if", conditions), ("style", style)])
}
fn put(v: Js, key: &str, value: Js) {
    set(v, text(key), value)
}
fn dispatch() -> Outcome {
    let args = Js(2);
    let get_arg = |i| if i < length(args) { at(args, i) } else { NONE };
    let (a, b, c, d) = (get_arg(0), get_arg(1), get_arg(2), get_arg(3));
    match string_value(Js(1)).as_str() {
        "clone" => clone_value(a),
        "extend" => {
            let entry = clone_value(a)?;
            put(entry, "source", text("measured"));
            single(b, entry)?;
            Ok(entry)
        }
        "part" => part(a, b),
        "restyle" => {
            for name in entries(b) {
                let item = part(a, name)?;
                put(item, "style", spread(item.field("style"), c));
            }
            Ok(NONE)
        }
        "rule" => Ok(rule(a, b)),
        "helpers" => bindings::helpers(),
        "constructor" => bindings::constructor(),
        "controls" => bindings::controls(),
        "design" => bindings::design(a),
        "table" => bindings::table(a, b, c),
        "cli" => entries_cli::cli(
            bindings::design(at(a, 2))?,
            a,
            equal(at(a, 2), text("android-views")),
        ),
        op if op.starts_with("theme-") => theme::apply(op, a, b),
        op if op.starts_with("choice-") => choices::apply(op, a),
        op if op.starts_with("action-") => actions::apply(op, a),
        "view-colors" => tokens::colors(a),
        "button" => buttons::apply(
            "button",
            a,
            bindings::module("android-look/probes")?.field("INSET"),
        ),
        "icon-button" => buttons::apply(
            "icon-button",
            a,
            bindings::module("android-look/probes")?.field("INSET"),
        ),
        "toggle-button" => buttons::apply(
            "toggle-button",
            a,
            bindings::module("android-look/probes")?.field("INSET"),
        ),
        op if op.starts_with("compose-") => compose::apply(op, a, b, c, d),
        op if op.starts_with("window-") => windows::apply(op, a),
        "media-panel" => panels::panel(a),
        op if op.starts_with("surface-") => surfaces::apply(op, a),
        op if op.starts_with("range-") => ranges::apply(op, a),
        op if op.starts_with("picker-") => pickers::apply(op, a),
        op if op.starts_with("list-") => lists::apply(op, a),
        op if op.starts_with("field-") => fields::apply(op, a, b),
        op if op.starts_with("fact-") => facts::apply(op, a, b, c, d),
        op if op.starts_with("view-") => views::apply(op, a, b, c),
        op if op.starts_with("material2-") => {
            material2::build(op.trim_start_matches("material2-"), a)
        }
        op => material::apply(op, a, b, c, d),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn android_look() -> u32 {
    reply(dispatch())
}

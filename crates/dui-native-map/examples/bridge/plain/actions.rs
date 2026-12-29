//! The content actions that run on plain values, with the helpers that they share.
//! bridge/actions/mod.rs has the same names for the live ones.
use super::builtins::wire;
use super::*;
#[path = "../actions/catalog.rs"]
mod catalog;
#[path = "../actions/devices.rs"]
mod devices;

fn member(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
/// The named fields of a record, in this order. An absent one is missing.
fn pick<const N: usize>(v: Js, names: [&str; N]) -> Js {
    object(names.map(|name| (name, v.field(name))))
}
/// A name that no caller may use. It must not pass as an empty answer.
fn unknown(op: &str) -> Js {
    builtins::failure("TypeError", &format!("{op} is not an operation"))
}
/// The words of the application for a label, which can be a rule of its own.
pub(super) fn said(speaker: Js, label: Js) -> Outcome {
    builtins::checked_method(speaker, "say", &[label], "speaker")
}
/// The name under which a table of a platform lists a class.
pub(super) fn class_name(platform: Js, class: Js, rules: Js) -> Outcome {
    catalog::ready()?;
    catalog::name_in(platform, class, rules)
}
/// Run an operation of an area by its name.
pub(super) fn run(name: &str, args: &[Js]) -> Outcome {
    catalog::ready()?;
    let arg = |place: usize| args.get(place).copied().unwrap_or(NONE);
    match name.split_once('.') {
        Some(("catalog", op)) => catalog::apply(op, [arg(0), arg(1), arg(2), arg(3), arg(4)]),
        Some(("device", op)) => devices::apply(op, arg(0), arg(1), arg(2)),
        _ => Err(unknown(name)),
    }
}

//! The content actions that run on plain values, with the helpers that they share.
//! bridge/actions/mod.rs has the same names for the live ones.
use super::builtins::{missing, wire};
use super::*;
#[path = "../actions/catalog.rs"]
mod catalog;
#[path = "../actions/devices.rs"]
mod devices;
#[path = "exchange.rs"]
pub(super) mod exchange;
#[path = "../actions/flutter.rs"]
mod flutter;
#[path = "../surroundings/content/groups.rs"]
mod groups;
#[path = "../actions/records.rs"]
mod records;
#[path = "../actions/tables.rs"]
mod tables;
#[path = "../actions/values.rs"]
mod values;
#[path = "../actions/widgets.rs"]
mod widgets;
pub(super) use records::unknown;
use records::{member, no, pick, push_slots, required};

/// Send a request that holds callbacks. They come back as the same ones.
fn transferred(reader: Js, value: Js) -> Outcome {
    let request = object([("reader", reader), ("value", value)]);
    exchange::exchange(request, reader.is("op", "widget"))
}
/// Plan what a control shows from observed values.
pub(super) fn prepared_value(name: Js, value: Js) -> Outcome {
    builtins::answer(object([("preparation", name), ("value", value)]))
}
fn transfer(action: Js, value: Js) -> Outcome {
    let reader = object([("op", text("widget")), ("action", action)]);
    transferred(reader, value)
}
/// The items of a slot of the control. A slot without a list gets one.
pub(super) fn slot(found: Js, key: Js) -> Js {
    let slots = found.field("slots");
    let known = get(slots, key);
    if !absent(known) {
        return known;
    }
    let items = array();
    set(slots, key, items);
    items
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
/// The tables of the input reader: its names and its conversions.
pub(super) fn tables() -> Outcome {
    builtins::lasting("input tables", || {
        let reader = object([("op", text("tables"))]);
        wire(object([("reader", reader)]))
    })
}
/// The names that the converter gives inputs, and the inputs that it splits.
pub(super) fn names() -> Outcome {
    Ok(at(tables()?, 0))
}
/// Resolve observed values with the plan of this name.
pub(super) fn resolved(action: Js, value: Js) -> Outcome {
    builtins::answer(object([("resolution", action), ("value", value)]))
}
/// Call an operation of another area by its name.
fn call(name: &str, args: &[Js]) -> Outcome {
    let arg = |place: usize| args.get(place).copied().unwrap_or(NONE);
    let all = std::array::from_fn(arg);
    match name.split_once('.') {
        Some(("around", op)) => around::run(op, arg(0), list(&all[1..])),
        Some(("catalog", op)) => catalog::apply(op, all),
        Some(("device", op)) => devices::apply(op, arg(0), arg(1), arg(2)),
        Some(("flutter", op)) => flutter::apply(op, all),
        Some(("readers", op)) => readers::run(op, all),
        Some(("convert", "element")) => convert::element(arg(0), arg(1), arg(2)),
        Some(("convert", "elements")) => convert::elements(arg(0), arg(1), arg(2)),
        Some(("convert", op)) => convert::apply(op, arg(0)),
        Some(("drawings", op)) => {
            let given = args
                .iter()
                .rposition(|&v| v != NONE)
                .map_or(0, |last| last + 1);
            let request = object([("drawing", text(op)), ("value", list(&args[..given]))]);
            builtins::answer(request)
        }
        Some(("geometry", op)) => geometry::apply(op, arg(0), arg(1), arg(2)),
        Some(("schema", op)) => schema::apply(op, arg(0), arg(1)),
        Some(("styles", op)) => styles::apply(op, arg(0), arg(1), arg(2)),
        Some(("sdk", op)) => constructors::apply(op, arg(0), arg(1)),
        Some(("tables", op)) => tables::apply(op, all),
        Some(("values", _)) => values::apply(all),
        Some(("plans", "bundle")) => Ok(member(names()?.field("bundles"), arg(0))),
        Some(("plans", "expandBundles")) => transferred(object([("op", text("expand"))]), arg(0)),
        Some(("plans", "resolve")) => resolved(arg(0), arg(1)),
        Some(("plans", "control")) => {
            let resolution = object([("control", arg(0))]);
            builtins::answer(object([("resolution", resolution), ("value", arg(1))]))
        }
        Some(("navigation", "listed")) => navigation::listed(arg(0), arg(1), arg(2)),
        Some(("tree", op @ ("overlay" | "top" | "tabNumbers"))) => {
            let request = match op {
                "overlay" => object([("place", arg(0)), ("items", arg(1))]),
                "top" => object([("items", arg(0)), ("bar", arg(1))]),
                _ => object([("bar", arg(0))]),
            };
            transfer(object([("tree", text(op))]), request)
        }
        Some(("windows", op)) => windows::act(op, fresh(), arg(0), arg(1)),
        Some(("widgets", op)) => widgets::apply(op, all),
        _ => Err(unknown(name)),
    }
}
/// The same, from outside of the actions.
pub(super) fn run(name: &str, args: &[Js]) -> Outcome {
    catalog::ready()?;
    call(name, args)
}

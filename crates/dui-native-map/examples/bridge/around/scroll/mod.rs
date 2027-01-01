//! Rules of scrolled, measured and grouped elements.
use super::*;
mod compose;
mod measured;
mod parents;
mod viewport;
use callback as call;
const CAROUSEL: [&str; 1] = ["carouselItems"];
const SCROLL: [&str; 13] = [
    "scrollStart",
    "zeroOffset",
    "pageEnds",
    "fillRemaining",
    "shrinkingHeader",
    "clippedOverlap",
    "collapsingBackground",
    "restingBackground",
    "middleTitle",
    "shrinkingRow",
    "columnsByWidth",
    "crossOrder",
    "sliverStack",
];
const COMPOSE: [&str; 11] = [
    "fitInside",
    "fitOutside",
    "alignPlace",
    "pages",
    "windowBlur",
    "windowWidth",
    "popupPlace",
    "layoutResult",
    "tabPlace",
    "parallax",
    "laterFacts",
];
const PARENT: [&str; 9] = [
    "tableColumns",
    "usualMargins",
    "groupMargins",
    "gridLines",
    "weightSum",
    "largestChild",
    "goneChildren",
    "ignoredGravity",
    "goneSibling",
];
const INSET: [&str; 3] = ["safeArea", "viewLimits", "keyboard"];
const PAIR: [&str; 7] = [
    "clipMode",
    "textScale",
    "imageCenter",
    "decodedSize",
    "boxInLine",
    "lineOfFont",
    "eachRow",
];
const DEFAULTS: [&str; 5] = [
    "chipPadding",
    "searchBarWidth",
    "touchSize",
    "indicatorLine",
    "focusLayer",
];
const ANCHORS: [&str; 4] = ["pointedRect", "shrunkText", "cornerOffset", "scaledCell"];

/// The rules by the module that names them.
pub(super) fn tables() -> Js {
    let table = |step: &str, names: &[&str]| rules(&format!("scroll.{step}"), NONE, names);
    let measures = |names: &[&str]| table("measured", names);
    object([
        ("carouselRules", table("viewport", &CAROUSEL)),
        ("scrollRules", table("viewport", &SCROLL)),
        ("composeRules", table("compose", &COMPOSE)),
        ("androidParentRules", table("parent", &PARENT)),
        ("insetRules", measures(&INSET)),
        ("pairRules", measures(&PAIR)),
        ("toolbarRules", measures(&["selectionToolbar"])),
        ("composeDefaultRules", measures(&DEFAULTS)),
        ("appleAnchorRules", measures(&ANCHORS)),
    ])
}
fn missing(message: &str) -> Js {
    builtins::missing(text(message))
}
fn no_length() -> Js {
    builtins::failure("RangeError", "Invalid array length")
}
fn unit_dp() -> Js {
    object([("unit", text("dp"))])
}
fn dp(on: Js) -> Js {
    object([("unit", text("dp")), ("on", on)])
}
fn gives(row: Js) -> Js {
    object([("gives", list(&[row]))])
}
fn each(list: Js) -> impl DoubleEndedIterator<Item = Js> {
    entries(list)
}
fn model(property: &str, kind: &str, value: Js, unit: Js, on: Js) -> Js {
    let n = dui_native_map::foundation::number::six_decimals(as_number(value));
    let part = object([("kind", text(kind)), ("value", numeric(n))]);
    if kind == "length" {
        set(part, text("unit"), unit)
    }
    let extra = fresh();
    if truth(on) {
        set(extra, text("on"), on)
    }
    set(
        extra,
        text("model"),
        object([("property", text(property)), ("value", part)]),
    );
    extra
}
/// A fact that only counts when somebody gave it.
fn optional(around: Js, key: Js) -> Outcome {
    member(around, "ifGiven")?;
    single(if_given(around), key)
}
fn clear(by: Js, edges: Js) -> Outcome {
    let value = object([("by", by), ("edges", edges)]);
    Ok(or(asked("preparation", text("clear"), value)?, NONE))
}
/// A change that a rule makes to each fact of the element.
fn change(kind: &str, items: Js, values: Js) -> Js {
    bind("scroll.changed", list(&[text(kind), items, values]))
}
/// The shares of the items. A hole in the list stays one.
fn weights(given: Js) -> Outcome {
    let name = text("flexWeights");
    let values = single(given, name)?;
    if absent(values) {
        return Ok(NONE);
    }
    mapped(values, "given(...)?", "map", |_, v| number(v, name))
}
fn page(value: Js) -> Js {
    let rest = fresh();
    let size = value.field("pageSize");
    if !absent(value) {
        for key in value.fields() {
            if !equal(key, text("pageSize")) {
                define(rest, key, get(value, key))
            }
        }
    }
    object([("pageSize", size), ("rest", rest)])
}
/// A list of columns, such as `0,2`, or `*` for all of them.
fn columns(value: Js) -> Js {
    if absent(value) || equal(value, text("*")) {
        return value;
    }
    let out = array();
    for part in string_value(js_string(value)).split(',') {
        append(out, numeric(as_number(text(part))))
    }
    out
}
fn channels(value: Js) -> Outcome {
    if !is_array(value) {
        return Ok(NONE);
    }
    mapped(value, "value", "map", |_, v| Ok(numeric(as_number(v))))
}
pub(super) fn apply(step: &str, held: Js, a: Js) -> Outcome {
    let name = string_value(at(held, 0));
    match step {
        "viewport" => viewport::run(&name, a),
        "compose" => compose::run(&name, a),
        "parent" => parents::run(&name, a),
        "measured" => measured::run(&name, a),
        "changed" => Ok(parents::changed(at(held, 0), at(held, 1), at(held, 2), a)),
        "dropped" => Ok(measured::dropped(at(held, 0), at(held, 1), a)),
        _ => Err(builtins::failure("Error", "Unknown step of a scroll rule")),
    }
}

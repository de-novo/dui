//! Preserve the original row and paint the observed movement in reading order.
use super::*;
fn rest(v: Js, given: Js) -> Option<f64> {
    let enabled = |key: &str| given.field(key) == NONE || given.yes(key);
    match string_value(last(v)).as_str() {
        "Settled" => Some(0.),
        "StartToEnd" if enabled("enableDismissFromStartToEnd") => Some(1.),
        "EndToStart" if enabled("enableDismissFromEndToStart") => Some(-1.),
        _ => None,
    }
}
fn share(given: Js) -> Option<f64> {
    let mut current = given.field("currentValue");
    if current == NONE {
        current = text("Settled")
    }
    let mut target = given.field("targetValue");
    if target == NONE {
        target = current
    }
    let from = rest(current, given)?;
    let to = rest(target, given)?;
    if from == to {
        return Some(from);
    }
    let p = given.field("progress");
    if !finite(p) {
        return None;
    }
    let n = as_number(p);
    (0.0..=1.0).contains(&n).then_some(from + (to - from) * n)
}
fn relative() -> Js {
    list(&[text("position"), text("relative")])
}
pub(super) fn swipe(found: Js, value: Js, given: Js) -> Outcome {
    let Some(share) = share(given) else {
        return Ok(boolean(false));
    };
    let items = flat_one(list(&[value]));
    if !entries(items).all(|v| is_string(v) || node(v)) {
        return Ok(boolean(false));
    }
    let declarations = list(&[relative()]);
    if share != 0. {
        let side = if equal(last(given.field("layoutDirection")), text("Rtl")) {
            "right"
        } else {
            "left"
        };
        append(
            declarations,
            list(&[text(side), add(js_string(numeric(share * 100.)), text("%"))]),
        )
    }
    let row = object([
        ("type", text("content")),
        ("declares", declarations),
        ("children", found.field("children")),
    ]);
    let overlay = overlay("behind", items)?;
    set(found, text("children"), list(&[overlay, row]));
    append(found.field("style"), relative());
    Ok(NONE)
}
fn dp(v: Js) -> Js {
    object([("value", add(v, numeric(0.))), ("unit", text("dp"))])
}
fn style(found: Js, name: &str, value: Js) {
    append(found.field("style"), list(&[text(name), value]))
}
pub(super) fn pull(found: Js, value: Js, rule: Js, given: Js) -> Js {
    if !equal(value, boolean(false)) && !equal(value, boolean(true)) {
        return boolean(false);
    }
    let mut fraction = given.field("distanceFraction");
    if fraction == NONE {
        fraction = numeric(if truth(value) { 1. } else { 0. })
    }
    let mut maximum = given.field("maxDistance");
    if maximum == NONE {
        maximum = rule.field("pulled")
    }
    if !finite(fraction) || !finite(maximum) {
        return boolean(false);
    }
    let size = as_number(rule.field("size"));
    let down = as_number(fraction) * as_number(maximum) - size;
    let xy = object([("x", dp(numeric(0.))), ("y", dp(numeric(down)))]);
    let operations = list(&[object([("translate", xy)])]);
    style(
        found,
        "transform",
        object([("kind", text("transforms")), ("operations", operations)]),
    );
    if as_number(fraction) > 0. || truth(value) {
        let elevation = given.field("elevation");
        let high = if absent(elevation) {
            rule.field("high")
        } else if absent(elevation.field("value")) {
            elevation
        } else {
            elevation.field("value")
        };
        style(
            found,
            "elevation",
            spread(object([("kind", text("length"))]), dp(high)),
        )
    }
    if down < 0. || down.is_nan() {
        let inset = object([
            ("top", dp(numeric(-down))),
            ("right", dp(numeric(-size))),
            ("bottom", dp(numeric(-size))),
            ("left", dp(numeric(-size))),
        ]);
        let clips = list(&[object([("shape", object([("inset", inset)]))])]);
        style(
            found,
            "clipShape",
            object([("kind", text("clipShape")), ("clips", clips)]),
        )
    }
    NONE
}

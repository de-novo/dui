//! The items, colors and sizes that a content rule writes into the slots, the numbers and the style
//! of a control.
use super::*;
use crate::pulses::{Pulse, pulse};
#[path = "layout.rs"]
mod layout;

/// Whether a rule could read its value.
type Checked = Result<bool, Js>;

fn names(v: Js, allowed: &[&str]) -> bool {
    is_object(v)
        && v.fields()
            .all(|k| allowed.iter().any(|s| equal(k, text(s))))
}
fn share(found: Js, items: Js, rule: Js) -> Checked {
    if !is_array(items) || length(items) != 1 {
        return Ok(false);
    }
    let item = at(items, 0);
    let label = if is_string(item) {
        item
    } else {
        if !item.is("type", "Foundation.URL") {
            return Ok(false);
        }
        let s = item.field("arguments").field("string");
        if !is_string(s) {
            return Ok(false);
        }
        let host = builtins::url_host(s)?;
        if !truth(host) {
            return Ok(false);
        }
        set(found, text("variant"), text("link"));
        host
    };
    append(slot(found, rule.field("sharedItems")), label);
    Ok(true)
}
fn swatches(found: Js, colors: Js, rule: Js, given: Js) -> Checked {
    if !is_array(colors) || length(colors) == 0 {
        return Ok(false);
    }
    let mut checked = Vec::new();
    for i in 0..length(colors) {
        if !has(colors, numeric(f64::from(i))) {
            checked.push(None);
            continue;
        }
        let v = at(colors, i);
        if !is_string(v) {
            return Ok(false);
        }
        let s = string_value(v);
        if !matches!(s.len(), 7 | 9)
            || !s.starts_with('#')
            || !s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Ok(false);
        }
        checked.push(Some(s.to_ascii_lowercase()));
    }
    let picture = required(given, rule.field("picture"))?;
    let items = slot(found, rule.field("swatches"));
    for value in checked {
        let Some(s) = value else {
            append(items, NONE);
            continue;
        };
        let color = object([("kind", text("color")), ("value", text(&s))]);
        let item = object([
            ("control", object([("kind", text("menu-swatch"))])),
            ("declares", list(&[list(&[text("accentColor"), color])])),
        ]);
        if truth(picture) {
            set(item, text("slots"), object([("icon", list(&[picture]))]))
        }
        append(items, item)
    }
    Ok(true)
}
fn cell(found: Js, value: Js, rule: Js, given: Js) -> Checked {
    let n = builtins::parse_float(value)?;
    let editing = equal(required(given, text("editing"))?, boolean(true));
    let label = if editing {
        if !finite(n) {
            return Ok(false);
        }
        let digits = required(given, rule.field("numberCell").field("digits"))?;
        builtins::fixed(n, digits)?
    } else {
        js_string(value)
    };
    append(slot(found, text("text")), label);
    if editing {
        set(found.field("numbers"), text("cell"), numeric(1.));
        append(found.field("states"), text("focused"))
    }
    Ok(true)
}
fn animate(turn: bool, found: Js, v: Js, rule: Js) -> bool {
    if !integer(v) {
        return false;
    }
    let write = |key: &str, n| set(found.field("numbers"), text(key), numeric(n));
    match pulse(turn, as_number(v), || {
        as_number(rule.field(if turn { "turns" } else { "bounces" }))
    }) {
        Pulse::Invalid => return false,
        Pulse::Value => {}
        Pulse::Complete => write("complete", 1.),
        Pulse::Turn(n) => write("turn", n),
        Pulse::Bar(bounce) => {
            write("pulsing", 1.);
            if let Some(x) = bounce {
                write("bounce", x)
            }
        }
    }
    true
}
fn offsets(found: Js, v: Js, rule: Js, given: Js) -> Checked {
    let mut key = last_name(required(given, rule.field("by"))?);
    if key == NONE || null(key) {
        key = rule.field("usual")
    }
    let property = required(rule.field("offsets"), key)?;
    if !finite(v) || !truth(property) {
        return Ok(false);
    }
    if truth(v) {
        append(
            found.field("style"),
            list(&[
                property,
                object([("kind", text("length")), ("value", v), ("unit", text("px"))]),
            ]),
        )
    }
    Ok(true)
}
fn widths(found: Js, v: Js, rule: Js, given: Js) -> Checked {
    if !equal(v, boolean(true)) {
        return Ok(equal(v, boolean(false)));
    }
    let wanted = required(given, rule.field("equalWidths"))?;
    let track = if as_number(wanted) >= 0. {
        object([("value", wanted), ("unit", text("px"))])
    } else {
        object([("fr", numeric(1.))])
    };
    let grid = object([("kind", text("tracks")), ("tracks", list(&[track]))]);
    for (property, value) in [
        ("display", text("grid")),
        ("gridAutoFlow", text("column")),
        ("gridAutoColumns", grid),
    ] {
        append(found.field("style"), list(&[text(property), value]))
    }
    Ok(true)
}
fn insets(found: Js, v: Js, rule: Js) -> bool {
    let sides = if valid_node(v) {
        v.field("arguments")
    } else {
        v
    };
    if !names(sides, &["top", "left", "bottom", "right"])
        || !sides.fields().all(|key| finite(get(sides, key)))
    {
        return false;
    }
    for key in sides.fields() {
        let n = get(sides, key);
        if truth(n) {
            set(
                found.field("numbers"),
                text(&format!(
                    "{}-{}",
                    string_value(rule.field("insets")),
                    string_value(key)
                )),
                n,
            )
        }
    }
    true
}
fn shadow(found: Js, v: Js, rule: Js, given: Js) -> Checked {
    if null(v) {
        return Ok(true);
    }
    let color = call("tree.tint", &[v])?;
    if !truth(color) {
        return Ok(false);
    }
    let title = required(given, rule.field("titleShadow"))?;
    if !is_string(title) {
        return Ok(title == NONE);
    }
    let node = object([
        ("type", text("shadow")),
        ("declares", list(&[list(&[text("color"), color])])),
        ("children", list(&[title])),
    ]);
    set(found.field("slots"), text("shadow"), list(&[node]));
    Ok(true)
}
fn shadow_offset(found: Js, v: Js) -> bool {
    let args = v.field("arguments");
    let offset = args.field("shadowOffset");
    if !valid_node(v) || !(args == NONE || null(args) || names(args, &["shadowOffset"])) {
        return false;
    }
    if offset == NONE {
        return true;
    }
    if !names(offset, &["width", "height"]) {
        return false;
    }
    let values = ["width", "height"].map(|key| {
        let n = offset.field(key);
        if n == NONE { numeric(0.) } else { n }
    });
    if !values.iter().all(|&n| finite(n)) {
        return false;
    }
    for (key, n) in ["shadow-x", "shadow-y"].into_iter().zip(values) {
        set(found.field("numbers"), text(key), n)
    }
    true
}
pub(super) fn act(key: &str, found: Js, v: Js, context: Js) -> Outcome {
    let (rule, given) = (context.field("rule"), context.field("given"));
    let valid = match key {
        "sharedItems" => share(found, v, rule)?,
        "swatches" => swatches(found, v, rule, given)?,
        "numberCell" => cell(found, v, rule, given)?,
        "turns" | "bounces" => animate(key == "turns", found, v, rule),
        "widthOf" => {
            let width = if is_array(v) {
                at(v, 0)
            } else {
                v.field("width")
            };
            let some = as_number(width) > 0.;
            if some {
                set(found.field("numbers"), rule.field("widthOf"), width)
            }
            some
        }
        "shareOf" => {
            let some = integer(v) && as_number(v) >= 1.;
            if some {
                let share = numeric(1. / as_number(v));
                set(found.field("numbers"), rule.field("shareOf"), share)
            }
            some
        }
        "offsets" => offsets(found, v, rule, given)?,
        "equalWidths" => widths(found, v, rule, given)?,
        "insets" => insets(found, v, rule),
        "titleShadow" => shadow(found, v, rule, given)?,
        "shadowOffset" => shadow_offset(found, v),
        other => layout::apply(other, found, v, rule, given)?,
    };
    Ok(if valid { NONE } else { no() })
}

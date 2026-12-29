//! Apply content rules directly to the current converter's slots, numbers and style.
//! Mutable arrays and references stay in the call-local JS handle table.
use super::collection::{as_number, extend, is_string, string_value};
use super::*;
use crate::pulses::{Pulse, pulse};
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn is_object(v: Js) -> bool;
    safe fn integer(v: Js) -> bool;
    safe fn parse_float(v: Js) -> Js;
    safe fn fixed(v: Js, digits: Js) -> Js;
    safe fn js_string(v: Js) -> Js;
    safe fn url_host(v: Js) -> Js;
    safe fn apply_one(f: Js, v: Js) -> Js;
}
fn valid_node(v: Js) -> bool {
    is_object(v) && is_string(v.field("type"))
}
fn names(v: Js, allowed: &[&str]) -> bool {
    is_object(v)
        && v.fields()
            .all(|k| allowed.iter().any(|s| equal(k, text(s))))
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
fn share(found: Js, items: Js, rule: Js) -> bool {
    if !is_array(items) || length(items) != 1 {
        return false;
    }
    let item = at(items, 0);
    let label = if is_string(item) {
        item
    } else {
        if !item.is("type", "Foundation.URL") {
            return false;
        }
        let s = item.field("arguments").field("string");
        if !is_string(s) {
            return false;
        }
        let host = url_host(s);
        if !truth(host) {
            return false;
        }
        set(found, text("variant"), text("link"));
        host
    };
    append(slot(found, rule.field("sharedItems")), label);
    true
}
fn swatches(found: Js, colors: Js, rule: Js, given: Js) -> bool {
    if !is_array(colors) || length(colors) == 0 {
        return false;
    }
    let mut checked = Vec::new();
    for i in 0..length(colors) {
        if !has(colors, numeric(f64::from(i))) {
            checked.push(None);
            continue;
        }
        let v = at(colors, i);
        if !is_string(v) {
            return false;
        }
        let s = string_value(v);
        if !matches!(s.len(), 7 | 9)
            || !s.starts_with('#')
            || !s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return false;
        }
        checked.push(Some(s.to_ascii_lowercase()));
    }
    let picture = strict_get(given, rule.field("picture"));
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
    true
}
fn cell(found: Js, value: Js, rule: Js, given: Js) -> bool {
    let n = parse_float(value);
    let editing = equal(strict_get(given, text("editing")), boolean(true));
    let label = if editing {
        if !finite(n) {
            return false;
        }
        fixed(
            n,
            strict_get(given, rule.field("numberCell").field("digits")),
        )
    } else {
        js_string(value)
    };
    append(slot(found, text("text")), label);
    if editing {
        set(found.field("numbers"), text("cell"), numeric(1.));
        append(found.field("states"), text("focused"))
    }
    true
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
#[path = "content_layout.rs"]
mod layout;
fn last_name(v: Js) -> Js {
    if is_string(v) {
        let name = string_value(v);
        text(name.rsplit('.').next().unwrap_or_default())
    } else {
        v
    }
}
fn offsets(found: Js, v: Js, rule: Js, given: Js) -> bool {
    let mut key = last_name(strict_get(given, rule.field("by")));
    if key == NONE || null(key) {
        key = rule.field("usual")
    }
    let property = strict_get(rule.field("offsets"), key);
    if !finite(v) || !truth(property) {
        return false;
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
    true
}
fn widths(found: Js, v: Js, rule: Js, given: Js) -> bool {
    if !equal(v, boolean(true)) {
        return equal(v, boolean(false));
    }
    let wanted = strict_get(given, rule.field("equalWidths"));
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
    true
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
fn shadow(found: Js, v: Js, rule: Js, given: Js) -> bool {
    if null(v) {
        return true;
    }
    let color = apply_one(Js(5), v);
    if !truth(color) {
        return false;
    }
    let title = strict_get(given, rule.field("titleShadow"));
    if !is_string(title) {
        return title == NONE;
    }
    let node = object([
        ("type", text("shadow")),
        ("declares", list(&[list(&[text("color"), color])])),
        ("children", list(&[title])),
    ]);
    set(found.field("slots"), text("shadow"), list(&[node]));
    true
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
#[unsafe(no_mangle)]
pub extern "C" fn content_item() -> u32 {
    let (key, found, v, ctx) = (Js(1), Js(2), Js(3), Js(4));
    let (rule, given) = (ctx.field("rule"), ctx.field("given"));
    let valid = match string_value(key).as_str() {
        "sharedItems" => share(found, v, rule),
        "swatches" => swatches(found, v, rule, given),
        "numberCell" => cell(found, v, rule, given),
        "turns" | "bounces" => animate(equal(key, text("turns")), found, v, rule),
        "widthOf" => {
            let width = if is_array(v) {
                at(v, 0)
            } else {
                v.field("width")
            };
            if as_number(width) > 0. {
                set(found.field("numbers"), rule.field("widthOf"), width);
                true
            } else {
                false
            }
        }
        "shareOf" => {
            if integer(v) && as_number(v) >= 1. {
                set(
                    found.field("numbers"),
                    rule.field("shareOf"),
                    numeric(1. / as_number(v)),
                );
                true
            } else {
                false
            }
        }
        "offsets" => offsets(found, v, rule, given),
        "equalWidths" => widths(found, v, rule, given),
        "insets" => insets(found, v, rule),
        "titleShadow" => shadow(found, v, rule, given),
        "shadowOffset" => shadow_offset(found, v),
        other => return layout::apply(other, found, v, rule, given).0,
    };
    if valid { NONE } else { boolean(false) }.0
}

#[path = "navigation.rs"]
mod navigation;

#[path = "device/mod.rs"]
mod device;
#[path = "device/modifiers.rs"]
mod modifiers;

#[path = "surroundings/mod.rs"]
mod surroundings;
// What the device rules ask of their host. bridge/plain.rs has the same names.
use surroundings::{Outcome, builtins, callback, includes, returned, said};

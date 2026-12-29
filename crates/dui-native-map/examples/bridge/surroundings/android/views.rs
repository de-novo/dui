//! Drawable measurements, resource lookups and scoped theme replacement.
use super::*;
mod lists;
fn flags(v: Js) -> Js {
    js_string(fallback(v, || text("")))
}
fn size(v: Js, what: &str) -> Js {
    let n = |k: &str| number(v.field(k), text(&format!("the {k} of {what}")));
    object([("width", n("width")), ("height", n("height"))])
}
fn padding(v: Js) -> Js {
    let out = fresh();
    for key in ["left", "top", "right", "bottom"] {
        let value = fallback(v.field(key), || numeric(0.));
        put(
            out,
            key,
            if is_object(value) {
                fallback(value.field("value"), || Js(4))
            } else {
                value
            },
        )
    }
    out
}
fn share(k: &str) -> Js {
    let v = given(k);
    if v == NONE {
        NONE
    } else if is_object(v) || null(v) {
        object([("percent", number(strict_get(v, text("value")), text(k)))])
    } else {
        number(v, text(k))
    }
}
fn resource(prefix: &str, v: Js) -> Js {
    let raw = string_value(js_string(v));
    text(&format!(
        "{prefix}{}",
        raw.rsplit('/').next().unwrap_or_default()
    ))
}
pub(super) fn pick(v: Js, theme: Js) -> Js {
    if is_array(v) {
        let out = array();
        resize(out, length(v));
        for i in 0..length(v) {
            let key = numeric(f64::from(i));
            if has(v, key) {
                set(out, key, pick(at(v, i), theme))
            }
        }
        return out;
    }
    if !is_object(v) {
        return v;
    }
    if is_string(v.field("api")) {
        let key = plan("themeLink", v.field("api")).field("key");
        if key != NONE {
            return if own(theme, key) { get(theme, key) } else { v };
        }
    }
    let out = fresh();
    for k in v.fields() {
        define(out, k, pick(get(v, k), theme))
    }
    out
}
fn levels(kind: &str) -> Js {
    let clipped = kind == "clippedByLevel";
    let level = || around("level", "the level of the drawable");
    let raw = if clipped {
        level()
    } else {
        fallback(
            apply_one(context("around").field("ifGiven"), rule("level")),
            || fallback(given("level"), level),
        )
    };
    let level = number(raw, rule("level"));
    let bounds = size(around("bounds", "the size of the drawable"), "the drawable");
    if clipped {
        return write(
            kind,
            object([
                ("level", level),
                ("bounds", bounds),
                ("axes", flags(given("clipOrientation"))),
                ("gravity", flags(fallback(near("gravity"), || text("left")))),
            ]),
        );
    }
    let least = if yes(given("useIntrinsicSizeAsMinimum")) {
        size(around("picture", "the size of the picture"), "the picture")
    } else {
        NONE
    };
    write(
        kind,
        object([
            ("level", level),
            ("bounds", bounds),
            ("least", least),
            ("width", share("scaleWidth")),
            ("height", share("scaleHeight")),
            (
                "gravity",
                flags(fallback(given("scaleGravity"), || text("left"))),
            ),
        ]),
    )
}
fn animator() -> Js {
    let file = given("stateListAnimator");
    if null(file) {
        return fresh();
    }
    let states = if is_array(file) {
        file
    } else {
        read(resource("R.animator.", file), "the states of the animator")
    };
    if !is_array(states) {
        return apply_one(port("invalidStates"), states);
    }
    let (fields, rows) = (array(), array());
    for row in entries(states) {
        let state = row.field("state");
        let sets = row.field("sets");
        for key in sets.fields() {
            let value = get(sets, key);
            append(
                rows,
                object([("key", key), ("state", state), ("value", value)]),
            );
            append(
                fields,
                object([
                    ("key", key),
                    ("state", boolean(truth(state))),
                    ("numeric", boolean(is_number(value))),
                ]),
            );
        }
    }
    writes(
        "stateAnimator",
        object([("fields", fields), ("properties", rule("properties"))]),
        rows,
    )
}
pub(super) fn apply(k: &str) -> Option<Js> {
    Some(match k {
        "themed" => {
            let theme = read(
                resource("R.style.", last().field("value")),
                "the values of the theme",
            );
            object([("theme", theme), ("scope", rule("on"))])
        }
        "ratioOfPicture" => {
            if !yes(given("adjustViewBounds")) {
                return Some(fresh());
            }
            let picture = size(around("picture", "the size of the picture"), "the picture");
            if negative_zero(picture.field("height")) {
                put(picture, "height", text("-0"))
            }
            write(k, picture)
        }
        "clippedByLevel" | "scaledByLevel" => levels(k),
        "statePadding" => {
            let values = around("paddings", "the padding of each state of the drawable");
            let names = keys(values);
            let states = array();
            for key in entries(names) {
                append(states, padding(get(values, key)))
            }
            write(
                k,
                object([
                    ("variable", boolean(yes(given("variablePadding")))),
                    ("names", names),
                    ("states", states),
                ]),
            )
        }
        "opticalBounds" => {
            if !equal(given("layoutMode"), text("opticalBounds")) {
                return Some(fresh());
            }
            let insets = around("insets", "the optical insets of the child");
            write(k, object([("states", list(&[padding(insets)]))]))
        }
        "iconSpace" => write(
            k,
            object([
                ("gives", rule("gives")),
                ("reserved", given("iconSpaceReserved")),
            ]),
        ),
        "stateAnimator" => animator(),
        "outline" => {
            let provider = given("outlineProvider");
            let back = if equal(provider, text("background")) || equal(provider, text("none")) {
                NONE
            } else {
                near("background")
            };
            write(
                k,
                object([
                    ("provider", provider),
                    ("gives", rule("gives")),
                    ("shadows", rule("shadows")),
                    ("corners", boolean(back.yes("corners"))),
                    ("shape", fallback(back.field("shape"), || text("rectangle"))),
                ]),
            )
        }
        "clippedChildren" => write(k, object([("clip", given("clipChildren"))])),
        "otherAnchor" => {
            let anchor = read(
                field_name(rule("bounds"), "@", given("dropDownAnchor")),
                "the place of the view from which the list hangs",
            );
            let base = around("bounds", "the place of the view itself");
            let pos = |v: Js, k: &str| number(v.field(k), text(k));
            write(
                k,
                object([
                    ("left", pos(anchor, "left")),
                    ("x", pos(base, "left")),
                    ("bottom", pos(anchor, "bottom")),
                    ("y", pos(base, "top")),
                    ("right", pos(anchor, "right")),
                ]),
            )
        }
        "barParts" => write(
            k,
            object([
                ("flags", flags(given("displayOptions"))),
                ("parts", rule("parts")),
                ("gives", rule("gives")),
            ]),
        ),
        "selectorOrder" => write(k, object([("top", given("drawSelectorOnTop"))])),
        _ => return lists::apply(k),
    })
}

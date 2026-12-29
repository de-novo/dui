//! Drawable measurements, resource lookups and scoped theme replacement.
use super::*;
mod lists;
fn flags(v: Js) -> Js {
    js_string(fallback(v, || text("")))
}
fn size(v: Js, what: &str) -> Outcome {
    Ok(object([
        (
            "width",
            number(v.field("width"), text(&format!("the width of {what}")))?,
        ),
        (
            "height",
            number(v.field("height"), text(&format!("the height of {what}")))?,
        ),
    ]))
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
fn share(k: &str) -> Outcome {
    let v = given(k)?;
    Ok(if v == NONE {
        NONE
    } else if is_object(v) || null(v) {
        object([("percent", number(strict_get(v, text("value")), text(k))?)])
    } else {
        number(v, text(k))?
    })
}
fn resource(prefix: &str, v: Js) -> Js {
    let raw = string_value(js_string(v));
    text(&format!(
        "{prefix}{}",
        raw.rsplit('/').next().unwrap_or_default()
    ))
}
pub(super) fn pick(v: Js, theme: Js) -> Outcome {
    if is_array(v) {
        let out = array();
        resize(out, length(v));
        for i in 0..length(v) {
            let key = numeric(f64::from(i));
            if has(v, key) {
                set(out, key, pick(at(v, i), theme)?)
            }
        }
        return Ok(out);
    }
    if !is_object(v) {
        return Ok(v);
    }
    if is_string(v.field("api")) {
        let key = plan("themeLink", v.field("api"))?.field("key");
        if key != NONE {
            return Ok(if own(theme, key) { get(theme, key) } else { v });
        }
    }
    let out = fresh();
    for k in v.fields() {
        define(out, k, pick(get(v, k), theme)?)
    }
    Ok(out)
}
fn levels(kind: &str) -> Outcome {
    let clipped = kind == "clippedByLevel";
    let mut raw = if clipped {
        NONE
    } else {
        single(context("around").field("ifGiven"), rule("level"))?
    };
    if !clipped && absent(raw) {
        raw = given("level")?
    }
    if absent(raw) {
        raw = around("level", "the level of the drawable")?
    }
    let level = number(raw, rule("level"))?;
    let bounds = size(
        around("bounds", "the size of the drawable")?,
        "the drawable",
    )?;
    if clipped {
        return write(
            kind,
            object([
                ("level", level),
                ("bounds", bounds),
                ("axes", flags(given("clipOrientation")?)),
                (
                    "gravity",
                    flags(fallback(near("gravity")?, || text("left"))),
                ),
            ]),
        );
    }
    let least = if yes(given("useIntrinsicSizeAsMinimum")?) {
        size(around("picture", "the size of the picture")?, "the picture")?
    } else {
        NONE
    };
    write(
        kind,
        object([
            ("level", level),
            ("bounds", bounds),
            ("least", least),
            ("width", share("scaleWidth")?),
            ("height", share("scaleHeight")?),
            (
                "gravity",
                flags(fallback(given("scaleGravity")?, || text("left"))),
            ),
        ]),
    )
}
fn animator() -> Outcome {
    let file = given("stateListAnimator")?;
    if null(file) {
        return Ok(fresh());
    }
    let states = if is_array(file) {
        file
    } else {
        read(resource("R.animator.", file), "the states of the animator")?
    };
    if !is_array(states) {
        return single(port("invalidStates"), states);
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
pub(super) fn apply(k: &str) -> Outcome {
    Ok(match k {
        "themed" => {
            let theme = read(
                resource("R.style.", last().field("value")),
                "the values of the theme",
            )?;
            object([("theme", theme), ("scope", rule("on"))])
        }
        "ratioOfPicture" => {
            if !yes(given("adjustViewBounds")?) {
                return Ok(fresh());
            }
            let picture = size(around("picture", "the size of the picture")?, "the picture")?;
            if negative_zero(picture.field("height")) {
                put(picture, "height", text("-0"))
            }
            write(k, picture)?
        }
        "clippedByLevel" | "scaledByLevel" => levels(k)?,
        "statePadding" => {
            let values = around("paddings", "the padding of each state of the drawable")?;
            let names = keys(values);
            let states = array();
            for key in entries(names) {
                append(states, padding(get(values, key)))
            }
            write(
                k,
                object([
                    ("variable", boolean(yes(given("variablePadding")?))),
                    ("names", names),
                    ("states", states),
                ]),
            )?
        }
        "opticalBounds" => {
            if !equal(given("layoutMode")?, text("opticalBounds")) {
                return Ok(fresh());
            }
            let insets = around("insets", "the optical insets of the child")?;
            write(k, object([("states", list(&[padding(insets)]))]))?
        }
        "iconSpace" => write(
            k,
            object([
                ("gives", rule("gives")),
                ("reserved", given("iconSpaceReserved")?),
            ]),
        )?,
        "stateAnimator" => animator()?,
        "outline" => {
            let provider = given("outlineProvider")?;
            let back = if equal(provider, text("background")) || equal(provider, text("none")) {
                NONE
            } else {
                near("background")?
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
            )?
        }
        "clippedChildren" => write(k, object([("clip", given("clipChildren")?)]))?,
        "otherAnchor" => {
            let anchor = read(
                field_name(rule("bounds"), "@", given("dropDownAnchor")?),
                "the place of the view from which the list hangs",
            )?;
            let base = around("bounds", "the place of the view itself")?;

            write(
                k,
                object([
                    ("left", number(anchor.field("left"), text("left"))?),
                    ("x", number(base.field("left"), text("left"))?),
                    ("bottom", number(anchor.field("bottom"), text("bottom"))?),
                    ("y", number(base.field("top"), text("top"))?),
                    ("right", number(anchor.field("right"), text("right"))?),
                ]),
            )?
        }
        "barParts" => write(
            k,
            object([
                ("flags", flags(given("displayOptions")?)),
                ("parts", rule("parts")),
                ("gives", rule("gives")),
            ]),
        )?,
        "selectorOrder" => write(k, object([("top", given("drawSelectorOnTop")?)]))?,
        _ => lists::apply(k)?,
    })
}

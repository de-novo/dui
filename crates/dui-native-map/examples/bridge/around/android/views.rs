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
                fallback(value.field("value"), builtins::nil)
            } else {
                value
            },
        )
    }
    out
}
fn share(c: Context, k: &str) -> Outcome {
    let v = c.given(k)?;
    Ok(if v == NONE {
        NONE
    } else if is_object(v) || null(v) {
        object([("percent", number(member(v, "value")?, text(k))?)])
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
        return mapped(v, "value", "map", |_, item| pick(item, theme));
    }
    if !is_object(v) {
        return Ok(v);
    }
    if is_string(v.field("api")) {
        let key = plan("themeLink", v.field("api"))?.field("key");
        if key != NONE {
            return Ok(if own(whole(theme)?, key) {
                get(theme, key)
            } else {
                v
            });
        }
    }
    let out = fresh();
    for k in v.fields() {
        define(out, k, pick(get(v, k), theme)?)
    }
    Ok(out)
}
fn levels(c: Context, kind: &str) -> Outcome {
    let clipped = kind == "clippedByLevel";
    let mut raw = if clipped {
        NONE
    } else {
        single(c.field("ifGiven"), c.rule("level"))?
    };
    if !clipped && absent(raw) {
        raw = c.given("level")?
    }
    if absent(raw) {
        raw = c.around("level", "the level of the drawable")?
    }
    let level = number(raw, c.rule("level"))?;
    let bounds = size(
        c.around("bounds", "the size of the drawable")?,
        "the drawable",
    )?;
    if clipped {
        return write(
            c,
            kind,
            object([
                ("level", level),
                ("bounds", bounds),
                ("axes", flags(c.given("clipOrientation")?)),
                (
                    "gravity",
                    flags(fallback(c.near("gravity")?, || text("left"))),
                ),
            ]),
        );
    }
    let least = if yes(c.given("useIntrinsicSizeAsMinimum")?) {
        size(
            c.around("picture", "the size of the picture")?,
            "the picture",
        )?
    } else {
        NONE
    };
    write(
        c,
        kind,
        object([
            ("level", level),
            ("bounds", bounds),
            ("least", least),
            ("width", share(c, "scaleWidth")?),
            ("height", share(c, "scaleHeight")?),
            (
                "gravity",
                flags(fallback(c.given("scaleGravity")?, || text("left"))),
            ),
        ]),
    )
}
fn animator(c: Context) -> Outcome {
    let file = c.given("stateListAnimator")?;
    if null(file) {
        return Ok(fresh());
    }
    let states = if is_array(file) {
        file
    } else {
        c.read(resource("R.animator.", file), "the states of the animator")?
    };
    if !is_array(states) {
        member(states, "flatMap")?;
        return Err(type_error("states.flatMap is not a function"));
    }
    let (fields, rows) = (array(), array());
    for row in entries(states) {
        let state = row.field("state");
        let sets = whole(row.field("sets"))?;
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
        c,
        "stateAnimator",
        object([("fields", fields), ("properties", c.rule("properties"))]),
        rows,
    )
}
pub(super) fn apply(c: Context, k: &str) -> Outcome {
    Ok(match k {
        "themed" => {
            let theme = c.read(
                resource("R.style.", c.last().field("value")),
                "the values of the theme",
            )?;
            object([("theme", theme), ("scope", c.rule("on"))])
        }
        "ratioOfPicture" => {
            if !yes(c.given("adjustViewBounds")?) {
                return Ok(fresh());
            }
            let picture = size(
                c.around("picture", "the size of the picture")?,
                "the picture",
            )?;
            if is_negative_zero(picture.field("height")) {
                put(picture, "height", text("-0"))
            }
            write(c, k, picture)?
        }
        "clippedByLevel" | "scaledByLevel" => levels(c, k)?,
        "statePadding" => {
            let values = whole(c.around("paddings", "the padding of each state of the drawable")?)?;
            let names = keys(values);
            let states = array();
            for key in entries(names) {
                append(states, padding(get(values, key)))
            }
            write(
                c,
                k,
                object([
                    ("variable", boolean(yes(c.given("variablePadding")?))),
                    ("names", names),
                    ("states", states),
                ]),
            )?
        }
        "opticalBounds" => {
            if !equal(c.given("layoutMode")?, text("opticalBounds")) {
                return Ok(fresh());
            }
            let insets = c.around("insets", "the optical insets of the child")?;
            write(c, k, object([("states", list(&[padding(insets)]))]))?
        }
        "iconSpace" => write(
            c,
            k,
            object([
                ("gives", c.rule("gives")),
                ("reserved", c.given("iconSpaceReserved")?),
            ]),
        )?,
        "stateAnimator" => animator(c)?,
        "outline" => {
            let provider = c.given("outlineProvider")?;
            let back = if equal(provider, text("background")) || equal(provider, text("none")) {
                NONE
            } else {
                c.near("background")?
            };
            write(
                c,
                k,
                object([
                    ("provider", provider),
                    ("gives", c.rule("gives")),
                    ("shadows", c.rule("shadows")),
                    ("corners", boolean(back.yes("corners"))),
                    ("shape", fallback(back.field("shape"), || text("rectangle"))),
                ]),
            )?
        }
        "clippedChildren" => write(c, k, object([("clip", c.given("clipChildren")?)]))?,
        "otherAnchor" => {
            let anchor = c.read(
                field_name(c.rule("bounds"), "@", c.given("dropDownAnchor")?),
                "the place of the view from which the list hangs",
            )?;
            let base = c.around("bounds", "the place of the view itself")?;

            write(
                c,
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
            c,
            k,
            object([
                ("flags", flags(c.given("displayOptions")?)),
                ("parts", c.rule("parts")),
                ("gives", c.rule("gives")),
            ]),
        )?,
        "selectorOrder" => write(c, k, object([("top", c.given("drawSelectorOnTop")?)]))?,
        _ => lists::apply(c, k)?,
    })
}

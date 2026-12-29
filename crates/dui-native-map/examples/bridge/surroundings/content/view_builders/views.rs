//! Framework views reserve space for font extents unless overridden.
use super::*;
fn highlights(extra: Js) -> Js {
    let out = array();
    for (state, token) in [
        ("hovered", "$hovered"),
        ("focused", "$highlight"),
        ("pressed", "$pressed"),
    ] {
        let conditions = array();
        if extra != NONE {
            for item in entries(extra) {
                append(conditions, item)
            }
        }
        append(conditions, text(state));
        append(out, rule(conditions, object([("background", text(token))])));
    }
    out
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    Ok(match op {
        "view-look" => {
            let out = object([("source", text("measured"))]);
            if b != NONE && length(b) > 0 {
                put(
                    out,
                    "open",
                    mapped(b, |_, item| {
                        Ok(if is_string(item) {
                            object([("what", item)])
                        } else {
                            item
                        })
                    })?,
                )
            }
            let style = spread(
                object([("fontExtentPadding", text("font-extents"))]),
                a.field("style"),
            );
            put(out, "root", spread(a, object([("style", style)])));
            out
        }
        "view-text" => {
            let out = object([("name", a)]);
            if truth(b) {
                put(out, "type", b)
            }
            if truth(c) {
                put(out, "style", c)
            }
            put(out, "slot", a);
            out
        }
        "view-centred" => object([
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
        ]),
        "view-states" => object([
            ("hovered", text("$hovered")),
            ("focused", text("$highlight")),
            ("pressed", text("$pressed")),
        ]),
        "view-reach" => numeric(20.),
        "view-highlights" => highlights(a),
        "view-halo" => {
            let style = spread(object([("position", text("absolute"))]), b);
            put(style, "square", a);
            put(style, "borderRadius", numeric(as_number(a) / 2.));
            let when = highlights(NONE);
            if c != NONE {
                for item in entries(c) {
                    append(when, item)
                }
            }
            object([("name", text("halo")), ("style", style), ("when", when)])
        }
        "view-tinted" => {
            let out = object([
                ("author", text(&format!("control{}Color", string_value(a)))),
                ("else", b),
            ]);
            if truth(c) {
                put(out, "opacity", c)
            }
            out
        }
        _ => NONE,
    })
}

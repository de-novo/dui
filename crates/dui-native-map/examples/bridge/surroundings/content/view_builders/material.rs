//! Material view deltas and state layers. Registries supply their own
//! recorded controls, styles and callbacks.
use super::*;
fn shares(hover: f64, press: f64, focus: f64) -> Js {
    object([
        ("hovered", numeric(hover)),
        ("pressed", numeric(press)),
        ("focused", numeric(focus)),
    ])
}
fn layers(ink: Js, shares: Js, style: Js) -> Js {
    let out = array();
    for (name, state, conditions) in [
        (
            "hover",
            "hovered",
            &["hovered", "!disabled", "!pressed", "!focused"][..],
        ),
        ("press", "pressed", &["pressed", "!disabled"][..]),
        (
            "focus",
            "focused",
            &["focused", "!disabled", "!pressed"][..],
        ),
    ] {
        let only = list(&conditions.iter().map(|s| text(s)).collect::<Vec<_>>());
        let base = object([
            ("inset", numeric(0.)),
            ("borderRadius", text("inherit")),
            ("background", field_name(ink, "/", shares.field(state))),
        ]);
        append(
            out,
            object([
                ("name", text(name)),
                ("only", only),
                ("style", spread(base, style)),
            ]),
        );
    }
    out
}
fn recolor(parts: Js, variants: Js, ink: Js, shares: Js) {
    for one in entries(parts) {
        let state = match string_value(one.field("name")).as_str() {
            "hover" => "hovered",
            "press" => "pressed",
            "focus" => "focused",
            _ => continue,
        };
        let mut when = one.field("when");
        if absent(when) {
            when = array();
            put(one, "when", when)
        }
        let conditions = if is_array(variants) {
            list(&populated(variants).map(|(_, v)| v).collect::<Vec<_>>())
        } else {
            list(&[variants])
        };
        append(
            when,
            rule(
                conditions,
                object([("background", field_name(ink, "/", shares.field(state)))]),
            ),
        )
    }
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js, d: Js) -> Outcome {
    Ok(match op {
        "amount" => object([("times", a), ("percent", numeric(100.)), ("plus", b)]),
        "halo" => {
            let style = spread(object([("position", text("absolute"))]), d);
            put(style, "square", numeric(40.));
            put(style, "borderRadius", numeric(9999.));
            put(style, "background", c);
            object([("name", a), ("only", b), ("style", style)])
        }
        "agrees" => {
            if (as_number(a) - as_number(b)).abs() <= 0.5 {
                a
            } else {
                return fail(&format!(
                    "{} is {}, not {}",
                    string_value(c),
                    string_value(b),
                    string_value(a)
                ));
            }
        }
        "paddingOf" => text(
            if as_number(a.field("frame").field("height"))
                / as_number(a.field("font").field("size"))
                > 1.25
            {
                "font-extents"
            } else {
                "none"
            },
        ),
        "own" => object([("textAlign", text("center"))]),
        "self" => object([("pixelSnapping", text("auto"))]),
        "round" => numeric(9999.),
        "onColor" => shares(0.08, 0.2, 0.24),
        "onSurface" => shares(0.04, 0.1, 0.12),
        "layers" => layers(a, b, c),
        "recolored" => {
            recolor(a, b, c, d);
            NONE
        }
        "text" => object([
            ("name", a),
            ("type", b),
            ("slot", a),
            ("style", spread(object([("whiteSpace", text("nowrap"))]), c)),
        ]),
        "icon" => {
            let name = if b == NONE { text("icon") } else { b };
            object([
                ("name", name),
                ("slot", name),
                ("style", object([("square", a)])),
            ])
        }
        "layered" => {
            for check in entries(b) {
                facts::call(a, "paint", &[at(check, 0), at(check, 1), at(check, 2)])?;
            }
            NONE
        }
        _ => NONE,
    })
}

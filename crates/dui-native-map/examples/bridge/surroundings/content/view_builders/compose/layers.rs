//! State layers inherit the content color and preserve each rule's conditions.
use super::*;
fn is_layer(part: Js) -> bool {
    matches!(
        string_value(part.field("name")).as_str(),
        "hover" | "press" | "focus"
    )
}
fn opacity(part: Js) -> Result<f64, Js> {
    let background = strict_get(strict_get(part, text("style")), text("background"));
    if !is_string(background) {
        let split = background.field("split");
        // Bind the receiver through Function.prototype.bind. A callable may
        // shadow its own call property, and split itself can be a getter.
        if !absent(split)
            && let Ok(bound) = facts::call(port("bind").field("bind"), "call", &[split, background])
        {
            let pieces = single(bound, text("/"))?;
            return Ok(as_number(strict_get(pieces, numeric(1.))));
        }
        let reason = if absent(background) {
            format!(
                "Cannot read properties of {} (reading 'split')",
                string_value(js_string(background))
            )
        } else {
            "one.style.background.split is not a function".into()
        };
        return Err(single(port("typeError"), text(&reason))?);
    }
    let color = string_value(background);
    Ok(color
        .split('/')
        .nth(1)
        .map_or(f64::NAN, |s| as_number(text(s))))
}
fn faded(color: Js, fraction: f64) -> Js {
    let color = string_value(color);
    let mut fields = color.split('/');
    let name = fields.next().unwrap_or_default();
    let own = fields.next().map_or(1., |s| as_number(text(s)));
    let amount = own * fraction * 1000.;
    let rounded = if amount.fract() == -0.5 {
        amount.ceil()
    } else {
        amount.round()
    };
    add(text(&format!("{name}/")), numeric(rounded / 1000.))
}
fn layer(root: Js, name: Js, only: Js, amount: f64, style: Js) -> Js {
    let rules = root.field("when");
    if absent(rules) {
        strict_get(rules, text("filter"));
    }
    let when = array();
    for item in entries(rules) {
        let color = item.field("style").field("color");
        if truth(color) {
            let conditions = item.field("if");
            if includes(only, text("!disabled")) && includes(conditions, text("disabled")) {
                continue;
            }
            append(
                when,
                rule(conditions, buttons::background(faded(color, amount))),
            )
        }
    }
    let style = if style == NONE {
        object([("inset", numeric(0.))])
    } else {
        spread(fresh(), style)
    };
    put(style, "borderRadius", text("inherit"));
    let color = root.field("style").field("color");
    if truth(color) {
        put(style, "background", faded(color, amount))
    }
    object([
        ("name", name),
        ("only", only),
        ("style", style),
        ("when", when),
    ])
}
fn recolor(root: Js, part: Js) -> Outcome {
    Ok(layer(
        root,
        part.field("name"),
        part.field("only"),
        opacity(part)?,
        NONE,
    ))
}
pub(super) fn follow(root: Js) -> Outcome {
    let parts = mapped(root.field("parts"), |_, part| {
        Ok(if is_layer(part) {
            recolor(root, part)?
        } else {
            part
        })
    })?;
    put(root, "parts", parts);
    Ok(NONE)
}
fn button_parts(base: Js) -> Js {
    base.field("controls")
        .field("button")
        .field("root")
        .field("parts")
}
fn layers(root: Js, base: Js) -> Outcome {
    let out = array();
    for part in entries(button_parts(base)).filter(|&part| is_layer(part)) {
        append(out, recolor(root, part)?)
    }
    Ok(out)
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js, d: Js) -> Outcome {
    Ok(match op {
        "compose-opacity" => numeric(opacity(a)?),
        "compose-follow" => return follow(a),
        "compose-layer" => {
            let args = Js(2);
            layer(
                a,
                b,
                c,
                as_number(d),
                if length(args) > 4 { at(args, 4) } else { NONE },
            )
        }
        "compose-layers" => return layers(a, b),
        "compose-layers-of" => {
            return layers(
                object([("style", object([("color", b)])), ("when", array())]),
                a,
            );
        }
        "compose-pressed" => numeric(opacity(
            entries(button_parts(a))
                .find(|item| equal(item.field("name"), text("press")))
                .unwrap_or(NONE),
        )?),
        _ => unreachable!(),
    })
}

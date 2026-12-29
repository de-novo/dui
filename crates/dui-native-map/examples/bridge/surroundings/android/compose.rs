//! Resolve Compose values against observed window, display and font facts.
use super::*;
fn inner(item: Js) -> Js {
    item.unwrapped()
}
fn arg(key: &str) -> Js {
    inner(context("args").field(key))
}
fn inset(item: Js) -> Outcome {
    if absent(item) {
        Ok(numeric(0.))
    } else {
        number(inner(item), text("an inset"))
    }
}
fn display(name: &str, input: Js) -> Outcome {
    pair(port("display"), text(name), input)
}
fn missing(message: Js) -> Outcome {
    single(port("missing"), message)
}
fn insets() -> Outcome {
    let given = entries(rule("of"))
        .map(|name| read(name, "the parts of the screen that the system covers"))
        .collect::<Result<Vec<_>, _>>()?;
    let edges = rule("edges");
    let direction = if includes(edges, text("start")) {
        around("direction", "whether the text runs from left to right")?
    } else {
        NONE
    };
    let input = object([("edges", edges), ("direction", direction)]);
    let sides = display("insets", input)?;
    let values = fresh();
    for edge in entries(sides) {
        let widths = array();
        for part in &given {
            append(widths, inset(get(*part, edge))?)
        }
        define(values, edge, widths)
    }
    display("insets", spread(input, object([("values", values)])))
}
fn density() -> Outcome {
    measure(number(
        around("density", "the pixels of the screen in one dp")?,
        rule("density"),
    )?)
}
fn surface() -> Outcome {
    let surface = arg("surface");
    if no(around(
        "isTinted",
        "whether surfaces are tinted by their elevation",
    )?) {
        return Ok(surface);
    }
    let height = add(
        number(
            around("above", "the elevation of the surfaces around the element")?,
            rule("above"),
        )?,
        inset(context("args").field("elevation"))?,
    );
    if equal(height, numeric(0.)) {
        return Ok(surface);
    }
    let tint = arg("surfaceTint");
    if is_array(tint) && !is_array(surface) {
        return missing(text(
            "The value has the tint of a surface without the color of the surface",
        ));
    }
    pair(
        port("androidValue"),
        text("surface"),
        object([
            ("surface", surface),
            ("height", height),
            ("tint", tint),
            ("api", rule("tint")),
        ]),
    )
}
fn cells() -> Outcome {
    let v = context("fact").field("value");
    let columns = single(port("serialize"), fallback(v.field("columns"), || text("")))?;
    let axis = display(
        "gridAxis",
        object([("rule", context("rule")), ("columns", columns)]),
    )?;
    let room = number(
        read(axis.field("room"), "the room for the grid")?,
        axis.field("room"),
    )?;
    let ends = array();
    for k in entries(axis.field("ends")) {
        append(ends, inset(get(v, k))?)
    }
    let name = context("name");
    let key = get(rule("sizes"), name);
    let size = number(inner(get(context("args"), key)), key)?;
    let gap = inset(get(v, axis.field("gap")))?;
    let result = display(
        "cells",
        object([
            ("name", name),
            ("room", room),
            ("ends", ends),
            ("size", size),
            ("gap", gap),
        ]),
    )?;
    if !result.yes("item") {
        return Ok(result);
    }
    let sizes = pair(
        port("repeated"),
        result.field("count"),
        result.field("item"),
    )?;
    Ok(object([("cells", result.field("cells")), ("sizes", sizes)]))
}
fn family() -> Outcome {
    let mut value = object([("args", context("args"))]);
    let seen = array();
    loop {
        if is_string(value) && !string_value(value).starts_with("R.") {
            return Ok(value);
        }
        if is_object(value) {
            if includes(seen, value) {
                return single(port("cycle"), value);
            }
            append(seen, value)
        }
        if is_array(value) && length(value) > 0 {
            value = inner(at(value, 0));
            continue;
        }
        let args = fallback(value.field("args"), fresh);
        let mut next = None;
        for name in entries(rule("members")) {
            if truth(pair(port("member"), name, args)?) {
                next = Some(inner(get(args, name)));
                break;
            }
        }
        if let Some(child) = next {
            value = child;
            continue;
        }
        let file = if is_string(value) {
            value
        } else {
            value.field("file")
        };
        if !truth(file) {
            return missing(text("The value names no font"));
        }
        return pair(
            context("around"),
            field_name(rule("name"), "@", file),
            add(text("the family name in the font "), js_string(file)),
        );
    }
}
fn resolve() -> Outcome {
    let name = string_value(Js(1));
    match name.as_str() {
        "insets" => insets(),
        "greatestInsets" => {
            let part = arg("rulers").field("api");
            if !truth(part) {
                return missing(text("The value names no part of the system"));
            }
            read(
                add(js_string(part), text("@maximum")),
                "the greatest insets of that part",
            )
        }
        "hairline" => {
            let input = object([("lines", rule("lines")), ("path", context("path"))]);
            let v = display("hairline", input)?;
            if !v.yes("needDensity") {
                return Ok(v);
            }
            display("hairline", spread(input, object([("density", density()?)])))
        }
        "tonalSurface" => surface(),
        "wallpaper" => {
            let role = arg("role");
            if !is_string(role) {
                return missing(text("The value names no role of the color scheme"));
            }
            let mut key = String::new();
            for c in string_value(role).chars() {
                if c.is_ascii_uppercase() {
                    key.push('_')
                }
                key.push(c.to_ascii_lowercase())
            }
            read(
                pair(port("replace"), rule("color"), text(&key))?,
                "the colors that the system makes from the wallpaper",
            )
        }
        "cells" => cells(),
        "shiftOfAscent" => {
            let mut share = get(rule("shares"), context("name"));
            if absent(share) {
                share = number(arg("multiplier"), text("multiplier"))?
            }
            let ratio = number(
                around("density", "the pixels of the screen in one dp")?,
                rule("density"),
            )?;
            let ascent = number(
                around("ascent", "the ascent of the font at its size")?,
                rule("ascent"),
            )?;
            display(
                "shiftOfAscent",
                object([
                    ("share", share),
                    ("density", measure(ratio)?),
                    ("ascent", ascent),
                ]),
            )
        }
        "family" => family(),
        "outlineResult" | "callbackResult" => {
            let result = arg("result");
            if result == NONE {
                return missing(add(
                    js_string(context("api")),
                    text(" is code of the app, and the facts do not include what it returns"),
                ));
            }
            if name == "outlineResult" {
                return Ok(object([("shape", text("Outline")), ("outline", result)]));
            }
            if !truth(rule("as")) {
                return Ok(result);
            }
            let out = spread(fresh(), rule("with"));
            define(out, rule("as"), result);
            Ok(out)
        }
        _ => Ok(NONE),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn compose_choice() -> u32 {
    reply(resolve())
}

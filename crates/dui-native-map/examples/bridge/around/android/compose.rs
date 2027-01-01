//! Resolve Compose values against observed window, display and font facts.
use super::*;
fn inner(item: Js) -> Js {
    item.unwrapped()
}
fn arg(c: Context, key: &str) -> Js {
    inner(c.field("args").field(key))
}
fn inset(item: Js) -> Outcome {
    if absent(item) {
        Ok(numeric(0.))
    } else {
        number(inner(item), text("an inset"))
    }
}
fn display(name: &str, input: Js) -> Outcome {
    operation("readers.display", &[text(name), input])
}
fn unknown(message: Js) -> Outcome {
    Err(missing(message))
}
fn insets(c: Context) -> Outcome {
    let given = entries(c.rule("of"))
        .map(|name| c.read(name, "the parts of the screen that the system covers"))
        .collect::<Result<Vec<_>, _>>()?;
    let edges = c.rule("edges");
    let direction = if includes(edges, text("start")) {
        c.around("direction", "whether the text runs from left to right")?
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
fn density(c: Context) -> Outcome {
    measure(number(
        c.around("density", "the pixels of the screen in one dp")?,
        c.rule("density"),
    )?)
}
fn surface(c: Context) -> Outcome {
    let surface = arg(c, "surface");
    if no(c.around("isTinted", "whether surfaces are tinted by their elevation")?) {
        return Ok(surface);
    }
    let height = add(
        number(
            c.around("above", "the elevation of the surfaces around the element")?,
            c.rule("above"),
        )?,
        inset(c.field("args").field("elevation"))?,
    );
    if equal(height, numeric(0.)) {
        return Ok(surface);
    }
    let tint = arg(c, "surfaceTint");
    if is_array(tint) && !is_array(surface) {
        return unknown(text(
            "The value has the tint of a surface without the color of the surface",
        ));
    }
    operation(
        "readers.androidValue",
        &[
            text("surface"),
            object([
                ("surface", surface),
                ("height", height),
                ("tint", tint),
                ("api", c.rule("tint")),
            ]),
        ],
    )
}
fn cells(c: Context) -> Outcome {
    let v = c.field("fact").field("value");
    let columns = builtins::serialize(fallback(v.field("columns"), || text("")))?;
    let axis = display(
        "gridAxis",
        object([("rule", c.field("rule")), ("columns", columns)]),
    )?;
    let room = number(
        c.read(axis.field("room"), "the room for the grid")?,
        axis.field("room"),
    )?;
    let ends = array();
    for k in entries(axis.field("ends")) {
        append(ends, inset(get(v, k))?)
    }
    let name = c.field("name");
    let key = get(c.rule("sizes"), name);
    let size = number(inner(get(c.field("args"), key)), key)?;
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
    let sizes = repeated(result.field("count"), result.field("item"))?;
    Ok(object([("cells", result.field("cells")), ("sizes", sizes)]))
}
fn family(c: Context) -> Outcome {
    let mut value = object([("args", c.field("args"))]);
    let seen = array();
    loop {
        if is_string(value) && !string_value(value).starts_with("R.") {
            return Ok(value);
        }
        if is_object(value) {
            if includes(seen, value) {
                return Err(builtins::cycle());
            }
            append(seen, value)
        }
        if is_array(value) && length(value) > 0 {
            value = inner(at(value, 0));
            continue;
        }
        let args = fallback(value.field("args"), fresh);
        let mut next = None;
        for name in entries(c.rule("members")) {
            if in_record(name, args)? {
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
            return unknown(text("The value names no font"));
        }
        return pair(
            c.field("around"),
            field_name(c.rule("name"), "@", file),
            add(text("the family name in the font "), js_string(file)),
        );
    }
}
pub(super) fn resolve(c: Context, name: &str) -> Outcome {
    match name {
        "insets" => insets(c),
        "greatestInsets" => {
            let part = arg(c, "rulers").field("api");
            if !truth(part) {
                return unknown(text("The value names no part of the system"));
            }
            c.read(
                add(js_string(part), text("@maximum")),
                "the greatest insets of that part",
            )
        }
        "hairline" => {
            let input = object([("lines", c.rule("lines")), ("path", c.field("path"))]);
            let v = display("hairline", input)?;
            if !v.yes("needDensity") {
                return Ok(v);
            }
            display(
                "hairline",
                spread(input, object([("density", density(c)?)])),
            )
        }
        "tonalSurface" => surface(c),
        "wallpaper" => {
            let role = arg(c, "role");
            if !is_string(role) {
                return unknown(text("The value names no role of the color scheme"));
            }
            let mut key = String::new();
            for c in string_value(role).chars() {
                if c.is_ascii_uppercase() {
                    key.push('_')
                }
                key.push(c.to_ascii_lowercase())
            }
            c.read(
                replaced(c.rule("color"), text(&key))?,
                "the colors that the system makes from the wallpaper",
            )
        }
        "cells" => cells(c),
        "shiftOfAscent" => {
            let mut share = get(c.rule("shares"), c.field("name"));
            if absent(share) {
                share = number(arg(c, "multiplier"), text("multiplier"))?
            }
            let ratio = number(
                c.around("density", "the pixels of the screen in one dp")?,
                c.rule("density"),
            )?;
            let ascent = number(
                c.around("ascent", "the ascent of the font at its size")?,
                c.rule("ascent"),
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
        "family" => family(c),
        "outlineResult" | "callbackResult" => {
            let result = arg(c, "result");
            if result == NONE {
                return unknown(add(
                    js_string(c.field("api")),
                    text(" is code of the app, and the facts do not include what it returns"),
                ));
            }
            if name == "outlineResult" {
                return Ok(object([("shape", text("Outline")), ("outline", result)]));
            }
            if !truth(c.rule("as")) {
                return Ok(result);
            }
            let out = spread(fresh(), c.rule("with"));
            define(out, c.rule("as"), result);
            Ok(out)
        }
        _ => Ok(NONE),
    }
}

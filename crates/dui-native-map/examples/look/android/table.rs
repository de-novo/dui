//! Build the Android tables in registration order. Reference layers supply
//! glyphs only for actual uses outside control part names.
use super::super::flat::flat;
use super::writing::drop_member;
use super::*;
/// A look that another one starts from.
fn recorded(name: &str) -> Outcome {
    let table = super::super::parsed(name).map_err(|error| text(&error))?;
    Ok(live(&table))
}
fn merge(target: Js, source: Js) {
    if absent(source) {
        return;
    }
    for key in entries(keys(source)) {
        define(target, key, get(source, key))
    }
}
fn build_controls(registry: Js, input: Js, measure: bool) -> Outcome {
    let out = fresh();
    for key in entries(keys(registry)) {
        let mut entry = registry::built(key, get(registry, key), input)?;
        if measure {
            entry = spread(entry, object([("source", text("measured"))]))
        }
        define(out, key, entry)
    }
    if measure {
        for key in entries(keys(out)) {
            let style = get(out, key).field("root").field("style");
            drop_member(style, "pixelSnapping")
        }
    }
    Ok(out)
}
pub(super) fn views(measured: Js, known: Js, design: Js) -> Outcome {
    let colors = spread(
        known.field("colors"),
        run(&string_value(design.field("colorsOf")), measured, NONE)?,
    );
    let facts = bindings::facts(measured, colors);
    let built = build_controls(design.field("controls"), facts, false)?;
    let out = spread(
        known,
        object([
            (
                "sources",
                spread(known.field("sources"), design.field("sources")),
            ),
            ("colors", colors),
            (
                "glyphs",
                spread(known.field("glyphs"), design.field("glyphs")),
            ),
            ("controls", spread(known.field("controls"), built)),
        ]),
    );
    Ok(clone_value(out))
}
fn used_names(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once("\"name\":\"") {
        let Some((_, tail)) = after.split_once('"') else {
            break;
        };
        out.push_str(before);
        rest = tail;
    }
    out.push_str(rest);
    out
}
fn glyphs(base: Js, others: &[Js], own_glyphs: Js, controls: Js) -> Outcome {
    let used = used_names(&flat(&fact_of(&value(controls)), "").map_err(|error| text(&error))?);
    let borrowed = fresh();
    for one in others.iter().rev() {
        merge(borrowed, one.field("glyphs"))
    }
    let chosen = fresh();
    for key in entries(keys(borrowed)) {
        if !own(base.field("glyphs"), key)
            && !own(own_glyphs, key)
            && used.contains(&format!("\"{}\"", string_value(key)))
        {
            define(
                chosen,
                key,
                spread(get(borrowed, key), object([("source", text("drawn"))])),
            )
        }
    }
    merge(chosen, own_glyphs);
    Ok(chosen)
}
fn system(source: Js, suffix: Js) -> Outcome {
    if !is_string(source) {
        let msg = if absent(source) {
            format!(
                "Cannot read properties of {} (reading 'match')",
                string_value(js_string(source))
            )
        } else {
            "measured.source.match is not a function or its return value is not iterable".into()
        };
        return Err(failure("TypeError", text(&msg)));
    }
    let text_of = string_value(source);
    let prefix = "Material Components for Android ";
    for rest in text_of.split(prefix).skip(1) {
        let len = rest
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b'.')
            .count();
        if len > 0 {
            return Ok(field_name(
                text(prefix),
                &rest[..len],
                fallback(suffix, || text("")),
            ));
        }
    }
    Err(failure(
        "TypeError",
        text("object null is not iterable (cannot read property Symbol(Symbol.iterator))"),
    ))
}
pub(super) fn build(design: Js, measured: Js) -> Outcome {
    let from = design.field("from");
    let mut base = NONE;
    let mut others = Vec::new();
    let mut controls = Vec::new();
    for key in entries(keys(from)) {
        let table = recorded(&string_value(get(from, key)))?;
        if equal(key, text("material3")) {
            base = table
        } else {
            others.push(table);
            controls.push((key, table.field("controls")))
        }
    }
    let colors = run(&string_value(design.field("colorsOf")), measured, NONE)?;
    let facts = bindings::facts(measured, spread(base.field("colors"), colors));
    let input = object([("base", base.field("controls"))]);
    for (key, value) in controls {
        define(input, key, value)
    }
    put(input, "facts", facts);
    let built = build_controls(design.field("controls"), input, true)?;
    let glyphs = glyphs(base, &others, design.field("glyphs"), built)?;
    let system = system(measured.field("source"), design.field("name"))?;
    let typography = object([
        ("glyphAdvanceRounding", text("device-pixel")),
        ("textWidthRounding", text("device-pixel")),
        ("letterSpacingEdges", text("trim")),
        ("pixelSnapping", text("text-pixel")),
    ]);
    Ok(clone_value(object([
        ("schemaVersion", numeric(1.)),
        ("look", design.field("look")),
        ("system", system),
        ("extends", text("material3")),
        ("base", typography),
        ("sources", design.field("sources")),
        ("colors", colors),
        (
            "text",
            run(&string_value(design.field("textsOf")), measured, base)?,
        ),
        ("glyphs", glyphs),
        ("controls", built),
    ])))
}

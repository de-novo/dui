//! Resolve size-dependent styles against live builder callbacks. A callback
//! can itself enter look-tools, so its arguments belong to the caller's frame.
use super::*;

fn push(items: Js, item: Js) {
    items.set(items.field("length"), item)
}
fn merge(dst: Js, src: Js) {
    if src != Js::UNDEFINED && src != Js::NULL {
        for key in src.keys() {
            dst.set(key, src.at(key));
        }
    }
}
pub(super) fn origin() -> Js {
    let zero = Js::object();
    zero.write("x", Js::num(0.));
    zero.write("y", Js::num(0.));
    zero
}

operation!(apple_sized, |style| {
    let sizes = apple_sizes_list();
    let regular = invoke(style, array_of([Js::literal("regular")]));
    let entries = Js::array();
    for size in sizes.items().filter(|size| size.text() != "regular") {
        let delta = size_delta(regular, invoke(style, array_of([size])));
        if delta.keys().next().is_some() {
            let entry = Js::object();
            entry.write("if", array_of([only(size, sizes)]));
            entry.write("style", delta);
            push(entries, entry);
        }
    }
    let result = Js::object();
    result.write("regular", regular);
    result.write("entries", entries);
    Ok(result)
});

fn placed(f: Js, name: Js, mark: Js, drawn: Js, from: Js, end: Js) -> Reply {
    let position = mark_position_of(mark, from, end, true);
    let shape = Js::object();
    merge(shape, drawn);
    shape.write("viewBox", position.field("viewBox"));
    apple::glyph(f, name, shape)?;
    Ok(position.field("style"))
}
operation!(apple_placed, |f, name, mark, drawn, from, end| placed(
    f, name, mark, drawn, from, end
));

fn measured(f: Js, spec: Js, sizes: Js, draw: bool) -> Reply {
    let name = spec.field("name");
    let probe = spec.field("probe");
    let id = |size| invoke(spec.field("id"), array_of([size]));
    // Finish selection before any drawing can register a glyph or change a case.
    let selected = sizes
        .items()
        .filter(|&size| {
            let case = f.field("cases").at(id(size));
            if case == Js::UNDEFINED || case == Js::NULL {
                return false;
            }
            let light = required_field(required_field(case, "scenes"), "light");
            required_field(light, "measured").at(probe).yes()
        })
        .collect::<Vec<_>>();
    let when = match spec.field("when") {
        Js::UNDEFINED => Js::array(),
        value => value,
    };
    let parts = Js::array();
    for size in selected {
        let m = apple::probe(f, id(size), probe, Js::literal("light"))?;
        let width = |key| -> Reply {
            if !spec.field("atEnd").yes() {
                return Ok(Js::UNDEFINED);
            }
            let frame = required_field(case(f, key)?.field("geometry"), "frame");
            Ok(required_field(frame, "width"))
        };
        let part = Js::object();
        part.write("name", name);
        part.write("source", Js::literal("measured"));
        let flags = Js::array();
        let style = if draw {
            let glyph = Js::str(&format!(
                "{}-{}",
                name.text(),
                marks::size_name(&size.text())
            ));
            let drawn = invoke(spec.field("draw"), array_of([m, size]));
            let from = match spec.field("origin") {
                Js::UNDEFINED => origin(),
                callback => invoke(callback, array_of([size])),
            };
            let end = if spec.field("atEnd").yes() {
                width(id(size))?
            } else {
                Js::UNDEFINED
            };
            let style = placed(f, glyph, m, drawn, from, end)?;
            for flag in spec.field("conditions").items() {
                push(flags, flag);
            }
            push(flags, only(size, sizes));
            part.write("only", flags);
            part.write("glyph", glyph);
            style
        } else {
            let style = mark_box(m, width(id(size))?);
            push(flags, only(size, sizes));
            part.write("only", flags);
            style
        };
        merge(style, spec.field("style"));
        part.write("style", style);
        part.write("when", when);
        push(parts, part);
    }
    Ok(parts)
}
operation!(apple_boxes, |f, spec| measured(
    f,
    spec,
    apple_sizes_list(),
    false
));
operation!(apple_marks, |f, spec| measured(
    f,
    spec,
    apple_sizes_list(),
    true
));

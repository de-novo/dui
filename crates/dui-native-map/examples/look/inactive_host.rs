use super::*;

fn push(array: Js, v: Js) {
    array.set(array.field("length"), v)
}
fn appended(source: Js, flag: &'static str) -> Js {
    let out = Js::array();
    for item in source.items() {
        push(out, item)
    }
    push(out, Js::literal(flag));
    out
}

fn twin(value: Js, twins: Js) -> Reply {
    let json = unsafe { stringify(value) };
    if json == Js::UNDEFINED {
        return Err("Cannot read properties of undefined (reading 'replace')".into());
    }
    let source = json.text();
    let swapped = crate::inactive::substitute(&source, |key| {
        let name = twins.at(Js::str(key));
        name.yes().then(|| name.text())
    });
    Ok(if swapped == source {
        value
    } else {
        unsafe { parse(Js::str(&swapped)) }
    })
}

// A style override contains only the fields whose serialized values change.
fn changed(style: Js, twins: Js) -> ReadStyle {
    if !style.yes() {
        return Ok(None);
    }
    let mut changed = None;
    for key in style.keys() {
        let original = style.at(key);
        let next = if key.text() == "surfaceLighting" {
            let reflection = style.field("surfaceReflection");
            if reflection.0 <= 1 || twin(reflection, twins)? == reflection {
                if unsafe { equal(original, Js::literal("none")) } {
                    continue;
                }
                Js::literal("none")
            } else {
                twin(original, twins)?
            }
        } else {
            twin(original, twins)?
        };
        if original != next {
            changed.get_or_insert_with(Js::object).set(key, next)
        }
    }
    Ok(changed)
}
type ReadStyle = Result<Option<Js>, String>;

fn rule(conditions: Js, style: Js) -> Js {
    let entry = Js::object();
    entry.write("if", appended(conditions, "inactive"));
    entry.write("style", style);
    entry
}

fn motion(moves: Js, one: Js, twins: Js) -> Result<(), String> {
    if twin(one, twins)? == one {
        push(moves, one);
        return Ok(());
    }
    let body = Js::object();
    for key in one.keys() {
        if key.text() != "only" {
            body.set(key, one.at(key))
        }
    }
    for (flag, fields) in [("!inactive", body), ("inactive", twin(body, twins)?)] {
        let result = Js::object();
        result.write("only", appended(one.field("only"), flag));
        for key in fields.keys() {
            result.set(key, fields.at(key))
        }
        push(moves, result);
    }
    Ok(())
}

pub(super) fn expand(part: Js, twins: Js) -> Reply {
    let when = Js::array();
    if let Some(style) = changed(part.field("style"), twins)? {
        push(when, rule(Js::UNDEFINED, style));
    }
    for entry in part.field("when").items() {
        push(when, entry);
        let conditions = entry.field("if");
        if let Some(style) = changed(entry.field("style"), twins)? {
            if conditions == Js::UNDEFINED {
                return Err("Cannot read properties of undefined (reading 'includes')".into());
            }
            if !conditions
                .items()
                .any(|item| unsafe { equal(item, Js::literal("inactive")) })
            {
                push(when, rule(conditions, style));
            }
        }
    }
    let out = part.copy();
    if when.field("length").yes() {
        out.write("when", when)
    }
    if part.field("moves").yes() {
        let moves = Js::array();
        for one in part.field("moves").items() {
            motion(moves, one, twins)?
        }
        out.write("moves", moves);
    }
    if part.field("parts").yes() {
        let parts = Js::array();
        for child in part.field("parts").items() {
            push(parts, expand(child, twins)?)
        }
        out.write("parts", parts);
    }
    Ok(out)
}

pub(super) fn rounded(kind: Js, look: Js) -> Reply {
    let Some((width, center)) = crate::inactive::width_rule(&kind.text()) else {
        return Ok(look);
    };
    let out = look.copy();
    let root = look.field("root").copy();
    let original = root.field("style");
    let style = if original.yes() {
        original.copy()
    } else {
        Js::object()
    };
    style.write("textWidthRounding", Js::literal(width));
    if center {
        style.write("textAlign", Js::literal("center"))
    }
    root.write("style", style);
    out.write("root", root);
    Ok(out)
}

pub(super) fn plain(entries: Js, sizes: Js) -> Reply {
    let out = Js::array();
    for size in sizes.items() {
        let name = crate::marks::size_name(&size.text());
        let test = Js::str(&format!("size:{name}"));
        let mut found = false;
        for entry in entries.items() {
            let conditions = entry.field("if");
            if conditions == Js::UNDEFINED {
                return Err("Cannot read properties of undefined (reading 'includes')".into());
            }
            if conditions.items().any(|item| unsafe { equal(item, test) }) {
                found = true;
                break;
            }
        }
        if !found {
            push(out, Js::str(&name))
        }
    }
    Ok(out)
}

pub(super) fn without(style: Js, excluded: Js) -> Reply {
    let out = Js::object();
    for key in style.keys() {
        if !excluded.items().any(|item| unsafe { equal(item, key) }) {
            out.set(key, style.at(key))
        }
    }
    Ok(out)
}

pub(super) fn text(name: Js, slot: Js) -> Reply {
    let out = Js::object();
    out.write("name", name);
    let style = Js::object();
    style.write("whiteSpace", Js::literal("nowrap"));
    out.write("style", style);
    out.write("slot", slot);
    Ok(out)
}

pub(super) fn selectable(part: Js) -> Reply {
    let out = part.copy();
    let selection = |key, value| {
        let obj = Js::object();
        obj.write(key, Js::literal(value));
        obj
    };
    out.write("selection", selection("background", "$selectedText"));
    let when = Js::array();
    for entry in part.field("when").items() {
        push(when, entry)
    }
    for (test, key, color) in [
        ("inactive", "background", "$unemphasizedSelectedText"),
        ("scheme:dark", "color", "#ffffff"),
    ] {
        let entry = Js::object();
        entry.write("if", appended(Js::UNDEFINED, test));
        entry.write("selection", selection(key, color));
        push(when, entry);
    }
    out.write("when", when);
    Ok(out)
}

//! Relocate an observed constraint to the child it moves. All leaf handles
//! survive the JSON planning pass, including explicit undefined and symbols.
use super::*;
mod ownership;
mod settings;
fn record(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
fn dimension(path: &str) -> bool {
    let Some((_, name)) = path.rsplit_once(".NSLayoutDimension.constraint(") else {
        return false;
    };
    name.strip_suffix("ToConstant:)")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}
fn part(fact: Js) -> Outcome {
    let parts = builtins::lasting("constraint parts", || {
        let parts = fresh();
        for entry in entries(styles::registry()?) {
            if entry.is("kind", "viewConstraints") {
                define(parts, entry.field("input"), entry.field("part"))
            }
        }
        Ok(parts)
    })?;
    let key =
        readers::names::defining(field_name(fact.field("platform"), "/", fact.field("path")))?;
    Ok(if own(parts, key) {
        get(parts, key)
    } else {
        NONE
    })
}
fn makes(fact: Js) -> Outcome {
    let name = part(fact)?;
    Ok(
        if name == NONE && dimension(&string_value(fact.field("path"))) {
            text("single")
        } else {
            name
        },
    )
}
pub(super) fn dimensions(facts: Js, conflicts: Js) -> Outcome {
    if !entries(facts).any(|fact| dimension(&string_value(fact.field("path")))) {
        return Ok(facts);
    }
    let input = mapped(facts, |i, fact| {
        let path = string_value(fact.field("path"));
        let length = dimension(&path);
        let inset = path.strip_suffix("(_:)").unwrap_or(&path);
        let index = numeric(f64::from(i));
        let conflict = if is_array(conflicts) {
            includes(conflicts, index)
        } else {
            !equal(conflicts, NONE) && truth(builtins::method(conflicts, "has", &[index])?)
        };
        Ok(object([
            ("platform", fact.field("platform")),
            ("path", fact.field("path")),
            ("on", fact.field("on")),
            ("state", fact.field("state")),
            ("length", boolean(!conflict && length)),
            (
                "insets",
                boolean(
                    inset.ends_with(".alignmentRectInsets")
                        || inset.ends_with(".withAlignmentRectInsets"),
                ),
            ),
            ("value", if length { fact.field("value") } else { NONE }),
        ]))
    })?;
    let edits = plan("dimensions", input)?;
    mapped(facts, |i, fact| {
        let edit = at(edits, i);
        if !truth(edit) {
            return Ok(fact);
        }
        let value = fact.field("value");
        if equal(edit, boolean(true)) {
            let side = value.field("self");
            let inner = fallback(side.field("value"), || side);
            return Ok(write(
                fact,
                "value",
                write(value, "self", wrap(inner.field("attribute"))),
            ));
        }
        let args = object([("api", fact.field("path")), ("args", value)]);
        Ok(spread(
            fact,
            object([("path", edit), ("value", list(&[args]))]),
        ))
    })
}
pub(super) fn names(elements: Js, ids: Js) -> Outcome {
    let mut bindings = Vec::new();
    let rules = array();
    for element in entries(elements) {
        for one in entries(fallback(element.field("style"), array)) {
            if one.is("property", "edgeConstraint") && one.field("value").is("kind", "keyword") {
                bindings.push((element, one));
                append(rules, one.field("value").field("value"))
            }
        }
    }
    if bindings.is_empty() {
        return Ok(NONE);
    }
    let edits = plan(
        "constraintNames",
        object([
            (
                "ids",
                builtins::method(builtins::global("Array"), "from", &[ids])?,
            ),
            ("rules", rules),
        ]),
    )?;
    for (i, (element, one)) in bindings.into_iter().enumerate() {
        let edit = at(edits, i as u32);
        if is_string(edit) {
            set(one, text("value"), write(one.field("value"), "value", edit))
        } else {
            let from = one.field("from");
            let reason = edit.field("reason");
            set(
                one,
                text("value"),
                object([
                    ("kind", text("unresolved")),
                    ("text", from.field("text")),
                    ("reason", reason),
                ]),
            );
            let mut list = element.field("unresolvedStyle");
            if absent(list) {
                list = array();
                set(element, text("unresolvedStyle"), list)
            }
            append(list, write(from, "reason", reason))
        }
    }
    Ok(NONE)
}
fn lists(view: Js) -> Vec<Js> {
    let mut out = vec![view.field("children"), view.field("content")];
    let slots = view.field("slots");
    if record(slots) {
        out.extend(slots.fields().map(|k| get(slots, k)))
    }
    out.retain(|&v| is_array(v));
    out
}
fn patch(node: Js, mut change: impl FnMut(Js) -> Outcome) -> Outcome {
    let view = copy(node);
    for name in ["children", "content"] {
        let list = node.field(name);
        if is_array(list) {
            set(view, text(name), change(list)?)
        }
    }
    let slots = node.field("slots");
    if record(slots) {
        let out = fresh();
        for key in slots.fields() {
            let list = get(slots, key);
            define(out, key, if is_array(list) { change(list)? } else { list })
        }
        set(view, text("slots"), out)
    }
    Ok(view)
}
// Explicit stack keeps cyclic input from exhausting the Wasm stack, without
// conflating aliases in sibling branches.
fn each(root: Js, mut change: impl FnMut(Js) -> Outcome) -> Outcome {
    let out = fresh();
    let key = text("root");
    let mut todo = vec![(out, key, root, false)];
    let mut active = Vec::new();
    while let Some((parent, k, node, close)) = todo.pop() {
        if close {
            active.pop();
            continue;
        }
        if active.iter().any(|&v| equal(v, node)) {
            return Err(builtins::cycle());
        }
        active.push(node);
        todo.push((parent, k, node, true));
        let next = change(node)?;
        let mut children = Vec::new();
        let view = patch(next, |list| {
            let values = array();
            resize(values, length(list));
            for (i, item) in populated(list) {
                let index = numeric(f64::from(i));
                if record(item) {
                    children.push((values, index, item, false))
                } else {
                    set(values, index, item)
                }
            }
            Ok(values)
        })?;
        define(parent, k, view);
        todo.extend(children.into_iter().rev())
    }
    Ok(get(out, key))
}
pub(super) fn apply(root: Js) -> Outcome {
    let settled = settings::apply(root)?;
    each(settled, ownership::hand)
}

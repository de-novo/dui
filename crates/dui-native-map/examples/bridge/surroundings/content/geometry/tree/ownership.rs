//! Project only names and object structure through the existing planner.
use super::*;
fn transform(value: Js, leaves: Js, restore: bool) -> Outcome {
    let out = fresh();
    let key = text("root");
    let mut todo = vec![(out, key, value, false)];
    let mut active = Vec::new();
    while let Some((parent, key, item, close)) = todo.pop() {
        if close {
            active.pop();
            continue;
        }
        if is_object(item) {
            if active.iter().any(|&v| equal(v, item)) {
                return callback(port("cycle"), &[]);
            }
            active.push(item);
            todo.push((parent, key, item, true));
            let target = if is_array(item) {
                let t = array();
                resize(t, length(item));
                t
            } else {
                fresh()
            };
            define(parent, key, target);
            for k in entries(keys(item)).rev() {
                todo.push((target, k, get(item, k), false))
            }
        } else {
            let value = if restore {
                if is_number(item) {
                    get(leaves, item)
                } else {
                    item
                }
            } else if is_string(item)
                && (equal(item, text("self")) || string_value(item).starts_with('#'))
            {
                item
            } else {
                let index = numeric(f64::from(length(leaves)));
                append(leaves, item);
                index
            };
            define(parent, key, value)
        }
    }
    Ok(get(out, key))
}
fn restore(edit: Js, leaves: Js) -> Outcome {
    set(
        edit,
        text("value"),
        transform(edit.field("value"), leaves, true)?,
    );
    Ok(edit)
}
pub(super) fn hand(node: Js) -> Outcome {
    let facts = node.field("facts");
    if absent(facts) {
        return Ok(node);
    }
    let ids = array();
    for list in lists(node) {
        for (_, v) in populated(list) {
            if record(v) && v.field("id") != NONE {
                append(ids, v.field("id"))
            }
        }
    }
    if length(ids) == 0 {
        return Ok(node);
    }
    let mut any = false;
    let leaves = array();
    let input = mapped(facts, |_, fact| {
        let part = makes(fact)?;
        if part == NONE {
            return Ok(port("none"));
        }
        any = true;
        Ok(object([
            ("part", part),
            ("path", fact.field("path")),
            ("platform", fact.field("platform")),
            ("value", transform(fact.field("value"), leaves, false)?),
        ]))
    })?;
    if !any {
        return Ok(node);
    }
    let names = mapped(ids, |_, id| Ok(js_string(id)))?;
    let plans = plan("constraints", object([("ids", names), ("facts", input)]))?;
    let mut handed = Vec::new();
    let keep = array();
    for (i, fact) in populated(facts) {
        let change = at(plans, i);
        if !truth(change) {
            append(keep, fact);
            continue;
        }
        if change.yes("kept") {
            append(keep, spread(fact, restore(change.field("kept"), leaves)?))
        }
        for item in entries(change.field("handed")) {
            let edit = restore(item.field("edit"), leaves)?;
            handed.push((get(ids, item.field("index")), spread(fact, edit)))
        }
    }
    if handed.is_empty() {
        return Ok(node);
    }
    patch(write(node, "facts", keep), |list| {
        mapped(list, |_, child| {
            if !record(child) {
                return Ok(child);
            }
            let facts = array();
            extend_array(facts, child.field("facts"));
            for &(id, fact) in &handed {
                if equal(id, child.field("id")) {
                    append(facts, fact)
                }
            }
            Ok(write(child, "facts", facts))
        })
    })
}

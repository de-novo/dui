//! The SDK returns indices, never recreated source facts. Reattach selected
//! objects and prepend inherited control edits before the child's own parts.
use super::*;
fn parts(action: &str, body: Js) -> Outcome {
    transfer(
        object([("op", text("parts")), ("action", text(action))]),
        body,
    )
}
pub(super) fn composed(op: &str, platform: Js, kind: Js, facts: Js) -> Outcome {
    let facts = if op == "inner" && facts == NONE {
        array()
    } else {
        facts
    };
    let paths = if length(facts) == 0 {
        fresh()
    } else {
        let inputs = mapped(facts, |_, fact| builtins::required(fact, "path"))?;
        parts(
            "composed",
            object([("platform", platform), ("type", kind), ("paths", inputs)]),
        )?
    };
    let out = array();
    if op == "inner" {
        for key in entries(keys(paths)) {
            append(out, write(get(facts, key), "path", get(paths, key)));
        }
    } else {
        for (index, fact) in populated(facts) {
            if !own(paths, numeric(f64::from(index))) {
                append(out, fact)
            }
        }
    }
    Ok(out)
}
pub(super) fn split(owner: Js, facts: Js) -> Outcome {
    let body = pick(owner, ["platform", "kind", "state"]);
    let inputs = mapped(facts, |_, fact| Ok(pick(fact, ["path", "value"])))?;
    let result = parts("split", write(body, "facts", inputs))?;
    Ok(object([
        ("facts", by_index(facts, result.field("facts"))?),
        ("rest", by_index(facts, result.field("rest"))?),
        ("told", by_index(facts, result.field("told"))?),
        ("numbers", result.field("numbers")),
    ]))
}
pub(super) fn control(owner: Js, convert: Js, children: Js) -> Outcome {
    let children = if children == NONE { array() } else { children };
    // Destructuring reads each getter once, before collecting the remaining fields.
    let selection = pick(owner, ["platform", "kind", "facts"]);
    let facts = selection.field("facts");
    let mut body = pick(selection, ["platform", "kind"]);
    for name in entries(keys(owner)) {
        if !matches!(string_value(name).as_str(), "platform" | "kind" | "facts") {
            define(body, name, get(owner, name))
        }
    }
    let selected = parts("select", selection)?;
    if !truth(selected) {
        return Ok(NONE);
    }
    if length(selected) == 0 {
        return Ok(object([("parts", array()), ("open", array())]));
    }
    let inputs = mapped(selected, |_, index| {
        let fact = get(facts, index);
        let data = pick(fact, ["path", "state"]);
        let converted = single(convert, list(&[fact]))?;
        Ok(write(data, "converted", converted))
    })?;
    body = write(body, "facts", inputs);
    let targets = mapped(children, |_, child| {
        let control = child.field("control");
        Ok(if truth(control) {
            pick(control, ["kind", "state", "variant", "numbers"])
        } else {
            control
        })
    })?;
    let result = parts("apply", write(body, "children", targets))?;
    let edits = result.field("items");
    for index in entries(keys(edits)) {
        let item = builtins::required(get(children, index), "control")?;
        if truth(item) {
            let combined = array();
            extend(combined, get(edits, index));
            extend(combined, item.field("parts"));
            set(item, text("parts"), combined)
        }
    }
    Ok(pick(result, ["parts", "open"]))
}
pub(super) fn shown(items: Js, kind: Js, control: Js) -> Outcome {
    if length(items) == 0 {
        return Ok(object([("style", array()), ("unresolvedStyle", array())]));
    }
    parts(
        "shown",
        object([
            ("parts", items),
            ("type", kind),
            ("kind", control.field("kind")),
            ("state", control.field("state")),
        ]),
    )
}
pub(super) fn children(items: Js, children: Js) -> Outcome {
    if length(items) == 0 {
        return Ok(items);
    }
    let kinds = mapped(children, |_, child| builtins::required(child, "kind"))?;
    let result = parts("children", object([("parts", items), ("children", kinds)]))?;
    let edits = at(result, 1);
    for key in entries(keys(edits)) {
        let child = get(children, key);
        let style = array();
        extend(style, child.field("style"));
        for index in entries(get(edits, key)) {
            let added = builtins::required(get(items, index), "style")?;
            if is_array(added) {
                extend(style, added)
            } else if !absent(added) {
                append(style, added)
            }
        }
        set(child, text("style"), style);
    }
    by_index(items, at(result, 0))
}

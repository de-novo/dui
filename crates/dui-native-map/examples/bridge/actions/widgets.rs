//! Controls, dialogs, sheets and password fields. An unchanged widget or slot
//! record is returned by reference. Patches go to the caller's own objects.
use super::*;

fn widget(action: &str, value: Js) -> Outcome {
    transfer(text(action), value)
}
fn optional(v: Js) -> Js {
    fallback(v, || NONE)
}
fn input(node: Js) -> Js {
    pick(node, ["platform", "type", "kind", "style", "arguments"])
}
fn prepare(node: Js) -> Outcome {
    let request = input(node);
    for name in ["children", "facts", "declares", "control"] {
        if node.field(name) != NONE {
            set(request, text(name), boolean(true))
        }
    }
    let result = widget("prepare", request)?;
    let args = node.field("arguments");
    let inside = mapped(result.field("inside"), |_, name| {
        Ok(fallback(get(args, name).field("facts"), array))
    })?;
    set(result, text("inside"), flat_one(inside));
    Ok(result)
}
fn between(control: Js, children: Js) -> Outcome {
    required(children, text("length"))?;
    if length(children) < 2 || !truth(control) {
        return Ok(children);
    }
    let out = array();
    for (index, child) in populated(children) {
        if index > 0 {
            append(out, object([("control", control)]))
        }
        append(out, child)
    }
    Ok(out)
}
fn declarations(pairs: Js, from: Js) -> Outcome {
    if length(pairs) == 0 {
        return Ok(array());
    }
    mapped(widget("declarations", pairs)?, |_, item| {
        Ok(write(item, "from", from))
    })
}
fn dialog(slots: Js, rule: Js, platform: Js) -> Outcome {
    let actions = slots.field("actions");
    let buttons = if absent(actions) {
        NONE
    } else {
        mapped(actions, |_, item| {
            let button = is_string(item)
                || catalog::binding(platform, required(item, text("type"))?).is("kind", "button");
            Ok(boolean(button))
        })?
    };
    widget(
        "dialog",
        object([("slots", slots), ("rule", rule), ("buttons", buttons)]),
    )
}
fn starts(found: Js, value: Js, rule: Js) -> Outcome {
    let names = widget("starts", object([("value", value), ("rule", rule)]))?;
    if length(names) == 0 {
        return Ok(no());
    }
    let name = at(names, 0);
    if truth(name) {
        set(found.field("numbers"), name, numeric(1.))
    }
    Ok(NONE)
}
fn password(action: Js, found: Js, value: Js, context: Js) -> Outcome {
    let result = transfer(
        object([("password", action)]),
        object([
            ("value", value),
            ("rule", context.field("rule")),
            ("given", context.field("given")),
            ("lastShows", found.field("lastShows")),
        ]),
    )?;
    if !truth(result) {
        return Ok(no());
    }
    let last = result.field("lastShows");
    if last != NONE {
        set(found, text("lastShows"), last)
    }
    if result.yes("style") {
        append(found.field("style"), result.field("style"))
    }
    let child = result.field("child");
    if child != NONE {
        append(found.field("children"), child)
    }
    Ok(NONE)
}
fn last_letter(slots: Js, mask: Js) -> Outcome {
    if !truth(mask) || !truth(required(slots, text("text"))?) {
        return Ok(slots);
    }
    let request = object([("text", slots.field("text")), ("mask", mask)]);
    let answer = widget("lastLetter", request)?;
    Ok(if null(answer) {
        slots
    } else {
        write(slots, "text", list(&[answer]))
    })
}
fn at_place(node: Js, outer: Js, platform: Js) -> Outcome {
    let given = node.field("arguments");
    let around = !absent(outer) && length(keys(outer)) > 0;
    if !node.yes("environment")
        && !around
        && !entries(catalog::environment(platform)).any(|key| truth(given) && own(given, key))
    {
        return Ok(node);
    }
    let inner = pick(node, ["type", "arguments", "environment", "unread"]);
    let request = object([("node", inner), ("outer", outer), ("platform", platform)]);
    Ok(spread(node, widget("place", request)?))
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    match op {
        "prepare" => prepare(a),
        "plan" => {
            let pass = if b == NONE { text("all") } else { b };
            transfer(object([("plan", pass)]), input(a))
        }
        "control" => Ok(optional(widget("control", input(a))?)),
        "styled" => {
            let request = object([
                ("platform", a),
                ("type", b.field("type")),
                ("arguments", b.field("arguments")),
            ]);
            Ok(optional(widget("styled", request)?))
        }
        "entry" => widget("entry", object([("rule", a), ("parent", b.field("shown"))])),
        "facts" => {
            let facts = mapped(b, |_, source| {
                Ok(pick(source, ["states", "numbers", "variant"]))
            })?;
            widget("facts", object([("control", a), ("facts", facts)]))
        }
        "naming" => widget("naming", a),
        "holds" => {
            let rule = pick(a, ["when", "hidden", "unless", "default"]);
            widget("holds", object([("rule", rule), ("given", b)]))
        }
        "mask" => Ok(if null(widget("mask", b)?) { no() } else { NONE }),
        "between" => between(a, b),
        "declarations" => declarations(a, b),
        "dialog" => dialog(a, b, c),
        "offered" => widget(
            "offered",
            object([("content", a), ("rule", b), ("size", c.field("sizing"))]),
        ),
        "starts" => starts(a, b, c.field("rule")),
        "password" => password(a, b, c, d),
        "lastLetter" => last_letter(a, b),
        "place" => at_place(a, b, c),
        "states" if truth(a) => widget(
            "states",
            object([("env", a), ("platform", b), ("control", c)]),
        ),
        "states" => Ok(array()),
        _ => Err(unknown(op)),
    }
}

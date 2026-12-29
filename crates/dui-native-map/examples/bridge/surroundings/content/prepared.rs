//! Apply existing preparation plans to original control and callback handles.
use super::*;
pub(super) fn many(v: Js) -> Js {
    flat_one(list(&[fallback(v, array)]))
}
/// A list with the items of both.
pub(super) fn joined(before: Js, after: Js) -> Outcome {
    let out = array();
    for items in [before, after] {
        let refusal = "after is not iterable";
        extend_array(out, builtins::items(items, refusal, None)?)
    }
    Ok(out)
}
fn prepare(action: Js, input: Js) -> Outcome {
    actions::prepared_value(action, input)
}
pub(super) fn push(found: Js, key: Js, items: Js) -> Outcome {
    let slots = found.field("slots");
    let mut target = get(slots, key);
    if absent(target) {
        target = array();
        set(slots, key, target)
    }
    builtins::push(target, items)
}
fn observed(v: Js) -> Js {
    if !is_object(v) {
        return v;
    }
    let args = fallback(v.field("arguments"), fresh);
    object([
        ("type", v.field("type")),
        ("written", boolean(own(args, text("output")))),
        ("output", args.field("output")),
    ])
}
fn output(found: Js, value: Js, rule: Js) -> Outcome {
    let shown = prepare(text("output"), observed(value))?;
    if shown == NONE {
        return Ok(boolean(false));
    }
    if rule.is("output", "children") {
        append(found.field("children"), shown);
        Ok(NONE)
    } else {
        push(found, rule.field("output"), list(&[shown]))
    }
}
fn inline(action: Js, found: Js, value: Js) -> Outcome {
    let pieces = equal(action, text("pieces"));
    let values = if pieces {
        flat_one(list(&[value]))
    } else {
        value
    };
    let children = found.field("children");
    let tail = if pieces && length(children) > 0 {
        at(children, length(children) - 1)
    } else {
        NONE
    };
    let prior = if is_string(tail) { tail } else { NONE };
    let items = if is_array(values) {
        mapped(values, |_, v| Ok(observed(v)))?
    } else {
        boolean(false)
    };
    let plan = prepare(action, object([("items", items), ("prior", prior)]))?;
    if !truth(plan) {
        return Ok(boolean(false));
    }
    if prior != NONE {
        resize(children, length(children) - 1);
    }
    for item in entries(plan) {
        let next = if is_string(item) {
            item
        } else {
            let run = get(values, item);
            if pieces {
                run
            } else {
                let first = list(&[list(&[text("display"), text("inline")])]);
                let declares = joined(first, fallback(run.field("declares"), array))?;
                write(run, "declares", declares)
            }
        };
        append(children, next)
    }
    Ok(NONE)
}
fn marks(action: Js, found: Js, value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let given = context.field("given");
    let range = fallback(get(given, rule.field("within")), || {
        list(&[numeric(0.), numeric(1.)])
    });
    let (values, step) = if equal(action, text("evenTicks")) {
        let items = groups::expand(value, rule.field("groups"))?;
        (
            mapped(items, |_, v| {
                Ok(get(v.field("arguments"), rule.field("at")))
            })?,
            NONE,
        )
    } else {
        let number = if rule.yes("by") {
            get(given, rule.field("by"))
        } else {
            value
        };
        (NONE, single(builtins::global("Number"), number)?)
    };
    let count = prepare(
        action,
        object([("range", range), ("values", values), ("step", step)]),
    )?;
    if count == NONE {
        return Ok(boolean(false));
    }
    set(found.field("numbers"), get(rule, action), count);
    if rule.yes("shownAs") {
        set(found, text("variant"), rule.field("shownAs"))
    }
    Ok(NONE)
}
fn format(action: Js, found: Js, value: Js) -> Outcome {
    if is_number(value) && !finite(value) {
        return Ok(boolean(false));
    }
    let result = prepare(action, wrap(value))?;
    if !truth(result) {
        return Ok(boolean(false));
    }
    if result.yes("numbers") {
        assign(found.field("numbers"), result.field("numbers"))
    }
    let color = result.field("color");
    if color != NONE {
        let style = object([("kind", text("color")), ("value", color)]);
        append(found.field("style"), list(&[text("accentColor"), style]))
    }
    Ok(NONE)
}
fn rows(found: Js, configuration: Js, context: Js) -> Outcome {
    let chosen = get(
        context.field("given"),
        context.field("rule").field("formatRows"),
    )
    .field("arguments")
    .field("formattingStyleKey");
    let plan = prepare(
        text("formatRows"),
        object([("configuration", configuration), ("chosen", chosen)]),
    )?;
    if !truth(plan) {
        return Ok(boolean(false));
    }
    if !plan.yes("rows") {
        return Ok(NONE);
    }
    let args = configuration.field("arguments");
    let styles = mapped(many(args.field("formattingStyles")), |i, style| {
        let own = write(
            style.field("arguments"),
            "isSelected",
            at(plan.field("selected"), i),
        );
        Ok(write(style, "arguments", own))
    })?;
    let rows = mapped(args.field("groups"), |i, group| {
        let slots = at(plan.field("rows"), i);
        if !entries(slots).any(truth) {
            return Ok(group);
        }
        let args = group.field("arguments");
        let out = array();
        for (k, item) in populated(many(args.field("components"))) {
            if truth(at(slots, k)) {
                extend_array(out, styles)
            } else {
                append(out, item)
            }
        }
        Ok(write(group, "arguments", write(args, "components", out)))
    })?;
    push(found, text("content"), rows)
}
pub(super) fn place(found: Js, value: Js) -> Outcome {
    if !truth(value)
        || length(keys(value)) != 2
        || !own(value, text("numbers"))
        || !own(value, text("slots"))
    {
        return Ok(boolean(false));
    }
    assign(found.field("numbers"), value.field("numbers"));
    let slots = value.field("slots");
    for key in slots.fields() {
        push(found, key, get(slots, key))?;
    }
    Ok(NONE)
}
pub(super) fn run(action: Js, found: Js, value: Js, context: Js) -> Outcome {
    match string_value(action).as_str() {
        "output" => output(found, value, context.field("rule")),
        "pieces" | "runs" => inline(action, found, value),
        "evenTicks" | "stepTicks" => marks(action, found, value, context),
        "formatFacts" | "formatWord" => format(action, found, value),
        "formatRows" => rows(found, value, context),
        "steps" => super::steps::apply(found, value, context),
        "place" => place(found, value),
        _ => Ok(NONE),
    }
}

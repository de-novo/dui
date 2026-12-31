//! The SDK source object survives every successful or unresolved edit.
//! Inner modifiers replace by object identity; outer edits use positions.
use super::*;
fn one(ports: Js, k: &str, x: Js) -> Outcome {
    single(ports.field(k), x)
}
fn two(ports: Js, k: &str, x: Js, y: Js) -> Outcome {
    pair(ports.field(k), x, y)
}
fn rule(ports: Js, row: Js) -> Outcome {
    one(ports, "ruleFor", or(row.field("input"), text("")))
}
fn effect(property: Js) -> bool {
    [
        "opacity",
        "filter",
        "transform",
        "clipShape",
        "maskLayers",
        "blendMode",
        "visibility",
    ]
    .iter()
    .any(|key| equal(property, text(key)))
}
fn unresolved(row: Js, reason: Js) -> Js {
    let style = row.field("style");
    object([
        (
            "unresolvedStyle",
            spread(style.field("from"), object([("reason", reason)])),
        ),
        ("index", row.field("index")),
        ("input", row.field("input")),
        ("properties", list(&[style.field("property")])),
    ])
}
fn changed(row: Js, change: Js) -> Js {
    spread(row, object([("style", spread(row.field("style"), change))]))
}
pub(super) fn inner(rows: Js, ports: Js) -> Outcome {
    let mut selected = Vec::new();
    for row in entries(rows) {
        if row.yes("style") && rule(ports, row)?.is("modifier", "inner-first") {
            selected.push(row)
        }
    }
    if selected.is_empty() {
        return Ok(rows);
    }
    let input = array();
    for &row in &selected {
        let name = row.field("input");
        let style = row.field("style");
        let property = style.field("property");
        append(
            input,
            object([
                ("input", name),
                ("index", row.field("index")),
                ("property", property),
                ("value", style.field("value")),
                ("defining", one(ports, "definingInput", name)?),
                ("effect", boolean(effect(property))),
            ]),
        )
    }
    let plan = two(ports, "resolve", text("modifiers"), input)?;
    let mut edits = Vec::new();
    for (row, change) in selected.into_iter().zip(entries(plan)) {
        if null(change) {
            continue;
        }
        let output = if is_string(change) {
            list(&[unresolved(row, change)])
        } else {
            mapped_rows(change, |v| changed(row, v))
        };
        edits.push((row, output))
    }
    let out = array();
    for row in entries(rows) {
        if let Some((_, changes)) = edits.iter().rev().find(|(key, _)| equal(*key, row)) {
            extend_list(out, *changes)
        } else {
            append(out, row)
        }
    }
    Ok(out)
}
fn mapped_rows(rows: Js, change: impl Fn(Js) -> Js) -> Js {
    list(&entries(rows).map(change).collect::<Vec<_>>())
}
fn observe(ports: Js, rows: Js, facts: Js) -> Outcome {
    let input = array();
    for row in entries(rows) {
        let key = row.field("index");
        let rule = rule(ports, row)?;
        let style = row.field("style");
        let value = style.field("value");
        let append_tracks =
            !absent(style) && equal(member(value, "kind")?, text("tracks")) && rule.yes("appends");
        append(
            input,
            object([
                ("index", key),
                ("input", row.field("input")),
                ("placeholder", row.field("placeholder")),
                ("path", get(facts, key).field("path")),
                ("outer", boolean(rule.is("modifier", "outer-first"))),
                ("append", boolean(append_tracks)),
                ("property", style.field("property")),
                ("value", value),
            ]),
        )
    }
    Ok(input)
}
fn select(ports: Js, key: &str, v: Js) -> Outcome {
    two(ports, "androidValue", object([("select", text(key))]), v)
}
fn edited(rows: Js, changes: Js) -> Js {
    let out = array();
    for (row, change) in entries(rows).zip(entries(changes)) {
        if null(change) {
            append(out, row)
        } else if change.yes("error") {
            append(out, unresolved(row, change.field("error")))
        } else if truth(change) {
            append(out, changed(row, change))
        }
    }
    out
}
pub(super) fn outer(mut rows: Js, ports: Js, mut facts: Js) -> Outcome {
    let initial = observe(ports, rows, facts)?;
    if entries(initial).any(|row| row.yes("append")) {
        rows = edited(rows, select(ports, "append", initial)?)
    }
    rows = one(ports, "withLayers", rows)?;
    let inputs = observe(ports, rows, facts)?;
    if entries(inputs).any(|row| row.yes("outer") && row.yes("property")) {
        let plan = select(ports, "compose", inputs)?;
        rows = edited(rows, plan.field("changes"));
        let outside = plan.field("outside");
        let output = array();
        for i in 0..length(facts) {
            let fact = at(facts, i);
            append(
                output,
                if includes(outside, numeric(f64::from(i))) {
                    spread(fact, object([("path", text("outer padding"))]))
                } else {
                    fact
                },
            )
        }
        facts = output
    }
    Ok(object([("results", rows), ("facts", facts)]))
}
fn error(s: &str) -> Js {
    object([("error", text(s))])
}
/// The facts of a background or an overlay, each with what stands for it.
pub(super) fn painted(context: Js, ports: Js, overlay: bool) -> Outcome {
    let read = context.field("read");
    let rule = context.field("rule");
    if overlay {
        let facts = context.field("facts");
        let last = if length(read) == 0 {
            NONE
        } else {
            at(read, length(read) - 1)
        };
        let end = (0..length(facts))
            .find(|&i| equal(at(facts, i), last))
            .unwrap_or_else(|| length(facts).saturating_sub(1));
        for fact in entries(facts).take(end as usize) {
            let key = format!(
                "{}/{}",
                string_value(fact.field("platform")),
                string_value(fact.field("path"))
            );
            if entries(one(ports, "inputWrites", text(&key))?)
                .any(|write| effect(write.field("property")))
            {
                return Ok(error(
                    "The effect inside the overlay does not reach it, which needs a wrapper node",
                ));
            }
        }
    }
    let result = array();
    let is_style = |fact: Js| equal(fact.field("path"), rule.field("style"));
    for i in 0..length(read) {
        let fact = at(read, i);
        let replacement = if !overlay && is_style(fact) {
            array()
        } else {
            let path = get(rule.field("gives"), fact.field("path"));
            let edits = if overlay {
                object([("path", path), ("on", text("overlay"))])
            } else {
                let next = entries(read).skip(i as usize + 1).find(|&v| is_style(v));
                let paint = if let Some(next) = next {
                    next.field("value")
                } else {
                    let found = pair(
                        context.field("around"),
                        rule.field("around"),
                        text("the background style of the environment"),
                    )?;
                    or(found, object([("api", rule.field("usual"))]))
                };
                let value = fact.field("value");
                let base = if is_object(value) && !is_array(value) {
                    value
                } else {
                    NONE
                };
                let value = spread(base, object([("style", wrap(paint))]));
                object([("unit", NONE), ("path", path), ("value", value)])
            };
            list(&[spread(fact, edits)])
        };
        append(result, list(&[fact, replacement]))
    }
    Ok(result)
}
/// The clip or the mask that a mask modifier writes.
pub(super) fn mask(context: Js, ports: Js) -> Outcome {
    let read = context.field("read");
    let fact = at(read, length(read).saturating_sub(1));
    let value = fact.field("value");
    let input = object([
        ("reset", boolean(null(value))),
        ("type", value.field("type")),
        ("platform", fact.field("platform")),
        ("yAxis", fact.field("yAxis")),
    ]);
    let plan = || triple(ports.field("plan"), text("mask"), input, context);
    if plan()?.yes("empty") {
        return Ok(object([("gives", array())]));
    }
    let args = or(member(value, "arguments")?, fresh());
    let members = fresh();
    let base = builtins::without(fact, list(&[text("value")]))?;
    for key in args.fields() {
        let entry = spread(base, object([("value", get(args, key))]));
        set(
            members,
            key,
            at(one(ports, "resolveValues", list(&[entry]))?, 0).field("value"),
        )
    }
    set(input, text("members"), members);
    let reply = plan()?;
    let model = if reply.yes("shape") {
        let shape = triple(
            ports.field("pathOutline"),
            members.field("path"),
            NONE,
            fresh(),
        )?;
        if !shape.is("kind", "clipShape") {
            return Ok(error("The path of the mask is not known"));
        }
        if reply.yes("evenOdd") {
            set(
                at(shape.field("clips"), 0).field("shape").field("path"),
                text("fillRule"),
                text("evenodd"),
            )
        }
        object([("property", text("clipShape")), ("value", shape)])
    } else {
        reply.field("model")
    };
    let write = triple(
        context.field("like"),
        text("model"),
        NONE,
        object([("model", model)]),
    )?;
    Ok(object([("gives", list(&[write]))]))
}

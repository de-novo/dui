//! The SDK source object survives every successful or unresolved edit.
//! Inner modifiers replace by object identity; outer edits use positions.
use super::device::{absent, items, omit, or, put};
use super::surroundings::includes;
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn apply_pair(callback: Js, a: Js, b: Js) -> Js;
    safe fn apply_three(callback: Js, a: Js, b: Js, c: Js) -> Js;
}
fn one(k: &str, x: Js) -> Js {
    apply_one(Js(2).field(k), x)
}
fn two(k: &str, x: Js, y: Js) -> Js {
    apply_pair(Js(2).field(k), x, y)
}
fn rule(row: Js) -> Js {
    one("ruleFor", or(row.field("input"), text("")))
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
#[unsafe(no_mangle)]
pub extern "C" fn inner_modifiers() -> u32 {
    let rows = Js(1);
    let selected = items(rows)
        .filter(|&row| row.yes("style") && rule(row).is("modifier", "inner-first"))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return rows.0;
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
                ("defining", one("definingInput", name)),
                ("effect", boolean(effect(property))),
            ]),
        )
    }
    let plan = two("resolve", text("modifiers"), input);
    let mut edits = Vec::new();
    for (row, change) in selected.into_iter().zip(items(plan)) {
        if null(change) {
            continue;
        }
        let output = if is_string(change) {
            list(&[unresolved(row, change)])
        } else {
            list(&items(change).map(|v| changed(row, v)).collect::<Vec<_>>())
        };
        edits.push((row, output))
    }
    let out = array();
    for row in items(rows) {
        if let Some((_, changes)) = edits.iter().rev().find(|(key, _)| equal(*key, row)) {
            extend(out, *changes)
        } else {
            append(out, row)
        }
    }
    out.0
}
fn observe(rows: Js, facts: Js) -> Js {
    let input = array();
    for row in items(rows) {
        let key = row.field("index");
        let rule = rule(row);
        let style = row.field("style");
        let value = style.field("value");
        let append_tracks = !absent(style)
            && equal(strict_get(value, text("kind")), text("tracks"))
            && rule.yes("appends");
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
    input
}
fn select(key: &str, v: Js) -> Js {
    two("androidValue", object([("select", text(key))]), v)
}
fn apply(rows: Js, changes: Js) -> Js {
    let out = array();
    for (row, change) in items(rows).zip(items(changes)) {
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
#[unsafe(no_mangle)]
pub extern "C" fn outer_modifiers() -> u32 {
    let (mut rows, mut facts) = (Js(1), Js(3));
    let initial = observe(rows, facts);
    if items(initial).any(|row| row.yes("append")) {
        rows = apply(rows, select("append", initial))
    }
    rows = one("withLayers", rows);
    let inputs = observe(rows, facts);
    if items(inputs).any(|row| row.yes("outer") && row.yes("property")) {
        let plan = select("compose", inputs);
        rows = apply(rows, plan.field("changes"));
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
    object([("results", rows), ("facts", facts)]).0
}
fn error(s: &str) -> Js {
    object([("error", text(s))])
}
#[unsafe(no_mangle)]
pub extern "C" fn painted_facts() -> u32 {
    let context = Js(1);
    let read = context.field("read");
    let rule = context.field("rule");
    let overlay = truth(Js(3));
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
        for fact in items(facts).take(end as usize) {
            let key = format!(
                "{}/{}",
                string_value(fact.field("platform")),
                string_value(fact.field("path"))
            );
            if items(one("inputWrites", text(&key))).any(|write| effect(write.field("property"))) {
                return error(
                    "The effect inside the overlay does not reach it, which needs a wrapper node",
                )
                .0;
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
                let next = items(read).skip(i as usize + 1).find(|&v| is_style(v));
                let paint = if let Some(next) = next {
                    next.field("value")
                } else {
                    let found = apply_pair(
                        context.field("around"),
                        rule.field("around"),
                        text("the background style of the environment"),
                    );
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
    result.0
}
#[unsafe(no_mangle)]
pub extern "C" fn mask_facts() -> u32 {
    let context = Js(1);
    let read = context.field("read");
    let fact = at(read, length(read).saturating_sub(1));
    let value = fact.field("value");
    let input = object([
        ("reset", boolean(null(value))),
        ("type", value.field("type")),
        ("platform", fact.field("platform")),
        ("yAxis", fact.field("yAxis")),
    ]);
    let plan = || apply_three(Js(2).field("plan"), text("mask"), input, context);
    if plan().yes("empty") {
        return object([("gives", array())]).0;
    }
    let args = or(strict_get(value, text("arguments")), fresh());
    let members = fresh();
    let base = omit(fact, &[text("value")]);
    for key in args.fields() {
        let entry = spread(base, object([("value", get(args, key))]));
        set(
            members,
            key,
            at(one("resolveValues", list(&[entry])), 0).field("value"),
        )
    }
    put(input, "members", members);
    let reply = plan();
    let model = if reply.yes("shape") {
        let shape = apply_three(
            Js(2).field("pathOutline"),
            members.field("path"),
            NONE,
            fresh(),
        );
        if !shape.is("kind", "clipShape") {
            return error("The path of the mask is not known").0;
        }
        if reply.yes("evenOdd") {
            put(
                at(shape.field("clips"), 0).field("shape").field("path"),
                "fillRule",
                text("evenodd"),
            )
        }
        object([("property", text("clipShape")), ("value", shape)])
    } else {
        reply.field("model")
    };
    let write = apply_three(
        context.field("like"),
        text("model"),
        NONE,
        object([("model", model)]),
    );
    object([("gives", list(&[write]))]).0
}

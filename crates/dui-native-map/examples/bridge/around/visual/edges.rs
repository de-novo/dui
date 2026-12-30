//! Preserve first-seen constraint target and guide identity, including objects
//! with equal serializations. Resolution uses the existing edge planner.
use super::*;
fn resolve(op: &str, input: Js) -> Outcome {
    operation(
        "readers.place",
        &[
            object([("gtk", text("edges"))]),
            spread(object([("op", text(op))]), input),
        ],
    )
}
fn group(groups: &mut Vec<(Js, Js)>, key: Js, make: fn() -> Js) -> Js {
    if let Some((_, v)) = groups.iter().find(|(k, _)| {
        equal(*k, key)
            || is_number(*k) && is_number(key) && as_number(*k).is_nan() && as_number(key).is_nan()
    }) {
        return *v;
    }
    let out = make();
    groups.push((key, out));
    out
}
fn anchors(c: Context) -> Outcome {
    let mut whole = NONE;
    let (fields, owners, neighbors) = (fresh(), array(), fresh());
    for fact in entries(c.field("read")) {
        let key = last_name(fact.field("path"));
        let value = fact.field("value");
        if equal(key, text("anchors")) {
            whole = value
        } else {
            define(fields, key, or(value.field("value"), value))
        }
        if fact.field("owner") != NONE {
            append(owners, fact.field("owner"))
        }
    }
    for k in [
        "leftMargin",
        "rightMargin",
        "topMargin",
        "bottomMargin",
        "margins",
    ] {
        set(
            neighbors,
            text(k),
            single(c.field("near"), text(&format!("anchors.{k}")))?,
        )
    }
    let result = resolve(
        "anchors",
        object([
            ("owners", owners),
            ("fields", spread(whole, fields)),
            ("near", neighbors),
        ]),
    )?;
    for name in entries(result.field("take")) {
        single(c.field("take"), name)?;
    }
    before(spread(
        c.first(),
        object([("model", result.field("model"))]),
    ))
}
pub(super) fn apply(k: &str, c: Context) -> Outcome {
    if k == "anchors" {
        return anchors(c);
    }
    let mut objects = Vec::new();
    for fact in entries(c.field("read")) {
        let value = fact.field("value");
        let out = group(&mut objects, fact.field("on"), fresh_object);
        define(
            out,
            last_name(fact.field("path")),
            or(value.field("value"), value),
        )
    }
    let rows = array();
    if k == "guides" {
        for (on, fields) in objects {
            let model = resolve(k, object([("fields", fields)]))?;
            append(
                rows,
                spread(c.first(), object([("on", on), ("model", model)])),
            )
        }
    } else {
        let mut targets = Vec::new();
        for (_, fields) in objects {
            append(
                group(&mut targets, fields.field("target"), fresh_array),
                fields,
            )
        }
        for (target, fields) in targets {
            let result = resolve(k, object([("target", target), ("fields", fields)]))?;
            let on = if result.yes("parent") { NONE } else { target };
            append(
                rows,
                spread(
                    c.first(),
                    object([("on", on), ("model", result.field("model"))]),
                ),
            )
        }
    }
    Ok(object([("gives", rows)]))
}
fn fresh_array() -> Js {
    array()
}
fn fresh_object() -> Js {
    fresh()
}

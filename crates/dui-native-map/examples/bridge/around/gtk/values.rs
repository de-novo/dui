//! GTK setter effects precede bundle expansion, then enum conversion. Keep
//! source references and avoid inspecting opaque values on unrelated facts.
use super::*;
fn method(v: Js) -> bool {
    v.is("platform", "GTK") && string_value(v.field("path")).contains(".set_") && !v.yes("dropped")
}
fn setters(facts: Js) -> Outcome {
    if !entries(facts).any(method) {
        return Ok(facts);
    }
    let input = array();
    for fact in entries(facts) {
        if !fact.is("platform", "GTK") || fact.yes("dropped") {
            append(input, builtins::nil());
            continue;
        }
        let row = fresh();
        for k in ["path", "owner", "on", "state", "styled"] {
            put(row, k, fact.field(k))
        }
        if method(fact) {
            for k in ["value", "unit", "problem"] {
                put(row, k, fact.field(k))
            }
        }
        append(input, row)
    }
    let changes = select("setters", input)?;
    let rows = array();
    for i in 0..length(facts) {
        let fact = at(facts, i);
        for change in entries(at(changes, i)) {
            if !truth(change) {
                append(rows, fact);
                continue;
            }
            let member = spread(fact, change);
            if member.yes("problem") {
                put(member, "value", NONE)
            }
            append(rows, member)
        }
    }
    Ok(rows)
}
fn bundle(fact: Js) -> bool {
    fact.is("platform", "GTK")
        && !fact.yes("problem")
        && fact.field("unit") == NONE
        && operation("plans.bundle", &[add(text("GTK/"), fact.field("path"))])
            .is_ok_and(|bundle| bundle.is("type", "GTK/TextTag"))
}
fn members(facts: Js) -> Outcome {
    if !entries(facts).any(bundle) {
        return Ok(facts);
    }
    let (defaults, explicit) = (array(), array());
    for fact in entries(facts) {
        if !bundle(fact) {
            append(explicit, fact);
            continue;
        }
        let expanded = operation("plans.expandBundles", &[list(&[fact])])?;
        if entries(expanded).any(|row| equal(row.field("path"), fact.field("path"))) {
            append(explicit, fact);
            continue;
        }
        let target = if fact.is("path", "Settings.gtk-font-name") {
            defaults
        } else {
            explicit
        };
        for member in entries(expanded) {
            append(
                target,
                spread(member, object([("from", fact.field("from"))])),
            )
        }
    }
    for item in entries(explicit) {
        append(defaults, item)
    }
    Ok(defaults)
}
pub(super) fn apply(input: Js) -> Outcome {
    let facts = members(setters(input)?)?;
    let paths = builtins::lasting("GTK enums", || {
        placement("gtk", text("enumPaths"), builtins::nil())
    })?;
    let selected = array();
    let indices = array();
    for i in 0..length(facts) {
        let fact = at(facts, i);
        if !fact.is("platform", "GTK") || fact.yes("problem") || fact.field("value") == NONE {
            continue;
        }
        if includes(paths, fact.field("path")) {
            append(indices, numeric(f64::from(i)));
            append(
                selected,
                object([("path", fact.field("path")), ("value", fact.field("value"))]),
            )
        }
    }
    if length(selected) == 0 {
        return Ok(facts);
    }
    let values = select("values", selected)?;
    let out = array();
    for fact in entries(facts) {
        append(out, fact)
    }
    for i in 0..length(indices) {
        let v = at(values, i);
        if !null(v) {
            let key = at(indices, i);
            define(out, key, spread(get(facts, key), wrap(v)))
        }
    }
    Ok(out)
}

//! The registry of the rules, what they read around an element, and how their answers take the
//! place of the facts.
use super::*;

/// The rule of each input, and the operations of all modules by their names.
pub(super) fn index(modules: Js, platforms: Js) -> Outcome {
    let operations = fresh();
    for module in entries(modules) {
        for name in module.fields() {
            if own(operations, name) && truth(name) {
                let message = field_name(text("Two rules are called "), "", name);
                return Err(builtins::failure("Error", &string_value(message)));
            }
            define(operations, name, get(module, name));
        }
    }
    let index = fresh();
    for platform in platforms.fields() {
        for rule in entries(get(platforms, platform).field("rules")) {
            for path in entries(rule.field("inputs")) {
                define(index, field_name(platform, "/", path), rule)
            }
        }
    }
    Ok(object([("index", index), ("operations", operations)]))
}
/// A number as the model writes it, or a dimension as the converter reads it.
fn number(v: Js, pixels: bool) -> Outcome {
    Ok(if pixels {
        operation("readers.measurement", &[v])?
    } else if finite(v) {
        let rounded = dui_native_map::foundation::number::six_decimals(as_number(v));
        numeric(rounded)
    } else {
        v
    })
}
fn measured(v: Js, pixels: bool) -> Outcome {
    if is_number(v) {
        return number(v, pixels);
    }
    if !is_object(v) {
        return Ok(if pixels { builtins::nil() } else { v });
    }
    if !pixels && is_array(v) {
        return mapped(v, "value", "map", |_, item| measured(item, false));
    }
    let out = fresh();
    for key in v.fields() {
        define(out, key, measured(get(v, key), pixels)?)
    }
    Ok(out)
}
/// A fact in the place of another one, with a value of its own.
pub(super) fn like(fact: Js, path: Js, value: Js, more: Js) -> Outcome {
    let out = spread(fact, object([("unit", NONE)]));
    let out = spread(out, more);
    set(out, text("path"), path);
    set(out, text("value"), measured(value, false)?);
    Ok(out)
}
/// The last fact whose path ends with a name.
pub(super) fn named(facts: Js, name: Js, whole: bool) -> Js {
    let suffix = format!(".{}", string_value(js_string(name)));
    let found = entries(facts)
        .rfind(|v| string_value(v.field("path")).ends_with(&suffix))
        .unwrap_or(NONE);
    if whole {
        found
    } else {
        bare(found.field("value"))
    }
}
/// Read a fact around the element by any of its names. A size of the screen in pixels becomes
/// one in points.
pub(super) fn read(platform: Js, around: Js, names: Js, screen: Js) -> Outcome {
    let wanted = flat_one(list(&[names]));
    let same = || entries(around).filter(|fact| equal(fact.field("platform"), platform));
    if let Some(found) = same().rfind(|fact| {
        let path = fact.field("path");
        let name = if fact.yes("on") {
            field_name(path, "@", fact.field("on"))
        } else {
            path
        };
        includes(wanted, name)
    }) {
        return Ok(wrap(bare(found.field("value"))));
    }
    let facts = screen.field("facts");
    let own =
        same().rfind(|fact| entries(wanted).any(|key| equal(get(facts, key), fact.field("path"))));
    let scale = same()
        .rfind(|fact| equal(fact.field("path"), screen.field("ratio")))
        .unwrap_or(NONE)
        .field("value");
    if let Some(fact) = own
        && truth(scale)
    {
        let input = object([
            ("pixels", measured(fact.field("value"), true)?),
            ("scale", operation("readers.measurement", &[scale])?),
        ]);
        let points = operation("readers.display", &[text("screenPoints"), input])?;
        return Ok(wrap(bare(points)));
    }
    Ok(object([("missing", at(wanted, 0))]))
}
fn rule_of(index: Js, fact: Js) -> Js {
    get(
        index,
        field_name(fact.field("platform"), "/", fact.field("path")),
    )
}
/// The rules that read some of the facts, each once.
pub(super) fn rules_of(facts: Js, index: Js) -> Js {
    let rules = array();
    for fact in entries(facts) {
        let rule = rule_of(index, fact);
        if truth(rule) && !includes(rules, rule) {
            append(rules, rule)
        }
    }
    rules
}
/// The facts that a rule reads, and the others.
pub(super) fn group(facts: Js, index: Js, rule: Js) -> (Js, Js) {
    let (read, others) = (array(), array());
    for fact in entries(facts) {
        if !fact.yes("dropped") && equal(rule_of(index, fact), rule) {
            append(read, fact)
        } else {
            append(others, fact)
        }
    }
    (read, others)
}
/// Every fact that a rule read keeps the reason why the rule has no answer.
pub(super) fn problem(facts: Js, read: Js, reason: Js) -> Js {
    let out = array();
    for fact in entries(facts) {
        append(
            out,
            if includes(read, fact) {
                spread(fact, object([("value", NONE), ("problem", reason)]))
            } else {
                fact
            },
        )
    }
    out
}
/// Put the answer of a rule in the place of the facts that it used.
pub(super) fn apply(facts: Js, read: Js, used: Js, change: Js) -> Outcome {
    let out = array();
    let take = change.field("take");
    if is_array(take) {
        for i in entries(take) {
            append(used, get(facts, i))
        }
    }
    let mut inserted = false;
    for (i, fact) in entries(facts).enumerate() {
        if !inserted && equal(fact, at(read, 0)) {
            extend_list(out, change.field("gives"));
            inserted = true
        }
        let replacement = if change.yes("instead") {
            builtins::found_in(change.field("instead"), fact)?
        } else {
            NONE
        };
        if !absent(replacement) {
            if is_array(replacement) {
                extend_list(out, replacement)
            } else {
                append(out, replacement)
            }
        } else if !includes(used, fact) {
            let mut next = get(change.field("changes"), numeric(i as f64));
            if absent(next) && change.yes("change") {
                next = single(change.field("change"), fact)?
            }
            append(out, or(next, fact));
        }
    }
    extend_list(out, change.field("last"));
    Ok(out)
}
pub(super) fn finish(facts: Js) -> Js {
    let out = array();
    for fact in entries(facts) {
        if !fact.yes("dropped") {
            append(out, fact)
        }
    }
    out
}

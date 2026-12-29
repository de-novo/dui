//! Common content values. The reader chooses what to write, including the
//! writes before a failure. Apply them to the caller's own collections.
use super::*;

fn prior(action: &str, found: Js, rule: Js) -> Outcome {
    Ok(match action {
        "behind" | "barAt" => found.field("children"),
        "length" | "standsIn" => required(found.field("slots"), js_string(rule.field(action)))?,
        _ => NONE,
    })
}
fn spoken(value: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let speaker = context.field("speaker");
    let most = rule.field("atMost");
    let mut value = value;
    if is_string(value) && is_number(most) && f64::from(length(value)) > as_number(most) {
        value = said(speaker, rule.field("longer"))?
    }
    let words = rule.field("words");
    if !rule.yes("groups") && !truth(words) {
        return Ok(value);
    }
    let items = groups::expand(value, rule.field("groups"))?;
    if !truth(words) || !rule.yes("entry") {
        return Ok(items);
    }
    mapped(items, |_, item| {
        if valid_node(item) {
            builtins::checked_method(speaker, "complete", &[item, words], "speaker")
        } else {
            Ok(item)
        }
    })
}
fn write_all(found: Js, writes: Js) -> Outcome {
    let children = writes.field("children");
    if writes.yes("resetChildren") {
        set(found, text("children"), children)
    } else if length(children) > 0 {
        extend(found.field("children"), children)
    }
    let reset = writes.field("resetSlot");
    if !null(reset) {
        set(found.field("slots"), reset, array())
    }
    let replaced = writes.field("replaced");
    if !null(replaced) {
        builtins::method(found.field("replaced"), "add", &[replaced])?;
    }
    for row in entries(writes.field("slots")) {
        extend(slot(found, at(row, 0)), at(row, 1))
    }
    for name in ["first", "style", "states"] {
        let items = writes.field(name);
        if length(items) > 0 {
            extend(found.field(name), items)
        }
    }
    let fields = writes.field("fields");
    let calendar = fields.field("calendar");
    if truth(calendar) {
        assign(found.field("calendar"), calendar)
    }
    let numbers = writes.field("numbers");
    if length(keys(numbers)) > 0 {
        assign(found.field("numbers"), numbers)
    }
    for key in fields.fields() {
        if !equal(key, text("calendar")) {
            set(found, key, get(fields, key))
        }
    }
    Ok(fallback(writes.field("answer"), || NONE))
}
pub(super) fn apply([action, found, input, context, _]: [Js; 5]) -> Outcome {
    let name = string_value(action);
    let rule = context.field("rule");
    let before = prior(&name, found, rule)?;
    let value = if name == "slot" {
        spoken(input, context)?
    } else {
        input
    };
    let stands = rule.field("stands");
    let rule = if name == "stands" && is_string(stands) {
        let entries = catalog::entries_named(context.field("platform"), stands);
        write(rule, "stands", entries)
    } else {
        rule
    };
    let writes = transfer(
        object([("values", action)]),
        object([
            ("rule", rule),
            ("value", value),
            ("arguments", context.field("given")),
            ("prior", before),
        ]),
    )?;
    write_all(found, writes)
}

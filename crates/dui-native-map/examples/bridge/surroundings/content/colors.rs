//! Compose text and icon inheritance preserves the provider's original facts.
use super::*;
pub(super) fn as_call(rules: Js, item: Js, texts: Js) -> Js {
    if !truth(rules) || !texts.yes("length") {
        return item;
    }
    let rule = rules.field("text");
    object([
        ("type", rule.field("type")),
        ("arguments", keyed(rule.field("argument"), item)),
    ])
}
fn has_color(node: Js, facts: Js) -> bool {
    if !absent(node.field("arguments").field("color")) {
        return true;
    }
    facts != NONE
        && populated(facts).any(|(_, fact)| {
            let path = fact.field("path");
            is_string(path)
                && string_value(path).rsplit('.').next() == Some("color")
                && !absent(fact.field("value"))
        })
}
pub(super) fn project(rules: Js, node: Js, context: Js) -> Outcome {
    if !truth(rules) {
        return Ok(object([("node", node)]));
    }
    let around = fallback(context.field("around"), array);
    let is_a = |kind: &str| -> Result<bool, Js> {
        let names = rules.field(kind);
        let key = pair(context.field("nameOf"), node.field("type"), names)?;
        Ok(truth(names) && own(names, key) && equal(get(names, key), boolean(true)))
    };
    let result = |node, texts| Ok(object([("node", node), ("texts", texts)]));
    if is_a("resets")? {
        return result(node, array());
    }
    let facts = node.field("facts");
    if is_a("texts")? {
        if length(around) > 0 && !has_color(node, facts) {
            let combined = pair(port("concat"), around, fallback(facts, array))?;
            return result(write(node, "facts", combined), array());
        }
        return result(node, array());
    }
    if !is_a("providers")? || !truth(facts) {
        return result(node, around);
    }
    let texts = array();
    let other = array();
    let mapping = rules.field("content");
    for (_, fact) in populated(facts) {
        let path = fact.field("path");
        if includes(rules.field("styles"), path) {
            append(texts, fact)
        } else {
            let mapped = if truth(mapping) && own(mapping, path) {
                fallback(get(mapping, path), || path)
            } else {
                path
            };
            append(other, write(fact, "path", mapped))
        }
    }
    result(
        write(node, "facts", other),
        if length(texts) > 0 { texts } else { around },
    )
}

//! Bind the members of a declaration by their defining inputs. The host sees
//! opaque SDK objects and source identities. Only observations come back here.
use super::{AREA, F, catalog, text, yes};
use crate::foundation::rules::Rule;

/// Only a structured argument warrants serializing an object. A scalar
/// replaced later may be cyclic. Named constants use the SDK's string key.
pub(super) fn observation(rule: &Rule) -> Option<&'static str> {
    let kind = rule.kind.as_deref()?;
    if !AREA.groups.iter().any(|group| group.name == kind) {
        return None;
    }
    match rule.part.as_deref()? {
        "*" | "color" | "offset" => Some("record"),
        _ if rule.values.is_some() => Some("named"),
        _ => Some("number"),
    }
}

pub(super) fn member(
    rule: &Rule,
    value: Option<&F>,
    unit: Option<&F>,
    key: Option<&str>,
    explicit_null: bool,
) -> Option<F> {
    let part = rule.part.as_deref()?;
    let mut entry = F::object([("part", text(part))]);
    entry.assign("unit", unit);
    // JSON also writes non-finite numbers as null. Only a real nil clears ink.
    if rule.kind.as_deref() == Some("labelShadow")
        && part == "color"
        && explicit_null
        && value == Some(&F::Null)
    {
        entry.put("clear", F::Bool(true));
    }
    entry.assign("value", value);
    if let Some(values) = &rule.values
        && let Some(name) = key.or_else(|| value?.text())
    {
        entry.put("values", values.clone());
        entry.put("key", text(name));
    }
    Some(entry)
}

pub(super) fn observations(kind: &str, input: &str, facts: &F) -> Option<Vec<F>> {
    let first = catalog::lookup(input)?;
    if facts.items().first()?.string("input")? != input || observation(first).is_none() {
        return None;
    }
    facts
        .items()
        .iter()
        .map(|fact| {
            let rule = catalog::lookup(fact.string("input")?)?;
            if rule.kind.as_deref()? != kind || rule.property != first.property {
                return None;
            }
            member(
                rule,
                fact.field("value"),
                fact.field("unit"),
                fact.string("key"),
                yes(fact, "isNull"),
            )
        })
        .collect()
}

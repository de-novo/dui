//! Construct a declaration from its registry input, keeping the input
//! selector separate from the model value. An alias cannot redirect an
//! accepted value to a property the defining declaration does not write.
use super::*;
use crate::{
    AREAS, FactUnit,
    foundation::{
        register::{Converted, KindContext, Register},
        rules::Rule,
    },
};
use std::sync::LazyLock;

fn selected(v: &F) -> Option<Rule> {
    let base = catalog::lookup(v.string("input")?)?;
    let mut rule = if base.writes.is_some() {
        let w = catalog::selected(base, v)?;
        serde_json::from_slice::<Rule>(&serde_json::to_vec(&w).ok()?).ok()?
    } else {
        if base.part.is_some() {
            return None;
        }
        base.clone()
    };
    if let Some(axis) = v.field("yAxis") {
        rule.rest.insert("yAxis".into(), axis.clone());
    }
    Some(rule)
}

fn property(rule: &Rule, v: &F) -> Option<F> {
    let name = text(rule.property.as_ref()?);
    let Some(side) = rule.rest.get("mirrored") else {
        return Some(name);
    };
    let mirror = winners::mirror(&F::object([
        ("property", name),
        ("mirrored", side.clone()),
        ("direction", v.at("direction").clone()),
        ("swapSides", F::Bool(v.at("swapSides") != &F::Bool(false))),
    ]))?;
    mirror.field("property").cloned()
}

// The register returns None only for a reader requiring additional
// observations. A registered converter's rejection is final.
fn registered(rule: &Rule, v: &F) -> Option<Converted> {
    static REGISTER: LazyLock<Option<Register>> = LazyLock::new(|| Register::new(AREAS, &[]).ok());
    let unit: FactUnit = serde_json::from_value(v.at("unit").to_json()).ok()?;
    let context = KindContext {
        platform: v.string("input")?.split_once('/')?.0,
        unit: &unit,
        rule,
    };
    REGISTER
        .as_ref()?
        .convert_value(rule.kind.as_deref()?, v.field("value"), &context)
}

pub(super) fn convert(v: &F) -> Option<F> {
    let rule = selected(v)?;
    let mut value = if let Some(value) = v.field("prepared") {
        // A reader with SDK dependencies returned its concrete model value.
        value.clone()
    } else {
        match registered(&rule, v) {
            None => return Some(F::object([("delegate", F::Bool(true))])),
            Some(Converted::Value(style)) => {
                serde_json::from_slice::<F>(&serde_json::to_vec(&style).ok()?).ok()?
            }
            Some(Converted::Nothing | Converted::Unconverted(_) | Converted::Writes(_)) => {
                return None;
            }
        }
    };
    if rule.rest.get("mirroredValues") == Some(&F::Bool(true))
        && let Some(word @ ("start" | "end")) = value.string("value")
    {
        match v.string("direction")? {
            "ltr" => {}
            "rtl" => value.put("value", text(if word == "start" { "end" } else { "start" })),
            _ => return None,
        }
    }
    let style = F::object([("property", property(&rule, v)?), ("value", value)]);
    let mut result = F::object([
        ("style", style),
        ("precedence", F::numeric(rule.precedence.unwrap_or(0.))),
    ]);
    if rule.rest.get("default") == Some(&F::Bool(true)) {
        result.put("default", F::Bool(true))
    }
    Some(result)
}

pub(super) fn group(v: &F) -> Option<F> {
    let mut result = groups::compose(v)?;
    if let Some(input) = v.string("input") {
        let rule = catalog::lookup(input)?;
        if rule.kind.as_deref() != v.string("kind") {
            return None;
        }
        let value = result.at("value").clone();
        result.assign("value", None);
        if value != F::Null {
            let style = F::object([
                ("property", text(rule.property.as_ref()?)),
                ("from", F::Null),
                ("value", value),
            ]);
            result.put("style", style)
        }
    }
    Some(result)
}

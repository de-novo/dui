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
        let write = catalog::selected(base, v)?;
        // Rule metadata is typed, but nested tables also carry declaration
        // order (combination fields and keyword sets) and numeric token
        // types (integer feature settings). Retain those tables verbatim.
        let mut rule = serde_json::from_value::<Rule>(write.to_json()).ok()?;
        rule.values = write.field("values").cloned();
        rule.constant = write.field("constant").cloned();
        for (key, field) in &mut rule.rest {
            *field = write.field(key)?.clone();
        }
        rule
    } else {
        if base.part.is_some() {
            return None;
        }
        base.clone()
    };
    if let Some(axis) = v.field("yAxis") {
        rule.rest.insert("yAxis".into(), axis.clone());
    }
    if rule.kind.as_deref() == Some("owner") {
        rule.constant = Some(rule.rest.get("owners")?.field(v.string("owner")?)?.clone());
        rule.kind = Some("constant".to_owned());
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

fn shape(rule: &Rule, v: &F) -> Option<F> {
    let mut options = crate::inputs::register::options(rule);
    for field in ["direction", "size", "container", "parent", "owner", "yAxis"] {
        options.assign(field, v.field(field));
    }
    let context = serde_json::from_value(v.at("element").to_json()).ok()?;
    let value = shapes::read(
        rule.kind.as_deref()?,
        v.at("value"),
        &v.at("unit").to_json(),
        &options,
        &context,
    )?;
    serde_json::from_value(value).ok()
}

pub(super) fn convert(v: &F) -> Option<F> {
    let rule = selected(v)?;
    let kind = rule.kind.as_deref()?;
    let mut value = if v.has("element") {
        shape(&rule, v)?
    } else if matches!(
        kind,
        "dashes"
            | "composeShadow"
            | "flutterShadows"
            | "cssShadows"
            | "attributedShadow"
            | "translate"
            | "scale"
            | "cornerClip"
            | "alignmentPosition"
            | "flutterBlurRadius"
            | "roundedClip"
    ) {
        let mut request = v.clone();
        request.put("kind", text(kind));
        values::convert(&request)?
    } else if let Some(args) = v.field("android") {
        let result = crate::android::declaration(kind, args)?;
        if result == F::Null {
            return Some(F::object([("skip", F::Bool(true))]));
        }
        if result.has("ask") || result.has("error") {
            return Some(result);
        }
        result
    } else if kind == "composeForeground" {
        if v.has("unit") {
            return None;
        }
        if let Some(solid) = crate::drawing::foreground::solid(&v.at("value").to_json()) {
            serde_json::from_value(solid).ok()?
        } else {
            let paint = crate::android::declaration("composeBrush", v)?;
            if paint == F::Null {
                return Some(F::object([("skip", F::Bool(true))]));
            }
            paint
        }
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

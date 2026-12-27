//! Resolved fields of one Apple style declaration. Reuse the whole-value
//! readers, but never fill in missing fields from an initializer's defaults.
use super::{geometry, length, percent, properties};
use crate::{FactValue as F, inputs::declarations};
use serde_json::{Value, json};

pub(in crate::inputs) fn handles(kind: &str) -> bool {
    matches!(
        kind,
        "appleTransform3D" | "appleProjection" | "appleColorMatrix" | "appleTextShadow"
    )
}

pub(in crate::inputs) fn combine(kind: &str, entries: &[F]) -> Option<Vec<Value>> {
    let first = entries.first()?.at("fact");
    let platform = first.string("platform")?;
    let mut fields = F::object([]);
    for entry in entries {
        let fact = entry.at("fact");
        let input = format!("{platform}/{}", fact.string("path")?);
        let rule = declarations::defining_rule(&input)?;
        let name = rule.part.as_deref()?;
        if fact.string("platform") != Some(platform)
            || fact.field("from") != first.field("from")
            || fact.field("owner") != first.field("owner")
            || fact.has("problem")
            || rule.input != input
            || rule.kind.as_deref() != Some(kind)
            || entry.at("rule").string("part") != Some(name)
            || fields.has(name)
        {
            return None;
        }
        let value = fact.field("value")?;
        if matches!(name, "shadowOffset" | "shadowBlurRadius") {
            if fact.string("unit") != Some("dp") {
                return None;
            }
        } else if fact.has("unit") {
            return None;
        }
        if kind != "appleTextShadow" {
            value.number().filter(|n| n.is_finite())?;
        }
        fields.put(name, value.clone());
    }

    let write = |property: &str, value: Value| json!({"property":property,"value":value});
    match kind {
        "appleTransform3D" => Some(vec![write("transform", transform(&fields, 4)?)]),
        "appleProjection" => {
            // View.projectionEffect uses the view's local coordinate origin.
            let origin = length(percent(0.));
            Some(vec![
                write("transform", transform(&fields, 3)?),
                write("transformOriginX", origin.clone()),
                write("transformOriginY", origin),
            ])
        }
        "appleColorMatrix" if fields.pairs().len() == 20 => {
            Some(vec![write("filter", properties::cells(&fields)?)])
        }
        "appleTextShadow" => {
            let shadow = declarations::Action::Value.read(&F::object([
                ("kind", F::Text("attributedShadow".into())),
                ("unit", F::Text("dp".into())),
                ("value", fields),
            ]))?;
            Some(vec![write("textShadow", shadow.to_json())])
        }
        _ => None,
    }
}

// CATransform3D and ProjectionTransform number their rows and columns from one.
// The order in which the source assigns the fields has no geometric meaning.
fn transform(fields: &F, side: usize) -> Option<Value> {
    let mut values = Vec::with_capacity(side * side);
    for row in 1..=side {
        for column in 1..=side {
            values.push(fields.field(&format!("m{row}{column}"))?.to_json());
        }
    }
    geometry::matrix(&Value::Array(values))
}

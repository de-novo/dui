//! The styles of an inline SVG drawing as the rasterizer needs them. It reads attributes
//! and knows neither tokens, the units of layout nor the elements around the drawing, so
//! each element gets its computed values (SVG 2 §6.6).

use super::{paint_units::ElementUnits, style_values::Values};
use crate::{ComputedStyle, LengthValue, RValue, RenderEnv, compute_style_in, condition_applies};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Vector styles a child takes from its parent, other than those the shared style table
/// lists (SVG 2 §13.2, §13.5 and §13.7.2).
pub(crate) const INHERITED: [&str; 21] = [
    "fillPaint",
    "fillOpacity",
    "strokePaint",
    "strokeWidth",
    "strokeLineCap",
    "strokeLineJoin",
    "strokeMiterlimit",
    "strokeDashArray",
    "strokeDashOffset",
    "strokeOpacity",
    "fillRule",
    "clipFillRule",
    "paintOrder",
    "textAnchor",
    "dominantBaseline",
    "edgeRendering",
    "vectorColorInterpolation",
    "filterColorSpace",
    "pathMarkerStart",
    "pathMarkerMid",
    "pathMarkerEnd",
];

/// Inherited styles of the page that the outermost drawing passes on to its content: text
/// in a drawing takes its base direction from the page (SVG 2 §11.10.1).
const FROM_PAGE: [&str; 1] = ["writingDirection"];

/// A computed value as a declared one, or `None` for the values kept as declared.
fn declared(value: &RValue, color: Option<&RValue>) -> Option<Value> {
    let ink = |color: u32| json!({"kind": "color", "value": format!("#{color:08x}")});
    match value {
        RValue::Color(color) => Some(ink(*color)),
        RValue::Keyword(keyword) if keyword.eq_ignore_ascii_case("currentcolor") => {
            Some(ink(match color {
                Some(RValue::Color(color)) => *color,
                Some(_) | None => 0x000000ff,
            }))
        }
        RValue::Keyword(keyword) => Some(json!({"kind": "keyword", "value": keyword})),
        RValue::Number(number) => Some(json!({"kind": "number", "value": number})),
        RValue::Length(LengthValue::Px(px)) => {
            Some(json!({"kind": "length", "value": px, "unit": "px"}))
        }
        RValue::Length(LengthValue::Fraction(part)) => {
            Some(json!({"kind": "length", "value": part * 100.0, "unit": "percent"}))
        }
        RValue::Calculation(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_)
        | RValue::TextShadows(_)
        | RValue::Position(_)
        | RValue::Image(_) => None,
    }
}

/// The declarations of one element of a drawing with their computed values. `root` is the
/// drawing itself, which also takes the inherited styles of the elements around it.
pub(crate) fn style(
    node: &Value,
    computed: &ComputedStyle,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: ElementUnits<'_>,
    root: bool,
) -> Value {
    styles(node, computed, tokens, env, (units, root), &|_| true)
}

/// The same for the properties that are `wanted`.
fn styles(
    node: &Value,
    computed: &ComputedStyle,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    (units, root): (ElementUnits<'_>, bool),
    wanted: &dyn Fn(&str) -> bool,
) -> Value {
    let color = computed.values.get("color");
    let mut winners: Vec<(&str, Value, &Value)> = Vec::new();
    for declaration in node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|declaration| condition_applies(declaration.get("when"), env))
    {
        let (Some(property), Some(value)) = (
            declaration.get("property").and_then(Value::as_str),
            declaration.get("value"),
        ) else {
            continue;
        };
        if !wanted(property) {
            continue;
        }
        // The rasterizer inherits by itself below the root. Writing the copy would also
        // keep an element a `use` instantiates from taking the styles of the `use`.
        if !root && declaration["provenance"] == "inherited" {
            continue;
        }
        // An attribute of the parent is a style too, which only the rasterizer knows.
        let inherits = !root && value["value"] == "inherit" && crate::is_inherited(property);
        let value = if inherits {
            value.clone()
        } else {
            computed
                .values
                .get(property)
                .and_then(|value| declared(value, color))
                .unwrap_or_else(|| units.settle(property, value, tokens).into_owned())
        };
        let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
        let value = super::lighting::in_filter_space(tag, property, value, &computed.values);
        winners.retain(|(name, ..)| *name != property);
        winners.push((property, value, &declaration["from"]["text"]));
    }
    if root {
        for (property, value) in &computed.values {
            let property = property.as_str();
            if (INHERITED.contains(&property) || FROM_PAGE.contains(&property))
                && !winners.iter().any(|(name, ..)| *name == property)
                && !own_attribute(node, property)
                && let Some(value) = declared(value, color)
            {
                winners.push((property, value, &Value::Null));
            }
        }
    }
    winners
        .into_iter()
        .map(|(property, value, source)| {
            // The text of a transform without a type tells whether the attribute stands.
            if property == "transform" && value["kind"] == "unresolved" {
                json!({"property": property, "value": value, "from": {"text": source}})
            } else {
                json!({"property": property, "value": value})
            }
        })
        .collect()
}

/// Whether the element sets a style with its SVG attribute.
fn own_attribute(node: &Value, property: &str) -> bool {
    crate::svg_attribute_of(node, property).is_some_and(|name| {
        node.get("props")
            .and_then(Value::as_object)
            .is_some_and(|props| {
                props
                    .keys()
                    .any(|key| dui_layout::svg_attribute_name(key) == name)
            })
    })
}

/// A copy of a drawing with the computed values of all its elements, without the styles that
/// the text of the drawing does not depend on.
pub(super) fn drawing<'u>(
    node: &Value,
    parent: &Values,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: &dyn Fn(&Value) -> ElementUnits<'u>,
    root: bool,
) -> Value {
    let Value::Object(fields) = node else {
        return node.clone();
    };
    if fields.get("kind").and_then(Value::as_str) != Some("element") {
        return node.clone();
    }
    let own = units(node);
    let computed = compute_style_in(node, parent, tokens, env, own);
    let mut out = serde_json::Map::new();
    for (name, value) in fields {
        let value = match (name.as_str(), value) {
            ("children", Value::Array(children)) => children
                .iter()
                .map(|child| drawing(child, &computed.values, tokens, env, units, false))
                .collect(),
            ("style", _) => continue,
            _ => value.clone(),
        };
        out.insert(name.clone(), value);
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    let wanted = |property: &str| crate::inline_svg::read_styles::reads_style(tag, property);
    let style = styles(node, &computed, tokens, env, (own, root), &wanted);
    if style.as_array().is_some_and(|style| !style.is_empty()) {
        out.insert("style".into(), style);
    }
    Value::Object(out)
}

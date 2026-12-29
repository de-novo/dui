//! The styles of an inline SVG drawing as the rasterizer needs them. It reads attributes
//! and knows neither tokens, the units of layout nor the elements around the drawing, so
//! each element gets its computed values (SVG 2 §6.6).

use super::{node_table::without_origins, paint_units::ElementUnits, style_values::Values};
use crate::{
    ComputedStyle, LengthValue, RValue, RenderEnv, compute_wanted_style, condition_applies,
    inline_svg::read_styles,
};
use serde_json::{Value, json};
use std::borrow::Cow;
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
        if !root {
            match crate::svg_files::inside_drawing(declaration) {
                None => continue,
                Some(Cow::Owned(own)) => {
                    winners.retain(|(name, ..)| *name != property);
                    winners.push((property, own["value"].clone(), &declaration["from"]["text"]));
                    continue;
                }
                Some(Cow::Borrowed(_)) => {}
            }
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

/// A copy of a drawing with the computed values of all its elements. It leaves out what the text
/// of the drawing does not depend on: other styles, and where in the source or in the page the
/// elements come from.
pub(super) struct Drawing<'a, 'u> {
    pub(super) tokens: &'a BTreeMap<String, Value>,
    pub(super) env: &'a RenderEnv,
    pub(super) units: &'a dyn Fn(&Value) -> ElementUnits<'u>,
}

impl Drawing<'_, '_> {
    /// The copy of the drawing `root`, which keeps its own id and place.
    pub(super) fn copy(&self, root: &Value, parent: &Values) -> Value {
        self.node(root, parent, &mut 0, true)
    }

    /// `count` numbers what is in the drawing. In place of the ids of the page the numbers make
    /// equal drawings equal wherever they stand.
    fn node(&self, node: &Value, parent: &Values, count: &mut usize, root: bool) -> Value {
        let Value::Object(fields) = node else {
            return node.clone();
        };
        let element = fields.get("kind").and_then(Value::as_str) == Some("element");
        let kept = fields.iter().filter(|(name, _)| match name.as_str() {
            "location" => root,
            "style" | "children" => !element,
            _ => true,
        });
        let mut out = without_origins(kept);
        if !root && out.contains_key("id") {
            out.insert("id".into(), count.to_string().into());
            *count += 1;
        }
        if !element {
            return Value::Object(out);
        }
        let tag = node["tag"].as_str().unwrap_or_default();
        let own = (self.units)(node);
        let needed = |property: &str| read_styles::needs_style(tag, property);
        let (tokens, env) = (self.tokens, self.env);
        let computed = compute_wanted_style(node, parent, tokens, env, own, &needed, None);
        let wanted = |property: &str| read_styles::reads_style(tag, property);
        let style = styles(node, &computed, tokens, env, (own, root), &wanted);
        if style.as_array().is_some_and(|style| !style.is_empty()) {
            out.insert("style".into(), style);
        }
        match fields.get("children") {
            Some(Value::Array(children)) => {
                let children = children
                    .iter()
                    .map(|child| self.node(child, &computed.values, count, false));
                out.insert("children".into(), children.collect());
            }
            Some(other) => {
                out.insert("children".into(), other.clone());
            }
            None => {}
        }
        Value::Object(out)
    }
}

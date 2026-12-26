//! A later assignment replaces a part in place, except for incremental tab edits.
use super::{
    ElementInputs, F, paint,
    shapes::{self, hex, keyword, length, only},
    transforms,
};
use serde_json::{Value as V, json};
mod layers;
mod text;

pub use text::tab;

pub use super::sdk::shadow_conflict;
use dui_core::source_model::StyleValue;

#[derive(serde::Deserialize)]
struct Chain {
    filters: Vec<Effect>,
    facts: Vec<Position>,
}

#[derive(serde::Deserialize)]
struct Effect {
    index: usize,
    input: String,
    value: Option<StyleValue>,
}

#[derive(serde::Deserialize)]
struct Position {
    part: Option<String>,
    modifier: Option<String>,
    filter: bool,
}

/// A shadow is one effect. Only the last write to each part counts when
/// determining whether another modifier splits that effect.
pub fn filter_chain(request: &F) -> Result<StyleValue, &'static str> {
    let Chain { filters, facts } = serde_json::from_value(request.to_json())
        .map_err(|_| "Could not read the layer effects")?;
    let mut operations = Vec::new();
    let mut assignment = false;
    let mut shadow = None;
    let mut start = facts.len();
    let mut end = 0;
    for entry in filters {
        let index = entry.index;
        let position = facts.get(index).ok_or("Missing effect position")?;
        let Some(StyleValue::Filters { operations: next }) = entry.value else {
            return Err("An unresolved effect prevents composing the layer shadow");
        };
        if entry.input == "layerShadow" {
            if next.is_empty() {
                continue;
            }
            if shadow.replace(index).is_some() {
                return Err("Multiple layer shadows need separate targets");
            }
        } else if position.modifier.as_deref() != Some("inner-first") {
            if assignment {
                return Err("Competing filter assignments have no defined composition order");
            }
            assignment = true;
        }
        start = start.min(index);
        end = end.max(index);
        operations.extend(next);
    }
    let mut parts = std::collections::BTreeMap::new();
    for (i, fact) in facts.iter().enumerate() {
        if let Some(part) = &fact.part {
            parts.insert(part, i);
        }
    }
    let first = shadow
        .and_then(|_| parts.into_values().min())
        .unwrap_or(start);
    for (i, fact) in facts.iter().enumerate() {
        if fact.part.is_some() {
            continue;
        }
        if fact.filter {
            if first < i && shadow.is_some_and(|at| i < at) {
                return Err("An effect separates members of the layer shadow");
            }
        } else if start.min(first) < i && i < end && fact.modifier.is_some() {
            return Err("An intervening modifier needs a separate effect layer");
        }
    }
    Ok(StyleValue::Filters { operations })
}

pub fn combine(kind: &str, entries: &[F], context: &ElementInputs) -> Option<Vec<V>> {
    if crate::android::members::handles(kind) {
        return crate::android::members::combine(kind, entries);
    }
    if super::sdk::apple_members::handles(kind) {
        return super::sdk::apple_members::combine(kind, entries);
    }
    if kind == "viewConstraints" {
        return super::constraints::group(entries);
    }
    if matches!(
        kind,
        "layerEdges"
            | "monochrome"
            | "threshold"
            | "invisibleMarks"
            | "indicatorInsets"
            | "layerFrame"
            | "layerGradient"
            | "layerShadow"
            | "paragraphIndent"
    ) {
        return super::sdk::group(kind, entries, context);
    }
    if matches!(
        kind,
        "scrollbarMargins"
            | "boxOffset"
            | "followerLink"
            | "menuPoint"
            | "badgePoint"
            | "tooltipGap"
    ) {
        return super::placement::group(kind, entries, context);
    }
    if kind == "tabStopSet" {
        return text::stops(entries, context);
    }
    let mut parts = F::object([]);
    for e in entries {
        let name = e.at("rule").string("part")?;
        parts.put(name, e.clone())
    }
    if !matches!(kind, "viewShadow" | "facadeTransform")
        && parts.pairs().iter().any(|(_, e)| e.at("fact").has("unit"))
    {
        return None;
    }
    match kind {
        "fontFeatureSet" => text::features(&parts),
        "decorationSet" => text::decoration(&parts),
        "fillLayerSet" => layers::background(&parts),
        "nineSlice" => layers::border(&parts),
        "viewShadow" => shadow(&parts, context),
        "facadeTransform" => facade(&parts),
        "iconEffect" => icon(&parts),
        _ => None,
    }
}

fn write(property: &str, value: V) -> V {
    json!({"property":property,"value":value})
}

fn value(p: &F, name: &str, default: V) -> V {
    p.at(name)
        .at("fact")
        .field("value")
        .map_or(default, F::to_json)
}

fn icon(p: &F) -> Option<Vec<V>> {
    let list = |k| match value(p, k, V::Null) {
        v if v.is_null() || v == "none" => Some(vec![]),
        V::Array(a) => Some(a),
        V::Bool(_) | V::Number(_) | V::String(_) | V::Object(_) | V::Null => None,
    };
    let shadows = list("shadow")?;
    if shadows.len() > 1 {
        return None;
    }
    let mut filter = list("filter")?;
    if let Some(s) = shadows.first() {
        filter.insert(0, json!({"dropShadow":s}))
    }
    Some(vec![write(
        "filter",
        paint::read("filters", &V::Array(filter), &V::Null)?,
    )])
}

// A rounded border box is the shadow path only on an opaque surface.
fn shadow(p: &F, context: &ElementInputs) -> Option<Vec<V>> {
    let number = |key: &str, unit: Option<&str>, default: f64| {
        let Some(entry) = p.field(key) else {
            return Some(default);
        };
        let f = entry.at("fact");
        if f.string("unit") != unit {
            return None;
        }
        f.at("value").number().filter(|n| *n >= 0.)
    };
    let opacity = number("opacity", None, 0.)?;
    let blur = number("radius", Some("dp"), 3.)?;
    let mut color = shapes::bytes(&value(p, "color", json!([0, 0, 0, 255])))?;
    if opacity > 1. {
        return None;
    }
    let offset = value(p, "offset", json!({"height":{"value":-3,"unit":"dp"}}));
    only(&offset, &["width", "height"])?;
    let axis = |key: &str| {
        let d = length(
            offset
                .get(key)
                .filter(|v| !v.is_null())
                .unwrap_or(&json!({"value":0})),
            true,
            false,
        )?;
        let n = d["value"].as_f64()?;
        (n == 0. || d["unit"] == "dp").then_some(n)
    };
    let (x, y) = (axis("width")?, axis("height")?);
    let mut layers = vec![];
    if opacity > 0. && color[3] != 0 {
        let ink = &context.siblings.get("surface")?["value"];
        if shapes::bytes(ink)?[3] != 255 {
            return None;
        }
        color[3] = (f64::from(color[3]) * opacity).round() as u8;
        layers.push(json!({"x":x,"y":y,"blur":blur,"color":color}))
    }
    Some(vec![write(
        "boxShadow",
        paint::read("boxShadows", &json!(layers), &json!({"blur":"sigma"}))?,
    )])
}

fn translate([x, y, z]: [f64; 3]) -> V {
    let dp = |n| json!({"value":n,"unit":"dp"});
    let mut v = json!({"x":dp(x),"y":dp(y)});
    if z != 0. {
        v["z"] = dp(z)
    }
    json!({"translate":v})
}

// WinUI documents no composition order for a rotation with non-uniform scale,
// or a matrix with any of the other operations.
fn facade(p: &F) -> Option<Vec<V>> {
    let vector = |key: &str, ones: &[&str]| {
        let f = p.at(key).at("fact");
        if f.has("unit")
            || f.at("value")
                .pairs()
                .iter()
                .any(|(_, v)| v.number().is_none())
        {
            return None;
        }
        shapes::numbers(&value(p, key, json!({})), ["x", "y", "z"], ones)
    };
    let zero = [0.; 3];
    let by = vector("translation", &[])?;
    let pivot = vector("centerPoint", &[])?;
    let axis = vector("rotationAxis", &["z"])?;
    let scale = vector("scale", &["x", "y", "z"])?;
    let [x, y, z] = scale;
    let angle = value(p, "rotation", json!(0)).as_f64()?;
    if p.at("rotation").at("fact").has("unit") || angle != 0. && (x != y || y != z) {
        return None;
    }
    let mut ops = vec![];
    if angle != 0. {
        let [x, y, z] = axis;
        let spin = json!({"value":angle,"unit":"deg"});
        ops.push(if x == 0. && y == 0. && z > 0. {
            json!({"rotate":spin})
        } else {
            json!({"rotate3d":{"x":x,"y":y,"z":z,"angle":spin}})
        })
    }
    if scale != [1.; 3] {
        let mut v = json!({"x":x,"y":y});
        if z != 1. {
            v["z"] = json!(z)
        }
        ops.push(json!({"scale":v}))
    }
    let matrix = value(p, "matrix", V::Null);
    if !matrix.is_null() {
        if !ops.is_empty() || by != zero {
            return None;
        }
        ops.push(json!({"matrix":matrix}))
    }
    if !ops.is_empty() && pivot != zero {
        ops.insert(0, translate(pivot));
        ops.push(translate(pivot.map(|n| -n)))
    }
    if by != zero || ops.is_empty() {
        ops.insert(0, translate(by))
    }
    let origin = json!({"kind":"length","value":0,"unit":"px"});
    Some(vec![
        write(
            "transform",
            transforms::read("transforms", &json!(ops), &V::Null)?,
        ),
        write("transformOriginX", origin.clone()),
        write("transformOriginY", origin),
    ])
}

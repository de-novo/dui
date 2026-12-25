//! Compose offscreen layers and the declarations that belong to them.
use serde::Serialize;
use serde_json::{Value as V, json};
use std::collections::BTreeMap;

enum LayerKey {
    Block,
    Index,
}

fn key(input: &str) -> Option<LayerKey> {
    if input == "layerTransform" {
        return Some(LayerKey::Block);
    }
    let name = input.strip_prefix("Compose/androidx.compose.ui.")?;
    if matches!(
        name,
        "draw.AlphaKt.alpha"
            | "draw.BlurKt.blur"
            | "graphics.GraphicsLayerModifierKt.graphicsLayer"
    ) {
        return Some(LayerKey::Index);
    }
    (name.starts_with("graphics.GraphicsLayerScope.")
        || name.starts_with("graphics.layer.GraphicsLayer."))
    .then_some(LayerKey::Block)
}

/// A negative answer rules out layer additions for any style or index.
/// The proof tools can carry this bit alongside their input-name lookup.
pub fn is_layer_input(input: &str) -> bool {
    key(input).is_some()
}

pub fn layer_of(v: &V) -> Option<V> {
    match key(v["input"].as_str()?)? {
        LayerKey::Block => Some(json!("block")),
        LayerKey::Index => v.get("index").cloned(),
    }
}

pub fn groups(items: &[V]) -> Vec<Vec<usize>> {
    let mut layers: Vec<(V, Vec<usize>)> = vec![];
    for (i, v) in items.iter().enumerate() {
        let Some(key) = layer_of(v) else { continue };
        if v["style"].is_null() {
            continue;
        }
        if let Some((_, indices)) = layers.iter_mut().find(|(k, _)| *k == key) {
            indices.push(i)
        } else {
            layers.push((key, vec![i]))
        }
    }
    layers.into_iter().map(|(_, g)| g).collect()
}

fn clip() -> V {
    let zero = json!({"unit":"px","value":0});
    json!({"kind":"clipShape","clips":[{"shape":{"inset":{"left":zero,"right":zero,"top":zero,"bottom":zero}}}]})
}

type Styles<'a> = BTreeMap<&'a str, &'a V>;

fn cuts(values: &Styles<'_>, items: &[V], last: &V) -> Vec<(&'static str, V)> {
    let get = |key: &str| values.get(key).copied().unwrap_or(&V::Null);
    let op = get("opacity");
    let faded = op["kind"] == "number"
        && op["value"].as_f64().is_some_and(|n| n < 1.)
        && get("opacityCompositing")["value"] != "per-draw";
    let blended = values.contains_key("blendMode") && get("blendMode")["value"] != "normal";
    let picture =
        faded || blended || get("isolation")["value"] == "isolate" || values.contains_key("filter");
    if !picture || values.contains_key("clipShape") || values.contains_key("overflowX") {
        return vec![];
    }
    let outside = items.iter().any(|r| {
        let style = &r["style"];
        let spread = style["property"] == "elevation"
            || style["property"] == "filter"
                && style["value"]["operations"]
                    .as_array()
                    .is_some_and(|ops| ops.iter().any(|op| op["kind"] == "blur"));
        spread && r["index"].as_f64() <= last["index"].as_f64()
    });
    if !outside {
        return vec![("clipShape", clip())];
    }
    let mut writes = vec![
        ("overflowX", json!({"kind":"keyword","value":"clip"})),
        ("overflowY", json!({"kind":"keyword","value":"clip"})),
    ];
    if items.iter().any(|r| {
        let style = &r["style"];
        matches!(
            style["property"].as_str(),
            Some(
                "borderTopLeftRadius"
                    | "borderTopRightRadius"
                    | "borderBottomLeftRadius"
                    | "borderBottomRightRadius"
            )
        ) && style["value"]["value"].as_f64() != Some(0.)
    }) {
        writes.push((
            "overflowClipRadius",
            json!({"kind":"length","unit":"px","value":0}),
        ))
    }
    writes
}

fn shadows(values: &Styles<'_>) -> Vec<(&'static str, V)> {
    let get = |key: &str| values.get(key).copied().unwrap_or(&V::Null);
    let op = get("opacity");
    let alpha = op["value"].as_f64().unwrap_or(1.);
    if op["kind"] != "number"
        || alpha >= 1.
        || get("elevation")["value"].as_f64().unwrap_or_default() <= 0.
    {
        return vec![];
    }
    let mut out = vec![];
    for key in ["elevationAmbientColor", "elevationSpotColor"] {
        let color = get(key)["value"].as_str().unwrap_or("#000000");
        let Some(rgb) = color.get(..7) else { continue };
        let a = u8::from_str_radix(color.get(7..).unwrap_or_default(), 16).unwrap_or(255);
        let left = (f64::from(a) * alpha).round() as u8;
        let mut value = rgb.to_ascii_lowercase();
        if left != 255 {
            value.push_str(&format!("{left:02x}"))
        }
        out.push((key, json!({"kind":"color","value":value})))
    }
    out.push((
        "elevationUnderBox",
        json!({"kind":"keyword","value":"whole"}),
    ));
    if get("opacityCompositing")["value"] != "per-draw" {
        out.push((
            "opacityCompositing",
            json!({"kind":"keyword","value":"shadow-apart"}),
        ))
    }
    out
}

/// Additions keep the original declaration's provenance, including any
/// precedence markers or source handles owned by the host.
#[derive(Serialize)]
pub struct Addition {
    after: usize,
    property: &'static str,
    value: V,
}

#[derive(Clone, Copy)]
pub enum Pass {
    Clip,
    Shadow,
    Both,
}

pub fn additions(items: &[V], pass: Pass) -> Vec<Addition> {
    let mut out = vec![];
    for group in groups(items) {
        let Some(&after) = group.last() else { continue };
        let values: Styles = group
            .iter()
            .filter_map(|&i| {
                let s = &items[i]["style"];
                Some((s["property"].as_str()?, &s["value"]))
            })
            .collect();
        let mut add = |writes: Vec<(&'static str, V)>| {
            out.extend(writes.into_iter().map(|(property, value)| Addition {
                after,
                property,
                value,
            }));
        };
        if matches!(pass, Pass::Clip | Pass::Both) {
            add(cuts(&values, items, &items[after]));
        }
        if matches!(pass, Pass::Shadow | Pass::Both) {
            add(shadows(&values));
        }
    }
    out
}

fn cut_frames(input: &V) -> Option<Vec<V>> {
    let mut frames = input.as_array().cloned().unwrap_or_else(|| {
        vec![
            json!({"offset":0,"value":{"value":0}}),
            json!({"offset":1,"value":{"value":1}}),
        ]
    });
    if frames.first()?["offset"].as_f64()? > 0. {
        frames.insert(0, json!({"offset":0}))
    }
    if frames.last()?["offset"].as_f64()? < 1. {
        frames.push(json!({"offset":1}))
    }
    let faded = |v: &V| v["value"]["value"].as_f64().is_some_and(|n| n < 1.);
    let mut out = vec![];
    let mut push = |offset: &V, cut: bool| {
        let same = |v: &V| v.get("value").is_some() == cut;
        if out.last().is_some_and(|v: &V| {
            same(v)
                && (v["offset"].as_f64() == offset.as_f64()
                    || out.iter().rev().nth(1).is_some_and(same))
        }) {
            out.pop();
        }
        out.push(if cut {
            json!({"offset":offset,"value":clip(),"composition":"intersect"})
        } else {
            json!({"offset":offset})
        })
    };
    for pair in frames.windows(2) {
        for f in pair {
            push(&f["offset"], pair.iter().any(faded))
        }
    }
    push(&json!(1), faded(frames.last()?));
    Some(out)
}

fn fade(v: &V) -> Option<&V> {
    if !v["part"].is_null() {
        return None;
    }
    v["tracks"]
        .as_array()?
        .iter()
        .find(|t| t["property"] == "opacity")
}

/// Return only the extra track or geometry flag. The caller owns the
/// other tracks, including the order of the fields of a filter.
pub fn animations(platform: &V, items: &V) -> Option<V> {
    let mut additions = vec![];
    if platform == "Compose" {
        let all = items.as_array()?;
        let scaled = |a: &V| a["geometry"]["scaled"].is_object() || a["geometry"]["scaled"] == true;
        let shared = all.iter().any(scaled);
        let fading = all.iter().any(|a| fade(a).is_some());
        for (index, a) in all.iter().enumerate() {
            if shared {
                if fading && scaled(a) {
                    additions.push(json!({"index":index,"geometry":{"clipsFading":true}}));
                }
            } else if let Some(op) = fade(a) {
                let frames = cut_frames(&op["keyframes"])?;
                additions.push(
                    json!({"index":index,"track":{"property":"clipShape","keyframes":frames}}),
                );
            }
        }
    }
    Some(V::Array(additions))
}

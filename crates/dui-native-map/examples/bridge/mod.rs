//! Names at the temporary Node boundary. Each operation decodes its
//! structured arguments once, before handing them to the drawing area.
use dui_core::source_model::DrawSegment as S;
use dui_native_map::FactValue;
use dui_native_map::drawing::{
    decoration, foreground,
    geometry::{self as g, Point as P},
    groups, inside, layers, moves, notch, outlines, particles, parts, polygon, swift_mesh,
};
use serde::de::DeserializeOwned;
use serde_json::{Value as V, json};

fn get<T: DeserializeOwned>(v: &V) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

fn path(v: &V) -> Option<Vec<S>> {
    let mut parts = v.as_array()?.clone();
    for s in &mut parts {
        if s["kind"] == "quadratic" {
            s["kind"] = json!("quad")
        }
        if s["kind"] == "arc" && s.get("rotation").is_none() {
            s["rotation"] = json!(0)
        }
    }
    serde_json::from_value(V::Array(parts)).ok()
}

fn geometry(name: &str, a: &V) -> Option<V> {
    let first = &a[0];
    let segments = || path(first);
    Some(match name {
        "arcSweep" => json!(g::sweep(
            first["start"].as_f64()?,
            first["end"].as_f64()?,
            first["counterclockwise"] == true
        )),
        "subpaths" => json!(g::subpaths(&segments()?)),
        "segmentsOf" => json!(g::segments(get(first)?)),
        "reverseSegments" => json!(g::reverse(&segments()?)),
        "pointAt" => json!(g::point_at(get(first)?, &get(&a[1])?, a[2].as_f64()?)),
        "tAtLength" => json!(g::parameter(
            get(first)?,
            &get(&a[1])?,
            a[2].as_f64()?,
            a[3].as_f64()?
        )),
        "measured" => json!(g::measured(&get(first)?)),
        "pathLength" => json!(g::length(&segments()?)),
        "contourCount" => json!(g::contours(&segments()?)),
        "trimSegments" => json!(g::trim(&segments()?, a[1].as_f64()?, a[2].as_f64()?)),
        "flattenSegments" => json!(g::flatten(&segments()?, a[1].as_f64().unwrap_or(0.6))),
        "pathShapeSegments" => json!(outlines::shape_segments(&segments()?)),
        "pathOutline" if a[1].is_null() => json!(outlines::path(
            first,
            a[2]["space"] == "layer",
            a[2]["yAxis"] == "down"
        )?),
        "givenOutline" if a[1].is_null() => json!(outlines::given(first)?),
        "sideBySide" => json!(outlines::union(segments()?, path(&a[1])?)?),
        "allBut" => {
            let others = a[1]
                .as_array()?
                .iter()
                .map(path)
                .collect::<Option<Vec<_>>>()?;
            json!(outlines::inverse(&segments()?, &others)?)
        }
        "boundsOf" => json!(moves::bounds(&segments()?, a[1]["handles"] == true)?),
        "namedOutline" => json!(moves::named(
            first.as_str()?,
            a[1].as_f64().unwrap_or_default()
        )?),
        "cornerRadius" => json!(polygon::radius(first, a[1].as_f64()?)?),
        "factoryPolygon" => json!(polygon::factory(first, get(&a[1])?)?),
        "polygonCorners" => polygon::corners(first)?,
        "polygonPoints" => polygon::points(first, &a[1], &a[2])?,
        "needsSize" => json!(polygon::needs_size(first, &a[1])),
        "shares" => json!(outlines::coordinates(get(first)?, Some(get(&a[1])?))),
        _ => return transform(name, a),
    })
}

fn transform(name: &str, a: &V) -> Option<V> {
    let mut parts = path(&a[0])?;
    match name {
        "shifted" => {
            let d = P {
                x: a[1].as_f64()?,
                y: a[2].as_f64()?,
            };
            moves::map(&mut parts, |p| p.plus(d));
        }
        "turned" => moves::turn(&mut parts, a[1].as_f64()?, get(&a[2])?),
        "scaled" => moves::scale(&mut parts, get(&a[1])?, get(&a[2])?),
        "affine" => {
            let [aa, b, c, d, x, y]: [f64; 6] = get(&a[1])?;
            moves::map(&mut parts, |p| P {
                x: aa * p.x + c * p.y + x,
                y: b * p.x + d * p.y + y,
            });
        }
        "mirror" => {
            let w = a[1].as_f64()?;
            moves::map(&mut parts, |p| P { x: w - p.x, y: p.y })
        }
        "moved" => moves::transform(&mut parts, &a[1], get(&a[2])?, &V::Null)?,
        "scaledToFit" => {
            moves::transform(&mut parts, &json!({"scaleToFit":a[1]}), get(&a[2])?, &a[3])?
        }
        _ => return None,
    }
    let mut result = json!(parts);
    for (i, item) in a[0].as_array()?.iter().enumerate() {
        if item["kind"] == "quadratic" {
            result[i]["kind"] = json!("quadratic")
        }
    }
    Some(result)
}

pub fn convert(name: &str, input: &FactValue) -> Option<V> {
    let a = input.to_json();
    let (v, b) = (&a[0], &a[1]);
    Some(match name {
        "meshLayers" | "meshSource" => {
            swift_mesh::mesh(v, name == "meshSource").unwrap_or_else(|reason| json!(reason))
        }
        "meshView" => swift_mesh::view(v)?,
        "meshPoints" => swift_mesh::points(v)?,
        "particles" => {
            let FactValue::List(values) = input else {
                return None;
            };
            particles::convert(values.first()?, b.as_str().unwrap_or_default())?
        }
        "layerOf" => layers::layer_of(v)?,
        "layersOf" => {
            let groups = layers::groups(v.as_array()?);
            json!(
                groups
                    .into_iter()
                    .map(|g| g.into_iter().map(|i| &v[i]).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            )
        }
        "withLayerCuts" => json!(layers::additions(v.as_array()?, layers::Pass::Clip)),
        "withLayerShadows" => json!(layers::additions(v.as_array()?, layers::Pass::Shadow)),
        "withLayers" => json!(layers::additions(v.as_array()?, layers::Pass::Both)),
        "withFadeCuts" => layers::animations(v, b)?,
        "clipInside" => inside::clip(v, b, &a[2])?,
        "filterInside" => inside::filter(v, b)?,
        "androidForeground" | "flutterForeground" | "decorationFill" | "vectorViewport" => {
            combine(name, v)?
        }
        "composeForeground" if b.is_null() => foreground::solid(v)?,
        "byteMatrix" if b.is_null() => {
            json!({"kind":"filters","operations":[decoration::matrix(v)?]})
        }
        "notchedBar" => notch::outline(v, b, &a[2], &a[3]).unwrap_or_else(V::String),
        "across" | "byState" | "pictureWidth" => parts::updates(name, v.get("value")?, b)?,
        _ => return geometry(name, &a),
    })
}

fn combine(name: &str, entries: &V) -> Option<V> {
    use groups::Group;
    let group = match name {
        "vectorViewport" => Group::Viewport,
        "decorationFill" => Group::Decoration,
        "androidForeground" => Group::Android,
        "flutterForeground" => Group::Flutter,
        _ => return None,
    };
    let entries = entries.as_array()?;
    let source = entries
        .iter()
        .rev()
        .find(|e| e["rule"]["part"] == "gravity")
        .or_else(|| entries.first())?;
    let parts = entries.iter().map(|e| {
        let fact = &e["fact"];
        if fact.get("unit").is_some() {
            return None;
        }
        Some((e["rule"]["part"].as_str()?, fact.get("value")?.clone()))
    });
    let (property, value) = group.combine(parts, &source["fact"]["direction"])?;
    Some(json!([{"property":property,"value":value}]))
}

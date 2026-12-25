//! Resolved emitter properties to particle sources. Keep the original
//! field order when listing properties that could not be represented.
use super::particle_image;
use crate::FactValue;
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    sync::LazyLock,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Measure {
    Number,
    Radians,
    NegativeRadians,
}

#[derive(Deserialize)]
struct Fields {
    layer: BTreeSet<String>,
    cell: BTreeSet<String>,
    attributes: BTreeMap<String, (String, Measure)>,
    modes: BTreeMap<String, serde_json::Map<String, V>>,
    orders: BTreeMap<String, serde_json::Map<String, V>>,
}

static FIELDS: LazyLock<Option<Fields>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../rules/input/particle-fields.v1.json"
    ))
    .ok()
});

fn degrees(value: f64) -> f64 {
    value * 180. / PI
}

fn channels(v: &V, suffix: &str) -> Option<[f64; 4]> {
    let mut out = [0.; 4];
    for (i, k) in ["red", "green", "blue", "alpha"].into_iter().enumerate() {
        out[i] = v.get(format!("{k}{suffix}")).map_or(Some(0.), V::as_f64)?;
    }
    Some(out)
}

fn keys(v: &FactValue) -> impl Iterator<Item = &str> {
    let fields = if let FactValue::Record(fields) = v {
        fields.as_slice()
    } else {
        &[]
    };
    fields.iter().map(|(name, _)| name.as_str())
}

fn children(v: &FactValue) -> impl Iterator<Item = &FactValue> {
    let list = if let Some(FactValue::List(items)) = v.field("emitterCells") {
        items.as_slice()
    } else {
        &[]
    };
    list.iter()
        .map(|item| item.field("arguments").unwrap_or(item))
        .filter(|item| {
            ["enabled", "isEnabled"]
                .iter()
                .all(|k| item.field(k) != Some(&FactValue::Bool(false)))
        })
}

fn appearance(v: &V, missing: &mut Vec<String>) -> Option<V> {
    if v.get("contents") == Some(&V::Null)
        || (v.get("contents").is_none()
            && v["emitterCells"].as_array().is_some_and(|a| !a.is_empty()))
    {
        return Some(json!({"width":0,"height":0}));
    }
    let picture = v["contents"].get("arguments").unwrap_or(&v["contents"]);
    let pixels = [picture["width"].as_f64()?, picture["height"].as_f64()?];
    let scale = v.get("contentsScale").map_or(Some(1.), V::as_f64)?;
    if pixels.iter().any(|n| *n <= 0.) || scale <= 0. {
        return None;
    }
    let mut look = json!({"width":pixels[0]/scale,"height":pixels[1]/scale});
    let mut options = v.clone();
    options["pixels"] = json!(pixels);
    let input = serde_json::from_value(json!([picture, options])).ok()?;
    if let Some(p) = particle_image(&input) {
        look["picture"] = json!(p)
    } else {
        missing.push("contents".into())
    }
    Some(look)
}

fn cell(input: &FactValue, layer: &V, missing: &mut Vec<String>) -> Option<V> {
    let fields = FIELDS.as_ref()?;
    let v = input.to_json();
    let mut out = appearance(&v, missing)?;
    let times = |key: &str, n| v[key].as_f64().unwrap_or(n) * layer[key].as_f64().unwrap_or(1.);
    let rate = times("birthRate", 0.);
    let lifetime = times("lifetime", 0.);
    if rate < 0. || lifetime < 0. {
        return None;
    }
    let color = if v["color"].is_null() {
        [255.; 4]
    } else {
        serde_json::from_value::<[f64; 4]>(v["color"].clone()).ok()?
    };
    out["rate"] = json!(rate);
    out["lifetime"] = json!(lifetime);
    out["speed"] = json!(times("velocity", 0.));
    out["spin"] = json!(degrees(times("spin", 0.)));
    out["scale"] = json!(times("scale", 1.));
    out["color"] = json!(color.map(|n| n / 255.));
    for k in keys(input) {
        if let Some((target, measure)) = fields.attributes.get(k) {
            let n = v[k].as_f64()?;
            if n != 0. {
                out[target] = json!(match measure {
                    Measure::Number => n,
                    Measure::Radians => degrees(n),
                    Measure::NegativeRadians => -degrees(n),
                });
            }
        } else if !fields.cell.contains(k)
            && !matches!(
                k.strip_suffix("Range").or_else(|| k.strip_suffix("Speed")),
                Some("red" | "green" | "blue" | "alpha")
            )
        {
            missing.push(k.into())
        }
    }
    for (suffix, name) in [("Range", "colorRange"), ("Speed", "colorSpeed")] {
        let values = channels(&v, suffix)?;
        if values != [0.; 4] {
            out[name] = json!(values)
        }
    }
    if children(input).next().is_some() {
        if times("velocity", 0.) == 0. && out.get("speedRange").is_none() {
            missing.push("emitterCells".into())
        }
        let factors = json!({"velocity":layer["velocity"],"lifetime":layer["lifetime"]});
        let nested = children(input)
            .map(|c| cell(c, &factors, missing))
            .collect::<Option<Vec<_>>>()?;
        out["cells"] = V::Array(nested)
    }
    Some(out)
}

pub fn convert(input: &FactValue, platform: &str) -> Option<V> {
    let fields = FIELDS.as_ref()?;
    let v = input.to_json();
    let pair = |key: &str| {
        if v[key].is_null() {
            Some([0., 0.])
        } else {
            serde_json::from_value::<[f64; 2]>(v[key].clone()).ok()
        }
    };
    let [x, y] = pair("emitterPosition")?;
    let [w, h] = pair("emitterSize")?;
    let z = v.get("emitterZPosition").map_or(Some(0.), V::as_f64)?;
    let d = v.get("emitterDepth").map_or(Some(0.), V::as_f64)?;
    let mut sys = match v["emitterShape"].as_str().unwrap_or("point") {
        "point" => json!({"shape":"point"}),
        "line" => json!({"shape":"line","width":w}),
        "rectangle" => json!({"shape":"rectangle","width":w,"height":h}),
        "cuboid" => json!({"shape":"box","width":w,"height":h,"depth":d}),
        "circle" => json!({"shape":"ellipse","width":2.*w,"height":2.*w}),
        "sphere" => json!({"shape":"ball","width":2.*w,"height":2.*w,"depth":2.*w}),
        _ => return None,
    };
    sys["x"] = json!(x);
    sys["y"] = json!(y);
    if z != 0. {
        sys["z"] = json!(z)
    }
    let mode = fields
        .modes
        .get(v["emitterMode"].as_str().unwrap_or("volume"))?;
    let order = fields
        .orders
        .get(v["renderMode"].as_str().unwrap_or("unordered"))?;
    sys.as_object_mut()?.extend(mode.clone());
    sys.as_object_mut()?.extend(order.clone());
    if v["preservesDepth"] == true {
        sys["facesViewer"] = json!(true)
    }
    sys["seed"] = v.get("seed").cloned().unwrap_or(json!(0));
    let mut missing = vec![];
    sys["cells"] = V::Array(
        children(input)
            .map(|c| cell(c, &v, &mut missing))
            .collect::<Option<_>>()?,
    );
    for k in keys(input) {
        if !fields.layer.contains(k) {
            missing.push(k.into())
        }
    }
    if platform == "macos" && v["yAxis"] != "down" {
        missing.push("yAxis".into())
    }
    let mut seen = BTreeSet::new();
    missing.retain(|s| seen.insert(s.clone()));
    Some(json!({"particles":sys,"unresolved":missing}))
}

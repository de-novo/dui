//! Illumination and surface material properties in the model's lighting grammar.
use super::{
    bytes, hex, keyword,
    properties::{amount, number, plain, quoted},
    tidy,
};
use crate::{foundation::number::js_text, inputs::table};
use serde_json::{Value as V, json};

fn text(v: &V) -> Option<String> {
    Some(js_text(number(v)?))
}

fn color(v: &V) -> Option<String> {
    Some(hex(bytes(plain(v))?))
}

pub(crate) fn angles(v: &V) -> Option<V> {
    let mut out = v.clone();
    let Some(plane) = v.get("planeAngleDegrees") else {
        return Some(out);
    };
    let radians = |n| n * std::f64::consts::PI / 180.;
    let up = number(&v["elevationDegrees"])?;
    let (y, x) = radians(number(plane)?).sin_cos();
    let (rise, across) = radians(up).sin_cos();
    if v["type"] == "distant" {
        out["directionX"] = json!(tidy(across * x));
        out["directionY"] = json!(tidy(across * y));
        out["directionZ"] = json!(tidy(rise));
    } else {
        if up <= 0. || up > 90. {
            return None;
        }
        let reach = number(&v["elevation"])? * across / rise;
        out["targetOffset"] = json!({"x":tidy(-reach*x),"y":tidy(-reach*y)});
    }
    Some(out)
}

fn light(input: &V) -> Option<String> {
    let v = angles(input)?;
    let mut name = v["type"].as_str()?.to_owned();
    if name == "distant" {
        for key in ["directionX", "directionY", "directionZ"] {
            name.push(' ');
            name.push_str(&text(&v[key])?);
        }
    }
    let mut out = format!(
        "{name} color {} intensity {}",
        color(&v["color"])?,
        text(&v["intensity"])?
    );
    match v["type"].as_str()? {
        "distant" => return Some(out),
        "point" | "spot" => {}
        _ => return None,
    }
    let p = &v["position"];
    let space = match p["space"].as_str() {
        Some(s @ ("local" | "global")) => s.to_owned(),
        _ => format!("#{}", p["anchor"].as_str()?),
    };
    let coord = |key| amount(&p["offset"], key, 0.).map(js_text);
    out.push_str(&format!(
        " at {space} {} {} {} falloff {}",
        coord("x")?,
        coord("y")?,
        text(&v["elevation"])?,
        text(&v["falloffRadius"])?
    ));
    if v["type"] == "spot" {
        let target = &v["targetOffset"];
        out.push_str(&format!(
            " to {} {} cone {} penumbra {}",
            text(&target["x"])?,
            text(&target["y"])?,
            text(&v["coneAngleDegrees"])?,
            text(&v["penumbra"])?
        ));
    }
    Some(out)
}

pub(crate) fn material(mut v: &V) -> Option<V> {
    let mut out = serde_json::Map::new();
    loop {
        for (k, n) in v.as_object()? {
            if k != "base" {
                out.entry(k).or_insert_with(|| n.clone());
            }
        }
        let Some(base) = v.get("base").filter(|b| !b.is_null()) else {
            break;
        };
        v = base;
    }
    Some(V::Object(out))
}

fn reflection(v: &V) -> Option<Vec<String>> {
    let flat = material(v)?;
    let mut parts = vec![];
    let enabled = |key: &str| flat.get(key).filter(|v| !v.is_null() && *v != false);
    if let Some(d) = enabled("diffuse") {
        parts.push(format!("diffuse {}", color(d.get("color").unwrap_or(d))?));
    }
    if let Some(s) = enabled("specular") {
        parts.push(format!(
            "specular {} {}",
            color(&s["color"])?,
            text(&s["shininess"])?
        ));
    }
    if let Some(f) = enabled("fresnel") {
        parts.push(format!(
            "fresnel {} {}",
            text(&f["reflectivity"])?,
            js_text(amount(f, "intensity", 1.)?)
        ));
    }
    Some(parts)
}

pub(super) fn read(kind: &str, v: &V) -> Option<V> {
    let items = match kind {
        "lightBlend" => {
            return Some(keyword(
                table()?["blends"][v.as_str()?].as_str()?.to_owned(),
            ));
        }
        "surfaceRelief" => {
            let relief = plain(&v["relief"]).as_str()?;
            if !matches!(relief, "flat" | "convex" | "concave") {
                return None;
            }
            return quoted(&format!(
                "{relief} {} {}",
                js_text(amount(v, "thickness", 0.)?),
                js_text(amount(v, "bevelWidth", 0.)?)
            ));
        }
        "surfaceReflection" => reflection(v)?,
        "surfaceLights" => v
            .as_array()?
            .iter()
            .map(light)
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    if items.is_empty() {
        return Some(keyword("none".into()));
    }
    quoted(&items.join(", "))
}

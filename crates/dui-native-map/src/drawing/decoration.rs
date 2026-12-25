//! Flutter decoration images, with optional tint and gradient in paint order.
use super::{gradient, only};
use crate::foundation::number::six_decimals as short;
use serde_json::{Value as V, json};

pub fn matrix(input: &V) -> Option<V> {
    let mut values: [f64; 20] = serde_json::from_value(input.clone()).ok()?;
    for (i, v) in values.iter_mut().enumerate() {
        *v = short(if i % 5 == 4 { *v / 255. } else { *v })
    }
    Some(json!({"kind":"colorMatrix","values":values}))
}

fn tint(v: &V) -> Option<V> {
    if only(v, &["matrix"]) {
        return matrix(&v["matrix"]);
    }
    if !only(v, &["color", "blendMode"]) {
        return None;
    }
    let [red, green, blue, alpha] = serde_json::from_value::<[u8; 4]>(v["color"].clone())
        .ok()?
        .map(|n| f64::from(n) / 255.);
    let c = [red, green, blue];
    let (zero, one) = ([0.; 3], [1.; 3]);
    let (gain, bias, opacity) = match v["blendMode"].as_str()? {
        "clear" => (zero, zero, [0., 0.]),
        "src" => (zero, c, [0., alpha]),
        "dst" => (one, zero, [1., 0.]),
        "srcIn" => (zero, c, [alpha, 0.]),
        "dstIn" => (one, zero, [alpha, 0.]),
        "srcOut" => (zero, c, [-alpha, alpha]),
        "dstOut" => (one, zero, [1. - alpha, 0.]),
        "srcATop" => ([1. - alpha; 3], c.map(|n| n * alpha), [1., 0.]),
        "modulate" => (c, zero, [alpha, 0.]),
        _ => return None,
    };
    let mut values = [0.; 20];
    for i in 0..3 {
        values[i * 6] = short(gain[i]);
        values[i * 5 + 4] = short(bias[i]);
    }
    values[18..].copy_from_slice(&opacity.map(short));
    Some(json!({"kind":"colorMatrix","values":values}))
}

fn position(v: &V, direction: &V) -> Option<V> {
    if !only(v, &["x", "y", "start"]) {
        return None;
    }
    let x = match (v.get("x"), v.get("start")) {
        (Some(x), None) => x.as_f64()?,
        (None, Some(start)) => {
            let n = start.as_f64()?;
            if n != 0. && direction != "ltr" && direction != "rtl" {
                return None;
            }
            if direction == "rtl" { -n } else { n }
        }
        _ => return None,
    };
    let axis = |n: f64| json!({"alignment":short((n+1.)/2.)});
    Some(json!({"x":axis(x),"y":axis(v["y"].as_f64()?)}))
}

fn picture(v: &V, direction: &V) -> Option<V> {
    let image = &v["image"];
    let path = image["path"].as_str()?;
    if !only(image, &["path", "scale"])
        || path.is_empty()
        || path.starts_with('/')
        || path.split('/').any(|s| s == "..")
    {
        return None;
    }
    let resolution = v["scale"].as_f64().unwrap_or(1.) * image["scale"].as_f64().unwrap_or(1.);
    if resolution <= 0. {
        return None;
    }
    let percent = json!({"value":100,"unit":"percent"});
    let size = match v["fit"].as_str().unwrap_or("scaleDown") {
        k @ ("contain" | "cover" | "scaleDown") => json!({"kind":k}),
        "none" => json!({"kind":"auto"}),
        "fill" => json!({"kind":"explicit","width":percent,"height":percent}),
        "fitWidth" => json!({"kind":"explicit","width":percent}),
        "fitHeight" => json!({"kind":"explicit","height":percent}),
        _ => return None,
    };
    let (x, y) = match v["repeat"].as_str().unwrap_or("noRepeat") {
        "noRepeat" => ("noRepeat", "noRepeat"),
        "repeat" => ("repeat", "repeat"),
        "repeatX" => ("repeat", "noRepeat"),
        "repeatY" => ("noRepeat", "repeat"),
        _ => return None,
    };
    let alignment = v
        .get("alignment")
        .cloned()
        .unwrap_or_else(|| json!({"x":0,"y":0}));
    let mut layer = json!({"paint":{"kind":"image","reference":{"kind":"project","path":path}},"size":size,"position":position(&alignment,direction)?,"repeat":{"x":x,"y":y}});
    if resolution != 1. {
        layer["resolution"] = json!(short(resolution))
    }
    let mut filters = vec![];
    let alpha = v.get("opacity").map_or(Some(1.), V::as_f64)?.clamp(0., 1.);
    if alpha < 1. {
        filters.push(json!({"kind":"opacity","amount":alpha}))
    }
    if !v["colorFilter"].is_null() {
        filters.push(tint(&v["colorFilter"])?)
    }
    if v.get("invertColors").map_or(Some(false), V::as_bool)? {
        filters.push(
            json!({"kind":"colorMatrix","values":[-1,0,0,1,0,0,-1,0,1,0,0,0,-1,1,0,1,1,1,1,0]}),
        )
    }
    if !filters.is_empty() {
        layer["filter"] = V::Array(filters)
    }
    Some(layer)
}

pub fn fill(v: &V, direction: &V) -> Option<V> {
    let mut layers = vec![];
    if let Some(g) = v.get("gradient") {
        let fill = gradient::aligned(g)?;
        if v.as_object()?.len() == 1 {
            return Some(fill);
        }
        layers.extend_from_slice(fill["layers"].as_array()?);
    }
    layers.push(picture(v, direction)?);
    Some(json!({"kind":"fillLayers","layers":layers}))
}

//! Tint and place a resolved foreground. The Android area supplies
//! drawable and brush paints, so this area never imports their readers.
use super::{gradient, only};
use serde_json::{Value as V, json};

fn tint(color: &str, overlay: [f64; 4], mode: &str) -> Option<String> {
    let hex = color.strip_prefix('#')?;
    let bytes = u32::from_str_radix(hex, 16).ok()?;
    let rgba = if hex.len() == 6 {
        bytes << 8 | 255
    } else {
        bytes
    };
    let dest = rgba.to_be_bytes().map(|n| f64::from(n) / 255.);
    let (sa, da) = (overlay[3], dest[3]);
    let blend = |s: f64, d: f64| match mode {
        "src_in" => Some((s * da, sa * da)),
        "src_atop" => Some((s * da + d * (1. - sa), da)),
        "src_over" => Some((s + d * (1. - sa), sa + da * (1. - sa))),
        "multiply" => Some((s * d, sa * da)),
        "screen" => Some((s + d - s * d, sa + da - sa * da)),
        "add" => Some(((s + d).min(1.), (sa + da).min(1.))),
        _ => None,
    };
    let byte = |n: f64| (n.clamp(0., 1.) * 255.).round() as u8;
    let alpha = blend(0., 0.)?.1;
    let mut result = [0; 4];
    result[3] = byte(alpha);
    if alpha > 0. {
        for i in 0..3 {
            result[i] = byte(blend(overlay[i] * sa, dest[i] * da)?.0 / alpha)
        }
    }
    Some(format!("#{:08x}", u32::from_be_bytes(result)))
}

fn recolor(layer: &mut V, ink: &V, mode: &str) -> Option<()> {
    let c = serde_json::from_value::<[u8; 4]>(ink.clone())
        .ok()?
        .map(|n| f64::from(n) / 255.);
    let paint = &mut layer["paint"];
    let change = |item: &mut V| {
        item["color"] = V::String(tint(item["color"].as_str()?, c, mode)?);
        Some(())
    };
    if paint["kind"] == "solid" {
        return change(paint);
    }
    if mode != "src_in" {
        return None;
    }
    for stop in paint["stops"].as_array_mut()? {
        change(stop)?
    }
    Some(())
}

fn gravity(words: &str, dir: &V) -> Option<[Option<f64>; 2]> {
    let mut align = [Some(0.5); 2];
    let mut assigned = [false; 2];
    for word in words.split('|') {
        let (axis, value) = match word {
            "fill" => {
                align = [None; 2];
                assigned = [true; 2];
                continue;
            }
            "center" | "center_vertical" | "center_horizontal" => continue,
            "fill_horizontal" => (0, None),
            "fill_vertical" => (1, None),
            "left" => (0, Some(0.)),
            "right" => (0, Some(1.)),
            "top" => (1, Some(0.)),
            "bottom" => (1, Some(1.)),
            "start" | "end" => {
                if assigned[0] {
                    continue;
                }
                if dir != "rtl" && dir != "ltr" {
                    return None;
                }
                (
                    0,
                    Some(if (dir == "rtl") == (word == "start") {
                        1.
                    } else {
                        0.
                    }),
                )
            }
            _ => return None,
        };
        if !assigned[axis] || value.is_none() {
            align[axis] = value;
            assigned[axis] = true
        }
    }
    Some(align)
}

pub fn android(v: &V, dir: &V) -> Option<V> {
    let mut value = v.get("drawable")?.clone();
    if value["kind"] == "keyword" {
        return Some(value);
    }
    let layers = value["layers"].as_array_mut()?;
    if !v["tint"].is_null() {
        for layer in &mut *layers {
            recolor(layer, &v["tint"], v["mode"].as_str().unwrap_or("src_in"))?;
        }
    }
    let [x, y] = gravity(v["gravity"].as_str().unwrap_or("fill"), dir)?;
    if x.is_none() && y.is_none() {
        return Some(value);
    }
    if layers.iter().any(|layer| layer["paint"]["kind"] != "image") {
        return Some(none());
    }
    let mut size = if x.is_some() && y.is_some() {
        json!({"kind":"auto"})
    } else {
        json!({"kind":"explicit"})
    };
    let percent = json!({"unit":"percent","value":100});
    if x.is_none() {
        size["width"] = percent.clone()
    }
    if y.is_none() {
        size["height"] = percent
    }
    for layer in layers {
        if !layer["position"].is_null() {
            return None;
        }
        layer["size"] = size.clone();
        layer["position"] = json!({"x":{"alignment":x.unwrap_or_default()},"y":{"alignment":y.unwrap_or_default()}});
        layer["repeat"] = json!({"x":"noRepeat","y":"noRepeat"});
    }
    Some(value)
}

fn none() -> V {
    json!({"kind":"keyword","value":"none"})
}

pub fn solid(v: &V) -> Option<V> {
    if v.is_null() {
        return Some(none());
    }
    let bytes = serde_json::from_value::<[u8; 4]>(v.clone()).ok()?;
    let color = format!("#{:08x}", u32::from_be_bytes(bytes));
    Some(json!({"kind":"fillLayers","layers":[{"paint":{"kind":"solid","color":color}}]}))
}

pub fn flutter(v: &V) -> Option<V> {
    if v.is_null() {
        return Some(none());
    }
    if !only(v, &["color", "gradient"]) {
        return None;
    }
    let g = &v["gradient"]["value"];
    if g.is_null() {
        solid(&v["color"]["value"])
    } else {
        gradient::aligned(g)
    }
}

//! Native transform lists run outside-in. Object transforms instead
//! apply in declaration order, with the pivot local to each object.
use super::shapes::{length, list, numbers, only};
use crate::foundation::number::six_decimals;
use serde_json::{Value as V, json};
use std::f64::consts::PI;

pub fn angle(v: &V) -> Option<f64> {
    only(v, &["value", "unit"])?;
    let n = v["value"].as_f64()?;
    match v["unit"].as_str()? {
        "deg" => Some(n),
        "rad" => Some(six_decimals(n * 180. / PI)),
        _ => None,
    }
}

fn matrix(v: &V) -> Option<V> {
    let items = v.as_array()?;
    if !items.iter().all(V::is_number) {
        return None;
    }
    match items.as_slice() {
        [a, b, c, d, e, f] => Some(json!({"matrix":{"a":a,"b":b,"c":c,"d":d,"e":e,"f":f}})),
        _ if items.len() == 16 => Some(json!({"matrix3d":items})),
        _ => None,
    }
}

fn operation(item: &V) -> Option<V> {
    let o = item.as_object()?;
    if o.len() != 1 {
        return None;
    }
    let (k, v) = o.iter().next()?;
    let one = |key: &str, axis: &str| operation(&json!({key:{axis:v}}));
    let coords = ["x", "y", "z"];
    Some(match k.as_str() {
        "translateX" | "translateY" | "scaleX" | "scaleY" | "skewX" | "skewY" => {
            let (name, axis) = k.split_at(k.len() - 1);
            return one(name, &axis.to_lowercase());
        }
        "translate" => {
            only(v, &coords)?;
            let zero = json!({"unit":"px","value":0});
            let mut result = json!({});
            for key in coords {
                if let Some(value) = v.get(key).filter(|n| key == "z" || !n.is_null()) {
                    result[key] = length(value, true, key != "z")?
                } else if key != "z" {
                    result[key] = zero.clone()
                }
            }
            json!({"translate":result})
        }
        "scale" if v.is_number() => json!({"scale":{"x":v,"y":v}}),
        "scale" => {
            only(v, &coords)?;
            let mut scale = json!({"x":1,"y":1});
            for (key, value) in v.as_object()? {
                scale[key] = json!(value.as_f64()?)
            }
            json!({"scale":scale})
        }
        "rotate" | "rotateZ" => json!({"rotate":{"degrees":angle(v)?}}),
        "rotateX" | "rotateY" => {
            json!({"rotate3d":{"x":u8::from(k=="rotateX"),"y":u8::from(k=="rotateY"),"z":0,"degrees":angle(v)?}})
        }
        "rotate3d" => {
            only(v, &["x", "y", "z", "angle"])?;
            json!({"rotate3d":{"x":v["x"].as_f64()?,"y":v["y"].as_f64()?,"z":v["z"].as_f64()?,"degrees":angle(&v["angle"])?}})
        }
        "skew" => {
            only(v, &["x", "y"])?;
            json!({"skew":{"x":v.get("x").map_or(Some(0.),angle)?,"y":v.get("y").map_or(Some(0.),angle)?}})
        }
        "perspective" => {
            let d = length(v, false, false)?;
            if d["value"].as_f64()? <= 0. {
                return None;
            }
            json!({"perspective":{"distance":d}})
        }
        "matrix" => matrix(v)?,
        _ => return None,
    })
}

fn shift(x: f64, y: f64) -> V {
    // Negating a pivot can produce -0 on its stationary axis. That sign
    // must not change the model when it crosses the WASM boundary.
    let [x, y] = [x, y].map(|n| if n == 0. { 0. } else { n });
    json!({"translate":{"x":{"value":x,"unit":"dp"},"y":{"value":y,"unit":"dp"}}})
}

fn pivot([x, y]: [f64; 2], mut ops: Vec<V>) -> Vec<V> {
    if x != 0. || y != 0. {
        ops.insert(0, shift(-x, -y));
        ops.push(shift(x, y));
    }
    ops
}

// QML matrix4x4 names the row first. Model matrix3d stores columns.
// https://doc.qt.io/qt-6/qml-qtquick-matrix4x4.html
fn qt_matrix(v: &V) -> Option<V> {
    only(v, &["matrix"])?;
    let fields = v["matrix"].as_object()?;
    if fields.len() != 16 {
        return None;
    }
    let mut values = Vec::with_capacity(16);
    for column in 1..=4 {
        for row in 1..=4 {
            values.push(fields.get(&format!("m{row}{column}"))?.clone());
        }
    }
    matrix(&V::Array(values))
}

fn qt(kind: &str, mut v: V) -> Option<Vec<V>> {
    if kind == "Matrix4x4" {
        return Some(vec![qt_matrix(&v)?]);
    }
    if kind == "Translate" {
        let [x, y] = numbers(&v, ["x", "y"], &[])?;
        return Some(vec![shift(x, y)]);
    }
    let fields = v.as_object_mut()?;
    let origin = fields.remove("origin").unwrap_or_else(|| json!({}));
    let center = numbers(&origin, ["x", "y"], &[])?;
    let op = match kind {
        "Rotation" => {
            let axis = fields.remove("axis").unwrap_or_else(|| json!({"z":1}));
            let [x, y, z] = numbers(&axis, ["x", "y", "z"], &[])?;
            if x != 0. || y != 0. || z == 0. {
                return None;
            }
            let [a] = numbers(&v, ["angle"], &[])?;
            json!({"rotate":{"degrees":a*z.signum()}})
        }
        "Scale" => {
            let [x, y] = numbers(&v, ["xScale", "yScale"], &["xScale", "yScale"])?;
            json!({"scale":{"x":x,"y":y}})
        }
        _ => return None,
    };
    Some(pivot(center, vec![op]))
}

fn xaml(kind: &str, mut v: V) -> Option<Vec<V>> {
    let names: &[(&str, &str)] = match kind {
        "TranslateTransform" => &[("X", "TranslateX"), ("Y", "TranslateY")],
        "RotateTransform" => &[("Angle", "Rotation")],
        "SkewTransform" => &[("AngleX", "SkewX"), ("AngleY", "SkewY")],
        "ScaleTransform" | "CompositeTransform" => &[],
        "TransformGroup" => {
            only(&v, &["Children"])?;
            return chain(list(&v["Children"], 64)?, "xaml");
        }
        "MatrixTransform" => {
            let keys = ["M11", "M12", "M21", "M22", "OffsetX", "OffsetY"];
            let fields = if let Some(inner) = v.get("Matrix") {
                only(&v, &["Matrix"])?;
                if keys.iter().any(|key| !inner[*key].is_number()) {
                    return None;
                }
                inner
            } else {
                &v
            };
            let n = numbers(fields, keys, &["M11", "M22"])?;
            return Some(vec![matrix(&json!(n))?]);
        }
        _ => return None,
    };
    for &(old, new) in names {
        if let Some(value) = v.as_object_mut()?.remove(old) {
            v[new] = value
        }
    }
    let [cx, cy, sx, sy, kx, ky, angle, tx, ty] = numbers(
        &v,
        [
            "CenterX",
            "CenterY",
            "ScaleX",
            "ScaleY",
            "SkewX",
            "SkewY",
            "Rotation",
            "TranslateX",
            "TranslateY",
        ],
        &["ScaleX", "ScaleY"],
    )?;
    let mut ops = vec![];
    if sx != 1. || sy != 1. {
        ops.push(json!({"scale":{"x":sx,"y":sy}}))
    }
    if kx != 0. || ky != 0. {
        ops.push(json!({"skew":{"x":kx,"y":ky}}))
    }
    if angle != 0. {
        ops.push(json!({"rotate":{"degrees":angle}}))
    }
    if !ops.is_empty() {
        ops = pivot([cx, cy], ops)
    }
    if tx != 0. || ty != 0. {
        ops.push(shift(tx, ty))
    }
    Some(ops)
}

fn chain(items: &[V], sdk: &str) -> Option<Vec<V>> {
    let mut out = vec![];
    for item in items {
        let mut v = item.clone();
        let name = v.as_object_mut()?.remove("type")?;
        out.extend(match sdk {
            "qt" => qt(name.as_str()?, v)?,
            "xaml" => xaml(name.as_str()?, v)?,
            _ => return None,
        });
    }
    Some(out)
}

pub fn read(kind: &str, v: &V, o: &V) -> Option<V> {
    let mut ops = match kind {
        "matrix" => vec![matrix(v)?],
        "objectTransforms" => chain(
            if v.is_array() {
                list(v, 64)?
            } else {
                std::slice::from_ref(v)
            },
            o["sdk"].as_str()?,
        )?,
        "translateFraction" => {
            let percent = |a: &V| {
                if a.get("unit").is_some() {
                    None
                } else {
                    Some(json!({"value":six_decimals(a["value"].as_f64()?*100.),"unit":"percent"}))
                }
            };
            vec![json!({"translate":{"x":percent(&v["x"])?,"y":percent(&v["y"])?}})]
        }
        _ => list(v, 64)?
            .iter()
            .rev()
            .map(operation)
            .collect::<Option<Vec<_>>>()?,
    };
    if ops.is_empty() {
        ops.push(operation(&json!({"translate":{}}))?)
    }
    Some(json!({"kind":"transforms","operations":ops}))
}

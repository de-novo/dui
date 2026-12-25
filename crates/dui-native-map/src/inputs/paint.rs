use super::shapes::{hex, keyword, length, list, only};
use super::transforms::angle;
use crate::foundation::number::{four_decimals as round, js_text};
use serde_json::{Value as V, json};

fn shadow(v: &V, o: &V) -> Option<String> {
    only(v, &["x", "y", "blur", "spread", "color", "inset"])?;
    let radius = v.get("blur").map_or(Some(0.), V::as_f64)?;
    let spread = v.get("spread").map_or(Some(0.), V::as_f64)?;
    if radius < 0. || o["spread"] == false && spread != 0. {
        return None;
    }
    let blur = match o["blur"].as_str() {
        Some("sigma") => 2. * radius,
        Some("flutter") if radius > 0. => 2. * (radius * 0.57735 + 0.5),
        _ => radius,
    };
    let inset = if v.get("inset").map_or(Some(false), V::as_bool)? {
        "inset "
    } else {
        ""
    };
    let dims = [v["x"].as_f64()?, v["y"].as_f64()?, blur, spread]
        .map(|x| format!("{}px", js_text(round(x))));
    Some(format!("{inset}{} {}", dims.join(" "), hex(&v["color"])?))
}

fn filter(v: &V) -> Option<V> {
    let map = v.as_object()?;
    if map.len() != 1 {
        return None;
    }
    let (k, a) = map.iter().next()?;
    Some(match k.as_str() {
        "brightness" | "contrast" | "grayscale" | "invert" | "opacity" | "saturate" | "sepia"
            if a.as_f64()? >= 0. =>
        {
            json!({"kind":k,"amount":a})
        }
        "hueRotate" => json!({"kind":k,"degrees":angle(a)?}),
        "blur" => json!({"kind":k,"radius":length(a,false,false)?}),
        "dropShadow" => {
            only(a, &["x", "y", "blur", "color"])?;
            let blur = length(
                a.get("blur")
                    .filter(|v| !v.is_null())
                    .unwrap_or(&json!({"value":0})),
                false,
                false,
            )?;
            let mut result = json!({"kind":k,"x":length(&a["x"],true,false)?,"y":length(&a["y"],true,false)?,"blur":blur});
            if let Some(color) = a.get("color") {
                result["color"] = json!(hex(color)?)
            }
            result
        }
        _ => return None,
    })
}

// Match the 4 × 5 color matrix against the supported CSS filter families.
fn matrix(v: &V) -> Option<V> {
    let m: [f64; 20] = serde_json::from_value(v.clone()).ok()?;
    let (k, offset, alpha) = (m[0], m[4], m[18]);
    let luma = [0.2126, 0.7152, 0.0722];
    let fits = |gain: f64, bias: f64, opacity: f64, saturation: bool| {
        let mut expected = [0.; 20];
        for y in 0..3 {
            expected[y * 6] = gain;
            expected[y * 5 + 4] = bias;
            if saturation {
                for x in 0..3 {
                    expected[y * 5 + x] += luma[x] * (1. - gain)
                }
            }
        }
        expected[18] = opacity;
        m.iter().zip(expected).all(|(n, e)| (*n - e).abs() <= 0.002)
    };
    let (kind, amount) = if alpha >= 0. && fits(1., 0., alpha, false) {
        ("opacity", alpha)
    } else if k >= 0. && fits(k, 0., 1., false) {
        ("brightness", k)
    } else if k != 1. && (offset - 127.5 * (1. - k)).abs() <= 0.3 && fits(k, offset, 1., false) {
        if k < -1. {
            return None;
        }
        if k < 0. {
            ("invert", (1. - k) / 2.)
        } else {
            ("contrast", k)
        }
    } else {
        let s = (k - luma[0]) / (1. - luma[0]);
        if s < -0.002 || !fits(s, 0., 1., true) {
            return None;
        }
        ("saturate", s.max(0.))
    };
    Some(json!({"kind":kind,"amount":round(amount)}))
}

fn image_filter(v: &V) -> Option<V> {
    if only(v, &["matrix"]).is_some() {
        return matrix(&v["matrix"]);
    }
    only(v, &["sigmaX", "sigmaY", "tileMode"])?;
    let sigma = |key: &str| v.get(key).map_or(Some(0.), V::as_f64);
    let x = sigma("sigmaX")?;
    if x != sigma("sigmaY")? || x < 0. || !v["tileMode"].is_null() && v["tileMode"] != "decal" {
        return None;
    }
    Some(json!({"kind":"blur","radius":{"value":x,"unit":"dp"}}))
}

fn stop(s: &V) -> Option<V> {
    only(s, &["color", "position"])?;
    let mut result = json!({"color":hex(&s["color"])?});
    if let Some(t) = s.get("position") {
        result["start"] = json!({"value":t.as_f64()?*100.,"unit":"percent"})
    }
    Some(result)
}

pub(super) fn fill(v: &V) -> Option<V> {
    if only(v, &["color"]).is_some() {
        return Some(json!({"kind":"solid","color":hex(&v["color"])?}));
    }
    let stops = list(&v["stops"], 256)?
        .iter()
        .map(stop)
        .collect::<Option<Vec<_>>>()?;
    if stops.len() < 2 {
        return None;
    }
    if only(v, &["angle", "stops", "space"]).is_some() {
        let mut gradient =
            json!({"kind":"linearGradient","angle":v["angle"].as_f64()?,"stops":stops});
        if let Some(space) = v.get("space") {
            if space != "srgb" && space != "oklab" {
                return None;
            }
            gradient["interpolation"] = json!({"space":space})
        }
        return Some(gradient);
    }
    only(v, &["radial", "stops"])?;
    let radial = &v["radial"];
    only(radial, &["shape", "extent", "x", "y"])?;
    if !matches!(radial["shape"].as_str()?, "circle" | "ellipse")
        || !matches!(
            radial["extent"].as_str()?,
            "closestSide" | "farthestSide" | "closestCorner" | "farthestCorner"
        )
    {
        return None;
    }
    let center =
        json!({"x":{"alignment":radial["x"].as_f64()?},"y":{"alignment":radial["y"].as_f64()?}});
    Some(
        json!({"kind":"radialGradient","shape":radial["shape"],"extent":radial["extent"],"center":center,"stops":stops}),
    )
}

pub fn read(kind: &str, v: &V, o: &V) -> Option<V> {
    if kind == "boxShadows" {
        let mut names = list(v, 32)?
            .iter()
            .map(|v| shadow(v, o))
            .collect::<Option<Vec<_>>>()?;
        if o["order"] == "paint" {
            names.reverse()
        }
        return Some(keyword(if names.is_empty() {
            "none".into()
        } else {
            names.join(", ")
        }));
    }
    let items = if kind == "fill" || kind == "flutterFilter" && !v.is_array() {
        std::slice::from_ref(v)
    } else {
        list(v, 64)?
    };
    if matches!(kind, "fill" | "fills") {
        let layers = items
            .iter()
            .map(|v| Some(json!({"paint":fill(v)?})))
            .collect::<Option<Vec<_>>>()?;
        return Some(json!({"kind":"fillLayers","layers":layers}));
    }
    let convert = if kind == "filters" {
        filter
    } else {
        image_filter
    };
    let operations = items.iter().map(convert).collect::<Option<Vec<_>>>()?;
    Some(json!({"kind":"filters","operations":operations}))
}

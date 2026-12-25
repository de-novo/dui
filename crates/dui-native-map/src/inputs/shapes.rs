//! Structured property values. A bad member leaves the whole write unresolved.
use super::{F, paint, transforms};
use crate::foundation::number::{js_text, six_decimals};
use serde_json::{Value as V, json};

pub fn only(v: &V, keys: &[&str]) -> Option<()> {
    v.as_object()?
        .keys()
        .all(|k| keys.contains(&k.as_str()))
        .then_some(())
}

pub fn list(v: &V, max: usize) -> Option<&[V]> {
    v.as_array().filter(|a| a.len() <= max).map(Vec::as_slice)
}

pub fn numbers<const N: usize>(v: &V, keys: [&str; N], ones: &[&str]) -> Option<[f64; N]> {
    only(v, &keys)?;
    let mut result = [0.; N];
    for (n, key) in result.iter_mut().zip(keys) {
        *n = if v[key].is_null() {
            f64::from(u8::from(ones.contains(&key)))
        } else {
            v[key].as_f64()?
        };
    }
    Some(result)
}

pub fn keyword(value: String) -> V {
    json!({"kind":"keyword","value":value})
}

pub(super) fn bytes(v: &V) -> Option<[u8; 4]> {
    crate::foundation::color::rgba_bytes(v.as_array()?, V::as_f64)
}

pub fn hex(v: &V) -> Option<String> {
    Some(crate::foundation::color::hex(bytes(v)?))
}

pub fn length(v: &V, signed: bool, percent: bool) -> Option<V> {
    only(v, &["value", "unit"])?;
    let n = v["value"].as_f64()?;
    if !signed && n < 0. {
        return None;
    }
    if !v.as_object()?.contains_key("unit") && n == 0. {
        return Some(json!({"unit":"px","value":0}));
    }
    let unit = v["unit"].as_str()?;
    (matches!(unit, "dp" | "px" | "rem" | "em") || percent && unit == "percent").then(|| v.clone())
}

pub(super) fn settings(kind: &str, v: &F) -> Option<V> {
    if !v.is_object() {
        return None;
    }
    let mut items = vec![];
    for (tag, n) in v.pairs() {
        if tag.len() != 4 || !tag.bytes().all(|b| (32..=126).contains(&b)) {
            return None;
        }
        if kind == "fontAxes" {
            items.push(json!({"tag":tag,"value":n.number()?,"origin":"explicit"}))
        } else {
            let n = if let F::Bool(b) = n {
                f64::from(u8::from(*b))
            } else {
                n.number()?
            };
            if n < 0. || n.fract() != 0. {
                return None;
            }
            items.push(json!({"tag":tag,"value":n as u64}))
        }
    }
    Some(if items.is_empty() {
        keyword("normal".into())
    } else if kind == "fontAxes" {
        json!({"kind":"fontVariationAxes","axes":items})
    } else {
        json!({"kind":"fontFeatures","settings":items})
    })
}

fn families(v: &V, first: Option<&V>) -> Option<V> {
    let mut names = vec![];
    for item in first.into_iter().chain(v.as_array()?) {
        let s = item.as_str()?;
        if s.chars().next()?.is_whitespace()
            || s.chars().any(|c| c.is_control() || matches!(c, '"' | '\\'))
        {
            return None;
        }
        let plain = s
            .chars()
            .enumerate()
            .all(|(i, c)| c.is_alphabetic() || i > 0 && c.is_numeric() || matches!(c, '_' | '-'));
        names.push(if plain {
            s.to_owned()
        } else {
            format!("\"{s}\"")
        })
    }
    (1..=64)
        .contains(&names.len())
        .then(|| keyword(names.join(", ")))
}

fn tracks(kind: &str, v: &V, unit: &V, o: &V) -> Option<V> {
    let flexible = |fr: &V| json!({"min":{"value":0,"unit":"px"},"max":{"fr":fr}});
    let mut tracks = vec![];
    if kind == "equalTracks" {
        let n = v.as_u64()?;
        if !(1..=1000).contains(&n) {
            return None;
        }
        tracks.resize(n as usize, flexible(&json!(1)))
    } else {
        let single = if unit.is_null() {
            v.clone()
        } else {
            json!({"value":v,"unit":unit})
        };
        let items = if kind == "track" {
            std::slice::from_ref(&single)
        } else {
            list(v, 1000)?
        };
        for item in items {
            tracks.push(
                if matches!(item.as_str(), Some("auto" | "min-content" | "max-content")) {
                    item.clone()
                } else if only(item, &["fr"]).is_some() {
                    if item["fr"].as_f64()? < 0. {
                        return None;
                    }
                    if o["flexMinimum"] == 0 {
                        flexible(&item["fr"])
                    } else {
                        item.clone()
                    }
                } else {
                    length(item, false, true)?
                },
            )
        }
    }
    (!tracks.is_empty()).then(|| json!({"kind":"tracks","tracks":tracks}))
}

fn edge(kind: &str, v: &V, o: &V) -> Option<V> {
    let w = length(&v["width"], false, false)?;
    let n = w["value"].as_f64()?;
    if kind == "strokeOffset" {
        only(&v["align"], &["value"])?;
        let value = n * (v["align"]["value"].as_f64()? - 1.) / 2.;
        return Some(json!({"kind":"length","value":value,"unit":w["unit"]}));
    }
    only(&v["color"], &["value", "unit"])?;
    let color = hex(&v["color"]["value"])?;
    if n == 0. {
        return Some(keyword("none".into()));
    }
    let (x, y) = match o["edge"].as_str()? {
        "top" => (0., n),
        "right" => (-n, 0.),
        "bottom" => (0., -n),
        "left" => (n, 0.),
        _ => return None,
    };
    Some(keyword(format!(
        "inset {}px {}px 0px 0px {color}",
        js_text(x),
        js_text(y)
    )))
}

fn tint(tint: &V, base: &V, elevation: &V) -> Option<V> {
    const LEVELS: [[f64; 2]; 6] = include!("../../../../rules/surface-tint.v1.json");
    if elevation["unit"] != "dp" {
        return None;
    }
    let z = elevation["value"].as_f64()?;
    let rgba = |v: &V| bytes(v).map(|c| c.map(f64::from));
    let (a, b) = (rgba(tint)?, rgba(base)?);
    let mut result = b;
    if a != [0.; 4] {
        let mut amount = 0.;
        for pair in LEVELS.windows(2) {
            let [low, from] = pair[0];
            let [high, to] = pair[1];
            if z <= low {
                break;
            }
            amount = if z >= high {
                to
            } else {
                from + (to - from) * (z - low) / (high - low)
            };
        }
        let back = b[3] / 255.;
        let alpha = amount + back * (1. - amount);
        for i in 0..3 {
            result[i] = if alpha == 0. {
                0.
            } else {
                ((a[i] * amount + b[i] * back * (1. - amount)) / alpha).round()
            }
        }
        result[3] = (alpha * 255.).round()
    }
    Some(json!({"kind":"color","value":hex(&json!(result.map(|n|n as u8)))?}))
}

pub fn read(
    kind: &str,
    input: &F,
    unit: &V,
    options: &F,
    element: &super::ElementInputs,
) -> Option<V> {
    if !unit.is_null()
        && !matches!(
            kind,
            "fontLeading"
                | "styleShadow"
                | "surfaceRelief"
                | "filterBlur"
                | "filterShadow"
                | "turn"
                | "frameOriginY"
                | "negativeDp"
                | "track"
                | "lengthOrNumber"
                | "castDepth"
                | "edgeLine"
                | "strokeOffset"
                | "combination"
                | "translateFraction"
        )
    {
        return None;
    }
    if let Some(values) = options.field("values") {
        use crate::foundation::{convert::mapped_constant, register::Converted};
        let u = serde_json::from_value(unit.clone()).ok()?;
        if let Some(result) = mapped_constant(values, Some(input), &u) {
            let Converted::Value(style) = result else {
                return None;
            };
            return serde_json::to_value(style).ok();
        }
    }
    if kind == "matrixFields" {
        return super::sdk::cells(input);
    }
    let v = &input.to_json();
    let o = &options.to_json();
    let sibling = |key: &str| element.siblings.get(key).unwrap_or(&V::Null);
    Some(match kind {
        "transforms" | "objectTransforms" | "matrix" | "translateFraction" => {
            transforms::read(kind, v, o)?
        }
        "filters" | "flutterFilter" | "boxShadows" | "fill" | "fills" => paint::read(kind, v, o)?,
        "reservedMargin" | "popoverRoom" | "quarterTurns" | "offsetPart" | "strokeAlign" => {
            super::placement::read(kind, v, o, element)?
        }
        "fontFeatures" | "fontAxes" => settings(kind, input)?,
        "fontAxis" => {
            json!({"kind":"fontVariationAxes","axes":[{"tag":o["axis"],"value":v.as_f64()?,"origin":"font-matching"}]})
        }
        "families" => families(v, o.get("first").map(|_| &sibling("first")["value"]))?,
        "equalTracks" | "track" | "tracks" => tracks(kind, v, unit, o)?,
        "lineOrSpan" | "flexShare" | "scaledPx" | "lengthOrNumber" => measure(kind, v, unit, o)?,
        "strokeOffset" | "edgeLine" => edge(kind, v, o)?,
        "circle" if v == "circle" => {
            let (w, h) = (sibling("width"), sibling("height"));
            if w["value"].as_f64()? != h["value"].as_f64()? || w["unit"] != h["unit"] {
                return None;
            }
            json!({"kind":"length","value":50,"unit":"percent"})
        }
        "castDepth" => {
            let z = sibling("translation")
                .get("value")
                .map_or(Some(0.), |v| v["z"].as_f64())?;
            json!({"kind":"length","value":z.max(0.),"unit":"dp"})
        }
        "clipRect" => {
            let [x, y, w, h] = numbers(v, ["x", "y", "width", "height"], &[])?;
            if w < 0. || h < 0. {
                return None;
            }
            let dp = |value| json!({"value":value,"unit":"dp"});
            let rect = json!({"x":dp(x),"y":dp(y),"width":dp(w),"height":dp(h)});
            json!({"kind":"clipShape","clips":[{"shape":{"xywh":rect}}]})
        }
        "maskGlyph" => {
            let s = v.as_str()?;
            if s.chars().count() != 1
                || s.chars().any(|c| c.is_control() || matches!(c, '"' | '\\'))
            {
                return None;
            }
            keyword(format!("\"{s}\""))
        }
        "combination" => combination(input, options)?,
        "surfaceTint" => tint(v, &sibling("surface")["value"], sibling("height"))?,
        _ => super::sdk::read(kind, v, unit, o, element)?,
    })
}

fn measure(kind: &str, v: &V, unit: &V, o: &V) -> Option<V> {
    Some(match kind {
        "lineOrSpan" if v == "auto" => keyword("auto".into()),
        "lineOrSpan" if v.as_i64().is_some_and(|n| n != 0) => json!({"kind":"number","value":v}),
        "lineOrSpan" => {
            only(v, &["span"])?;
            keyword(format!("span {}", v["span"].as_u64().filter(|n| *n > 0)?))
        }
        "flexShare" => {
            let n = v.as_f64()?;
            match o["member"].as_str() {
                Some("basis") if n > 0. => json!({"kind":"length","value":0,"unit":"dp"}),
                Some("basis") => keyword("auto".into()),
                Some("grow") => json!({"kind":"number","value":n.max(0.)}),
                _ => json!({"kind":"number","value":(-n).max(0.)}),
            }
        }
        "scaledPx" if o["signed"] == true || v.as_f64()? >= 0. => {
            json!({"kind":"length","value":six_decimals(v.as_f64()?*o["factor"].as_f64()?),"unit":"px"})
        }
        "lengthOrNumber" if v.as_f64()? >= 0. && unit.is_null() => {
            json!({"kind":"number","value":v})
        }
        "lengthOrNumber" => {
            let mut n = length(&json!({"value":v,"unit":unit}), false, false)?;
            n["kind"] = json!("length");
            n
        }
        _ => return None,
    })
}

fn combination(input: &F, options: &F) -> Option<V> {
    let key = options
        .at("fields")
        .pairs()
        .iter()
        .map(|(k, _)| {
            input.at(k).field("value").map_or_else(
                || "undefined".into(),
                |v| {
                    v.text()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_json().to_string())
                },
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    Some(keyword(options.at("values").string(&key)?.to_owned()))
}

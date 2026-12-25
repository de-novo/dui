//! SDK property readers that consume a whole argument list or a filter.
use super::{bytes, dp, filters, hex, keyword, length, tidy};
use crate::{
    drawing,
    foundation::number::{four_decimals, js_text},
    inputs::table,
};
use serde_json::{Value as V, json};

pub(super) fn plain(v: &V) -> &V {
    v.get("value").unwrap_or(v)
}

pub(super) fn number(v: &V) -> Option<f64> {
    plain(v).as_f64().map(tidy)
}

pub(super) fn amount(v: &V, k: &str, default: f64) -> Option<f64> {
    v.get(k).map_or(Some(default), number)
}

pub(super) fn quoted(text: &str) -> Option<V> {
    Some(keyword(serde_json::to_string(text).ok()?))
}

pub fn gap(op: &str, args: &V) -> Option<V> {
    let data = &table()?["fonts"];
    let v = &args[0];
    let value = match op {
        "systemMetrics" => {
            return super::font_metrics::members(args, data["line"]["default"].as_f64()?);
        }
        "styleGap" => {
            let n = v["size"].as_f64()?;
            let design = args[1].as_str().unwrap_or("default");
            let height = v["lineHeight"]
                .as_f64()
                .unwrap_or(n * data["line"]["default"].as_f64()?);
            height + v["leading"].as_f64()? - n * data["line"][design].as_f64()?
        }
        "gapAt" => v["value"].as_f64()? * args[1].as_f64()?,
        "gapWith" => {
            v["value"].as_f64()?
                + match args[2].as_str()? {
                    "standard" => 0.,
                    "tight" => -2.,
                    "loose" if data["neverLoose"].as_array()?.contains(&args[1]) => 0.,
                    "loose" => 2.,
                    _ => return None,
                }
        }
        _ => return None,
    };
    Some(dp(four_decimals(value)))
}

fn marks(v: &V) -> Option<V> {
    let (low, high) = (amount(v, "from", 0.)?, amount(v, "to", 1.)?);
    if low >= high {
        return None;
    }
    let mut out = vec![];
    for tick in v.as_array().or_else(|| plain(&v["ticks"]).as_array())? {
        let n = number(tick.get("position").unwrap_or_else(|| plain(tick)))?;
        let place = tidy((n - low) / (high - low));
        if !(0.0..=1.).contains(&place) {
            return None;
        }
        out.push(js_text(place))
    }
    if out.is_empty() {
        return Some(keyword("auto".into()));
    }
    quoted(&out.join(" "))
}

pub(super) fn matrix(values: [f64; 20]) -> V {
    filters(&[json!({"kind":"colorMatrix","values":values})])
}

// Both SDK spellings can name the same cell. The last assignment wins.
pub(in crate::inputs) fn cells(v: &crate::FactValue) -> Option<V> {
    if !v.is_object() {
        return None;
    }
    let mut out = [0.; 20];
    for i in (0..20).step_by(6) {
        out[i] = 1.;
    }
    for (name, value) in v.pairs() {
        let (i, j) = match name.as_bytes() {
            [b'm', a @ b'1'..=b'4', b] => (usize::from(a - b'1'), *b),
            [a, b] => (b"rgba".iter().position(|c| c == a)?, *b),
            _ => return None,
        };
        if !(b'1'..=b'5').contains(&j) {
            return None;
        }
        out[i * 5 + usize::from(j - b'1')] = number(&value.to_json())?;
    }
    Some(matrix(out))
}

pub(super) fn luma() -> Option<[f64; 3]> {
    serde_json::from_value(table()?["luma"].clone()).ok()
}

fn perspective(v: &V) -> Option<V> {
    let m: [f64; 16] = serde_json::from_value(v.clone()).ok()?;
    if m.iter()
        .enumerate()
        .any(|(i, n)| i != 11 && *n != f64::from(u8::from(i % 5 == 0)))
        || m[11] > 0.
    {
        return None;
    }
    Some(if m[11] == 0. {
        keyword("none".into())
    } else {
        length(dp(tidy(-1. / m[11])))
    })
}

fn turn(v: &V) -> Option<V> {
    let axis = |key| amount(v, key, 0.);
    let mut ops = vec![];
    let front = axis("anchorZ")?;
    let depth = amount(v, "perspective", 1.)?;
    if depth < 0. {
        return None;
    }
    if front != 0. {
        let zero = json!({"value":0,"unit":"px"});
        ops.push(json!({"translate":{"x":zero,"y":zero,"z":dp(-front)}}));
    }
    ops.push(json!({"rotate3d":{"x":axis("x")?,"y":axis("y")?,"z":axis("z")?,"degrees":number(&v["angle"])?}}));
    if depth > 0. {
        ops.push(json!({"perspective":{"longerSides":tidy(1./depth)}}));
    }
    Some(json!({"kind":"transforms","operations":ops}))
}

pub(super) fn distance(v: &V, unit: &V) -> Option<f64> {
    let n = number(v)?;
    (n == 0. || v.get("unit").unwrap_or(unit) == "dp").then_some(n)
}

fn shadow(v: &V) -> Option<V> {
    let inset = match plain(&v["type"]).as_str()? {
        "inner" => true,
        "drop" => false,
        _ => return None,
    };
    let color = match v.get("color").filter(|c| !c.is_null()) {
        Some(c) => hex(bytes(plain(c))?),
        None => hex([0, 0, 0, if inset { 140 } else { 84 }]),
    };
    let offset = |k: &str| {
        v.get(k)
            .filter(|d| !d.is_null())
            .map_or(Some(0.), |d| distance(d, &V::Null))
    };
    let (x, y) = (offset("x")?, offset("y")?);
    let blur = 2. * distance(&v["radius"], &V::Null).filter(|n| *n >= 0.)?;
    Some(if inset {
        keyword(format!(
            "inset {}px {}px {}px 0px {color}",
            js_text(x),
            js_text(y),
            js_text(blur)
        ))
    } else {
        filters(&[json!({"kind":"dropShadow","color":color,"x":dp(x),"y":dp(y),"blur":dp(blur)})])
    })
}

fn marker(v: &V) -> Option<V> {
    let lists = v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice);
    let Some(list) = lists.last().filter(|v| !v.is_null()) else {
        return Some(keyword("auto".into()));
    };
    let given = plain(
        list.get("markerFormat")
            .unwrap_or(&list["args"]["markerFormat"]),
    )
    .as_str()?;
    let options = plain(
        list.get("listOptions")
            .or_else(|| list.get("options"))
            .unwrap_or(&list["args"]["options"]),
    );
    let counters = table()?["counters"].as_array()?;
    let mut name = given.to_owned();
    for prefix in ["lower", "upper"] {
        if let Some(tail) = given.strip_prefix(&format!("{prefix}case"))
            && tail.starts_with(|c: char| c.is_ascii_uppercase())
        {
            name = format!("{prefix}-{}{}", tail[..1].to_ascii_lowercase(), &tail[1..]);
        }
    }
    let mut text = if counters.contains(&json!(name)) {
        format!("{{{name}}}")
    } else {
        given.to_owned()
    };
    let mut rest = text.as_str();
    while let Some((_, tail)) = rest.split_once('{') {
        let Some((token, end)) = tail.split_once('}') else {
            break;
        };
        if !counters.contains(&json!(token)) {
            return None;
        }
        rest = end;
    }
    if options == "prependEnclosingMarker"
        || options
            .as_array()
            .is_some_and(|a| a.contains(&json!("prependEnclosingMarker")))
    {
        text.insert_str(0, "{enclosing}");
    }
    let outer = &lists[lists.len().saturating_sub(2)];
    let start = plain(
        outer
            .get("startingItemNumber")
            .unwrap_or(&outer["args"]["startingItemNumber"]),
    );
    let mut result = serde_json::to_string(&text).ok()?;
    if let Some(n) = start.as_f64().filter(|n| *n > 1. && n.fract() == 0.) {
        result.push_str(&format!(" {}", js_text(n)));
    }
    Some(keyword(result))
}

fn merged(v: &V, o: &V) -> Option<V> {
    let paths = v.as_array()?;
    if paths.is_empty() {
        return Some(keyword("none".into()));
    }
    let mut segments = vec![];
    for path in paths {
        let clip = json!(drawing::outlines::path(
            path,
            o["space"] == "layer",
            o["yAxis"] == "down"
        )?);
        segments.extend(
            clip["clips"][0]["shape"]["path"]["segments"]
                .as_array()?
                .iter()
                .cloned(),
        );
    }
    Some(json!({"kind":"clipShape","clips":[{"shape":{"path":{"segments":segments}}}]}))
}

pub(super) fn read(kind: &str, v: &V, u: &V, o: &V) -> Option<V> {
    Some(match kind {
        "markPositions" => marks(v)?,
        "multiplyFilter" => {
            let mut out = [0.; 20];
            for (i, n) in bytes(v)?.into_iter().enumerate() {
                out[6 * i] = tidy(f64::from(n) / 255.);
            }
            matrix(out)
        }
        "luminanceFilter" if v == true => {
            let mut out = [0.; 20];
            out[15..18].copy_from_slice(&luma()?);
            matrix(out)
        }
        "byteMatrix" => filters(&[drawing::decoration::matrix(v)?]),
        "backdropBlur" => {
            let n = match v.as_array()?.as_slice() {
                [] => 0.,
                [one] if one["name"] == "CIGaussianBlur" => {
                    one.get("inputRadius").map_or(Some(10.), V::as_f64)?
                }
                _ => return None,
            };
            if n < 0. {
                return None;
            }
            length(json!({"value":n,"unit":"px"}))
        }
        "layerPerspective" => perspective(v)?,
        "depthTurn" => turn(v)?,
        "styleShadow" => shadow(v)?,
        "fontLeading" if u == "dp" => length(dp(v.as_f64()?)),
        "fontLeading"
            if u.is_null() && matches!(v.as_str(), Some("standard" | "tight" | "loose")) =>
        {
            keyword(v.as_str()?.into())
        }
        "hundredths" if v.as_f64()? >= 0. => length(json!({"value":v,"unit":"percent"})),
        "mergedOutline" => merged(v, o)?,
        "gridColor" => {
            let color = match v.as_array()?.as_slice() {
                [] => o["empty"].as_str().unwrap_or("#00000000").to_owned(),
                [item] => hex(bytes(plain(item))?),
                _ => return None,
            };
            json!({"kind":"color","value":color})
        }
        "listMarker" => marker(v)?,
        _ => return None,
    })
}

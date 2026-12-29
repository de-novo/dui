//! Android resource values and animated-vector property names.
use super::*;

// The compiled resource keeps a 24-bit mantissa. Round to float at
// the same stages as ResourceTypes.cpp's stringToFloat conversion.
pub(in crate::motion) fn complex(n: f64, scale: f64) -> Read<f64> {
    let value = (n as f32) * (scale as f32);
    let bits = f64::from((value.abs() * 8_388_608. + 0.5).floor());
    let shift = if bits % 8_388_608. == 0. {
        23
    } else if bits < 8_388_608. {
        0
    } else if bits < 2_147_483_648. {
        8
    } else if bits < 549_755_813_888. {
        16
    } else {
        23
    };
    let mantissa = (bits / 2f64.powi(shift)).floor() % 8_388_608.;
    finite(f64::from(value.signum()) * mantissa * 2f64.powi(shift - 23))
}
pub(super) fn resource(v: &F) -> Read<F> {
    let what = v.string("what").unwrap_or_default();
    let unknown = || gap("A motion value is not known", what);
    let raw = v.string("value").ok_or_else(unknown)?;
    for suffix in ["dip", "dp", "sp", "px", "%p", "%"] {
        let Some(amount) = raw.strip_suffix(suffix) else {
            continue;
        };
        if !amount
            .trim_start_matches('-')
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Err(unknown());
        }
        let n = amount.parse::<f64>().map_err(|_| unknown())?;
        if suffix == "%p" && !yes(v, "moves") {
            return Err(gap("parentShare", what));
        }
        if suffix.starts_with('%') {
            let key = if suffix == "%p" {
                "container"
            } else {
                "fraction"
            };
            return Ok(F::object([(key, number(complex(n, 0.01)?))]));
        }
        let unit = if suffix == "dip" { "dp" } else { suffix };
        return Ok(F::object([
            ("value", number(complex(n, 1.)?)),
            ("unit", text(unit)),
        ]));
    }
    // Unsuffixed strings follow the source host's Number conversion.
    v.at("scalar").number().map(number).ok_or_else(unknown)
}

pub(super) fn color(v: &F) -> Read<F> {
    let Some(digits) = v.text().and_then(|s| s.strip_prefix('#')) else {
        return Ok(F::Null);
    };
    if !matches!(digits.len(), 3 | 4 | 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(F::Null);
    }
    let width = if digits.len() <= 4 { 1 } else { 2 };
    let mut channels = [255.; 4];
    let start = 4 - digits.len() / width;
    for (i, c) in channels[start..].iter_mut().enumerate() {
        let n = u8::from_str_radix(&digits[i * width..(i + 1) * width], 16).map_err(|_| INVALID)?;
        *c = f64::from(if width == 1 { n * 17 } else { n });
    }
    let [a, r, g, b] = channels;
    Ok(numbers([r, g, b, a]))
}

pub(super) fn input(v: &F) -> Read<F> {
    let node = v.string("node").unwrap_or_default();
    if !matches!(node, "vector" | "group" | "path" | "clip-path") {
        return Err(gap("The node of the vector is not known", node));
    }
    let Some(key) = v.string("key") else {
        return Ok(F::Null);
    };
    let name = match (node, key) {
        ("vector", "alpha") | ("group", "rotation" | "scaleX" | "scaleY") => key.to_owned(),
        ("group", "translateX") => "translationX".into(),
        ("group", "translateY") => "translationY".into(),
        ("group", "pivotX" | "pivotY")
        | ("path" | "clip-path", "pathData")
        | (
            "path",
            "fillColor" | "strokeColor" | "strokeWidth" | "strokeAlpha" | "fillAlpha"
            | "trimPathStart" | "trimPathEnd" | "trimPathOffset",
        ) => format!("R.attr.{key}"),
        _ => {
            return Err(gap(
                "The animator changes no property of the node",
                &format!("{node}.{key}"),
            ));
        }
    };
    let kind = if key == "pathData" {
        "pathType"
    } else if v.string("sample").is_some_and(|s| s.starts_with('#')) {
        "colorType"
    } else {
        "floatType"
    };
    let mut result = F::object([("input", text(&name)), ("inferred", text(kind))]);
    if node == "group" && !key.starts_with("pivot") {
        result.put("initial", number(initial(key)));
    }
    Ok(result)
}

// The model composes a transform in this order. VGroup supplies defaults
// for unanimated axes too, even when the node omits those attributes.
fn initial(key: &str) -> f64 {
    if key.starts_with("scale") { 1. } else { 0. }
}

pub(super) fn base(v: &F) -> Read<F> {
    let value = |k| default(v, k, initial(k)).map(number);
    let pixels = |k| -> Read<F> { Ok(F::object([("value", value(k)?), ("unit", text("px"))])) };
    let translated = F::object([("x", pixels("translateX")?), ("y", pixels("translateY")?)]);
    let rotated = F::object([("degrees", value("rotation")?)]);
    let scaled = F::object([("x", value("scaleX")?), ("y", value("scaleY")?)]);
    Ok(F::object([
        ("translate", translated),
        ("rotate", rotated),
        ("scale", scaled),
    ]))
}

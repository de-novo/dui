//! React Native 0.89.1 Libraries/StyleSheet/{processTransform,processTransformOrigin}.js.
//! Numeric distances (including px tokens parsed by the SDK) are logical points.
//! Leave the source fact intact if a tuple or list cannot be read as a whole.
use super::F;

fn measured(n: f64, unit: &str) -> F {
    F::object([("value", F::numeric(n)), ("unit", F::Text(unit.into()))])
}

fn decimal(s: &str) -> Option<f64> {
    if !s
        .strip_prefix('-')
        .unwrap_or(s)
        .bytes()
        .all(|c| c.is_ascii_digit() || c == b'.')
        || s.ends_with('.')
    {
        return None;
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn distance(value: &F) -> Option<F> {
    if let Some(n) = value.number() {
        return Some(measured(n, "dp"));
    }
    Some(measured(
        decimal(value.text()?.strip_suffix('%')?)?,
        "percent",
    ))
}

fn operation(item: &F) -> Option<F> {
    let [(name, value)] = item.pairs() else {
        return None;
    };
    // Previously resolved arguments already carry their own units.
    if value.is_object() {
        return Some(item.clone());
    }
    let arg = match name.as_str() {
        "translateX" | "translateY" => distance(value)?,
        "translate" => {
            let [x, y] = value.items() else {
                return None;
            };
            F::object([("x", distance(x)?), ("y", distance(y)?)])
        }
        "perspective" => measured(value.number()?, "dp"),
        "rotate" | "rotateX" | "rotateY" | "rotateZ" | "skewX" | "skewY" => {
            let raw = value.text()?;
            let (n, unit) = ["deg", "rad"]
                .into_iter()
                .find_map(|unit| Some((raw.strip_suffix(unit)?, unit)))?;
            measured(decimal(n)?, unit)
        }
        // The common reader validates scale and matrix and rejects unknown keys.
        _ => return Some(item.clone()),
    };
    Some(F::object([(name.as_str(), arg)]))
}

pub(super) fn operations(value: &F) -> Option<F> {
    let F::List(items) = value else { return None };
    if items.len() > 64 {
        return None;
    }
    // The common reader reverses the list exactly once.
    items
        .iter()
        .map(operation)
        .collect::<Option<Vec<_>>>()
        .map(F::List)
}

fn length(s: &str) -> Option<F> {
    let n = if s == "0" {
        0.
    } else {
        decimal(s.strip_suffix("px")?)?
    };
    Some(measured(n, "dp"))
}

fn position(s: &str, start: &str, end: &str) -> Option<F> {
    if s == start {
        Some(measured(0., "dp"))
    } else if s == end {
        Some(measured(100., "percent"))
    } else if s == "center" {
        Some(measured(50., "percent"))
    } else if let Some(n) = s.strip_suffix('%') {
        Some(measured(decimal(n)?, "percent"))
    } else {
        length(s)
    }
}

fn string_origin(raw: &str) -> Option<[F; 3]> {
    let lower = raw.to_ascii_lowercase();
    let mut parts = lower.split_ascii_whitespace();
    // The SDK defines the omitted axes of a string origin as 50% 50% 0.
    let mut x = parts.next()?;
    let mut y = parts.next().unwrap_or("center");
    let z = parts.next().unwrap_or("0");
    if parts.next().is_some() {
        return None;
    }
    if matches!(x, "top" | "bottom") {
        if !matches!(y, "left" | "center" | "right") {
            return None;
        }
        std::mem::swap(&mut x, &mut y);
    }
    Some([
        position(x, "left", "right")?,
        position(y, "top", "bottom")?,
        length(z)?,
    ])
}

pub(super) fn origin(value: &F) -> Option<F> {
    let [x, y, z] = if let Some(raw) = value.text() {
        string_origin(raw)?
    } else if let [x, y, z] = value.items() {
        [distance(x)?, distance(y)?, measured(z.number()?, "dp")]
    } else {
        // Older bound records may supply the previously accepted unitless zero.
        let z = value.at("z");
        if z.pairs().len() != 1 || z.at("value").number() != Some(0.) {
            return None;
        }
        let mut bound = value.clone();
        bound.put("z", measured(0., "dp"));
        return Some(bound);
    };
    Some(F::object([("x", x), ("y", y), ("z", z)]))
}

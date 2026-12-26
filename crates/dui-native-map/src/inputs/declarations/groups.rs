//! Independent view properties replace earlier assignments of the same
//! part in place. Shadow members instead belong to a single declaration.
use super::*;

fn amount(part: &F) -> Option<f64> {
    if part.has("unit") {
        return None;
    }
    number(part.at("value"))
}

fn view(parts: &F) -> Option<F> {
    let mut operations = Vec::new();
    if parts.has("scale") || parts.has("scaleX") || parts.has("scaleY") {
        let (x, y) = if let Some(uniform) = parts.field("scale") {
            if parts.has("scaleX") || parts.has("scaleY") {
                return None;
            }
            let n = amount(uniform)?;
            (n, n)
        } else {
            let axis = |key| parts.field(key).map(amount).unwrap_or(Some(1.));
            (axis("scaleX")?, axis("scaleY")?)
        };
        // A nonuniform scale and rotation have no documented order.
        if x != y && parts.has("rotate") {
            return None;
        }
        operations.push(scale(x, y));
    }
    if let Some(rotation) = parts.field("rotate") {
        let degrees = F::numeric(amount(rotation)?);
        operations.push(F::object([("rotate", F::object([("degrees", degrees)]))]));
    }
    if parts.has("translateX") || parts.has("translateY") {
        let axis = |key| {
            let Some(f) = parts.field(key) else {
                return Some(length(0., "px"));
            };
            let unit = f.string("unit")?;
            matches!(unit, "dp" | "px" | "sp").then_some(length(number(f.at("value"))?, unit))
        };
        operations.push(F::object([(
            "translate",
            pair(axis("translateX")?, axis("translateY")?),
        )]));
    }
    Some(transform(operations))
}

fn opacity(parts: &F) -> Option<F> {
    let mut product = 1.;
    for (_, part) in parts.pairs() {
        let n = amount(part)?;
        if !(0.0..=1.0).contains(&n) {
            return None;
        }
        product *= n;
    }
    Some(F::object([
        ("kind", text("number")),
        ("value", F::numeric(product)),
    ]))
}

fn axes(entries: &[F]) -> Option<F> {
    let mut axes = F::object([]);
    for e in entries {
        let key = e.string("part")?;
        let value = e.at("value");
        if key == "*" {
            if e.at("unit") != &F::Null {
                return None;
            }
            shapes::settings("fontAxes", value)?;
            for (tag, n) in value.pairs() {
                axes.put(tag, n.clone())
            }
        } else {
            if e.has("unit") {
                return None;
            }
            let n = e
                .string("key")
                .and_then(|k| e.at("values").field(k))
                .unwrap_or(value);
            axes.put(key, F::numeric(number(n)?));
        }
    }
    // Object.fromEntries enumerates an integer property before string
    // properties. Preserve that order even across multiple axis maps.
    if let F::Record(fields) = &mut axes {
        fields.sort_by_key(|(key, _)| {
            key.parse::<u32>()
                .ok()
                .filter(|n| n.to_string() == *key)
                .unwrap_or(u32::MAX)
        });
    }
    serde_json::from_value(shapes::settings("fontAxes", &axes)?).ok()
}

pub(super) fn compose(v: &F) -> Option<F> {
    let entries = v.at("entries").items();
    let kind = v.string("kind")?;
    let last = entries.len().checked_sub(1)?;
    let (source, result) = match kind {
        "androidShadow" | "labelShadow" | "reactNativeShadow" => {
            let fields = shadows::fields(kind, entries)?;
            (0, shadows::grouped(kind, &fields))
        }
        "viewTransform" | "opacityProduct" => {
            let mut parts = F::object([]);
            for e in entries {
                parts.put(e.string("part")?, e.clone())
            }
            if kind == "viewTransform" {
                (last, view(&parts))
            } else {
                (last, Some(opacity(&parts)?))
            }
        }
        "fontAxisSet" => (last, Some(axes(entries)?)),
        _ => return None,
    };
    Some(F::object([
        ("source", position(source)?),
        ("value", result.unwrap_or(F::Null)),
    ]))
}

//! A complete text shadow stack or no write. Omitted CSS ink means
//! currentColor, while explicit nil on a label clears the whole shadow.
use super::*;
use crate::foundation::color::{hex, rgba_bytes};

pub(super) const UNRESOLVED: &str = "Incomplete, ambiguous or invalid native text shadow";

pub(super) fn one_source(kind: &str) -> bool {
    matches!(kind, "androidShadow" | "reactNativeShadow" | "labelShadow")
}

fn layer(x: &F, y: &F, blur: f64, unit: &str, ink: Option<&F>) -> Option<F> {
    if !blur.is_finite() || blur < 0. {
        return None;
    }
    let mut out = pair(length(number(x)?, unit), length(number(y)?, unit));
    out.put("blur", length(blur, unit));
    if let Some(color) = ink {
        let bytes = rgba_bytes(color.items(), number)?;
        out.put("color", text(&hex(bytes)));
    }
    Some(out)
}

fn stack(layers: Vec<F>) -> F {
    F::object([("kind", text("textShadows")), ("layers", F::List(layers))])
}

fn one(kind: &str, v: &F, unit: &str) -> Option<F> {
    if kind == "cssShadows" {
        only(v, &["x", "y", "blur", "color"])?;
        return layer(
            v.at("x"),
            v.at("y"),
            number(v.at("blur"))?,
            unit,
            v.field("color"),
        );
    }
    let (offset, x, y, radius, color) = match kind {
        "attributedShadow" => (
            "shadowOffset",
            "width",
            "height",
            "shadowBlurRadius",
            "shadowColor",
        ),
        "composeShadow" => ("offset", "x", "y", "blurRadius", "color"),
        "flutterShadows" => ("offset", "dx", "dy", "blurSigma", "color"),
        _ => return None,
    };
    only(v, &[offset, radius, color])?;
    let at = v.at(offset);
    only(at, &[x, y])?;
    // Flutter supplies sigma, the model records twice sigma.
    let blur = number(v.at(radius))? * if kind == "flutterShadows" { 2. } else { 1. };
    layer(at.at(x), at.at(y), blur, unit, Some(v.at(color)))
}

pub(super) fn direct(kind: &str, v: &F, unit: &str) -> Option<F> {
    let dp = matches!(kind, "flutterShadows" | "attributedShadow");
    if unit != if dp { "dp" } else { "px" } {
        return None;
    }
    let items = match kind {
        "composeShadow" | "attributedShadow" => std::slice::from_ref(v),
        _ => {
            let F::List(layers) = v else { return None };
            layers.as_slice()
        }
    };
    if items.len() > 32 {
        return None;
    }
    let mut layers = items
        .iter()
        .map(|s| one(kind, s, unit))
        .collect::<Option<Vec<_>>>()?;
    if kind == "cssShadows" {
        layers.reverse()
    }
    Some(stack(layers))
}

// The source join happens after duplicate and unit checks but before
// checking the complete set. A rejected set still needs that callback.
pub(super) fn fields(kind: &str, entries: &[F]) -> Option<F> {
    let mut parts = F::object([]);
    let unit = if kind == "androidShadow" { "px" } else { "dp" };
    for entry in entries {
        let part = entry.string("part")?;
        if kind == "reactNativeShadow" && !matches!(part, "color" | "offset" | "blur") {
            return None;
        }
        let valid = if part == "color" {
            !entry.has("unit")
        } else {
            entry.string("unit") == Some(unit)
        };
        if !valid || parts.has(part) {
            return None;
        }
        parts.put(part, entry.clone());
    }
    Some(parts)
}

pub(super) fn grouped(kind: &str, parts: &F) -> Option<F> {
    let android = kind == "androidShadow";
    let label = kind == "labelShadow";
    if label && yes(parts.at("color"), "clear") {
        return Some(stack(vec![]));
    }
    let field = |k| parts.at(k).at("value");
    let (x, y, unit) = if android {
        (field("x"), field("y"), "px")
    } else {
        let offset = field("offset");
        only(offset, &["width", "height"])?;
        (offset.at("width"), offset.at("height"), "dp")
    };
    let blur = if label { 0. } else { number(field("blur"))? };
    let item = layer(x, y, blur, unit, Some(field("color")))?;
    Some(stack(if android && blur == 0. {
        vec![]
    } else {
        vec![item]
    }))
}

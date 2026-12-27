//! Screen padding follows only the requested edges. A minimum still applies
//! on disabled edges, and view padding replaces only the keyboard-side inset.
use super::*;

const EDGES: [&str; 4] = ["left", "top", "right", "bottom"];

fn padding(mut length: impl FnMut(&str) -> Result<f64>) -> Result<F> {
    let mut result = obj([]);
    for edge in EDGES {
        let size = length(edge)?;
        if size > 0. {
            result.put(edge, dp(size));
        }
    }
    Ok(result)
}

pub(super) fn safe_area(v: &F) -> Result<F> {
    padding(|edge| {
        let allowed = v
            .field("edges")
            .is_none_or(|list| list.items().contains(&text(edge)));
        let source = if edge == "bottom" && v.has("viewPadding") {
            "viewPadding"
        } else {
            "padding"
        };
        let inset = if allowed && v.at("enabled").at(edge) != &F::Bool(false) {
            number(v.at(source).at(edge), edge)?
        } else {
            0.
        };
        Ok(inset.max(number(v.at("minimum").at(edge), "minimum")?))
    })
}

pub(super) fn keyboard(v: &F) -> Result<F> {
    let bottom = number(v.at("bottom"), "bottom")?;
    padding(|edge| Ok(if edge == "bottom" { bottom } else { 0. }))
}

// Physical constraints use JS numeric coercion, unlike safe-area measurements.
// "infinity" is a platform keyword distinct from an overflowing division.
fn physical(v: &F) -> f64 {
    match v.text() {
        Some("-0") => -0.,
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        _ => v.number().unwrap_or(f64::NAN),
    }
}

pub(super) fn limits(v: &F) -> Result<F> {
    let ratio = physical(v.at("ratio"));
    let mut limits = obj([]);
    for bound in v.at("limits").items() {
        let name = last(bound.string("path").ok_or("Missing constraint path")?);
        let value = bound.at("value");
        let size = if value.text() == Some("infinity") {
            obj([("value", value.clone())])
        } else {
            obj([
                ("value", scalar(physical(value) / ratio)),
                ("unit", text("dp")),
            ])
        };
        limits.put(name, size);
    }
    Ok(limits)
}

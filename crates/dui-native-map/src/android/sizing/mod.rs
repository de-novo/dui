//! TextView's declarations have already passed through the style cascade.
//! Return edits by position so that neither XML source spans nor unrelated
//! values have to be reconstructed across the proof-tool boundary.
//! See scripts/platforms/android-host/src/dui/host/TextSizes.java and
//! .github/pr-evidence/android-sizing/README.md for the measured controls.
use super::{F, keyword, n, obj, size, text};
use serde::Serialize;

#[cfg(test)]
mod tests;

const DENSITY: &str = "TextView device-pixel sizing needs a measured positive screen density";

#[derive(Default, Serialize)]
pub(super) struct Plan {
    replace: Vec<(usize, F)>,
    append: Vec<(usize, &'static str, F)>,
    unresolved: Vec<(usize, &'static str)>,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

// A literal has a device unit in the XML. A resource needs a separate
// typed resolution at the same XML span, checked below.
fn device_literal(raw: &str) -> bool {
    let Some(number) = raw.strip_suffix("px") else {
        return false;
    };
    match number.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(number),
    }
}

// A dimension in the app's resources retains its source unit. Resolution
// of the resource name and extraction of its XML text belong to the host.
pub(super) fn resource_dimension(raw: &str) -> Option<F> {
    let (number, unit) = raw.split_at_checked(raw.len().checked_sub(2)?)?;
    let magnitude = number.strip_prefix('-').unwrap_or(number);
    if !super::UNITS.contains(&unit) || !magnitude.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let value = number.parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some(size(value, unit))
}

fn physical(declaration: &F, attributes: &F) -> Option<f64> {
    let name = match declaration.string("property")? {
        "fontSize" => "textSize",
        "textFitMinimumSize" => "autoSizeMinTextSize",
        "textFitMaximumSize" => "autoSizeMaxTextSize",
        "textFitStep" => "autoSizeStepGranularity",
        _ => return None,
    };
    let value = declaration.at("value");
    if value.string("kind")? != "length" || value.string("unit")? != "px" {
        return None;
    }
    let amount = value.at("value").number()?;
    let raw = attributes.string(name)?;
    if !device_literal(raw) {
        // A source spelling alone cannot authorize conversion. Defaults
        // and unrelated declarations may write the very same property.
        let resource = raw.strip_prefix("@dimen/")?;
        let fact = declaration.field("input")?;
        if resource.is_empty()
            || fact.string("path")?.strip_prefix("R.attr.")? != name
            || fact.string("unit")? != "px"
            || fact.at("value").number() != Some(amount)
        {
            return None;
        }
    }
    Some(amount)
}

fn uniform(style: &[F], attributes: &F) -> Option<usize> {
    if attributes.string("autoSizeTextType")? != "uniform" {
        return None;
    }
    let at = style
        .iter()
        .rposition(|d| d.string("property") == Some("textFit"))?;
    let mode = style[at].at("value");
    (mode.string("kind")? == "keyword" && mode.string("value")? == "grow-shrink").then_some(at)
}

fn implicit_step(style: &[F], attributes: &F) -> bool {
    // An unresolved assignment is not an omission. Presets are already
    // validated, sorted and deduplicated by the textSizes reader.
    !attributes.has("autoSizeStepGranularity")
        && !attributes.has("autoSizePresetSizes")
        && !style
            .iter()
            .any(|d| matches!(d.string("property"), Some("textFitStep" | "textFitSizes")))
}

fn density(input: &F) -> Option<f64> {
    input
        .at("density")
        .number()
        .filter(|d| d.is_finite() && *d > 0. && d.recip().is_finite())
}

// Compare only like units. In particular, screen density by itself is
// not a measurement of the scaling applied to SP. A supplied preset list
// selects the candidates instead of a min/max/stride ladder.
fn invalid_ladder(
    style: &[F],
    attributes: &F,
    scaled: &[(usize, F)],
) -> Option<(usize, &'static str)> {
    if attributes.has("autoSizePresetSizes")
        || style
            .iter()
            .any(|d| d.string("property") == Some("textFitSizes"))
    {
        return None;
    }
    let last = |name: &str| {
        let i = style
            .iter()
            .rposition(|d| d.string("property") == Some(name))?;
        // A physical px length divided by pixels per dp can be compared
        // with dp. Do not use this equivalence for an unmeasured px value.
        if let Some((_, logical)) = scaled.iter().find(|(index, _)| *index == i) {
            return Some((i, logical.at("value").number()?, "dp"));
        }
        let value = style[i].at("value");
        if value.string("kind")? != "length" {
            return None;
        }
        Some((i, value.at("value").number()?, value.string("unit")?))
    };
    if let Some((i, step, _)) = last("textFitStep")
        && step <= 0.
    {
        return Some((i, "TextView uniform auto-size needs a positive step"));
    }
    let (i, min, unit) = last("textFitMinimumSize")?;
    if min <= 0. {
        return Some((i, "TextView uniform auto-size needs a positive minimum"));
    }
    let (j, max, other) = last("textFitMaximumSize")?;
    (max <= 0. || unit == other && max <= min).then_some((
        j,
        "TextView uniform auto-size needs a maximum above its minimum",
    ))
}

pub(super) fn plan(input: &F) -> Plan {
    let mut edits = Plan::default();
    if !matches!(
        input.string("tag"),
        Some("TextView" | "android.widget.TextView")
    ) {
        return edits;
    }
    let style = input.at("style").items();
    let attributes = input.at("attributes");
    let density = density(input);
    for (i, d) in style.iter().enumerate() {
        if let Some(px) = physical(d, attributes) {
            if let Some(logical) = density.map(|scale| px / scale).filter(|n| n.is_finite()) {
                let mut value = d.at("value").clone();
                value.put("value", n(logical));
                edits.replace.push((i, value));
            } else {
                edits.unresolved.push((i, DENSITY));
            }
        }
    }
    let Some(at) = uniform(style, attributes) else {
        return edits;
    };
    if let Some(failure) = invalid_ladder(style, attributes, &edits.replace) {
        edits.unresolved.push(failure);
        return edits;
    }
    let placement = !style
        .iter()
        .any(|d| d.string("property") == Some("glyphPlacement"));
    let step = implicit_step(style, attributes);
    let Some(scale) = density else {
        if placement || step {
            edits.unresolved.push((at, DENSITY));
        }
        return edits;
    };
    // TextPaint reports subpixel positioning disabled. Do not change the
    // shaped advance, only the grid on which each glyph is placed.
    if placement {
        edits.append.push((at, "glyphPlacement", keyword("pixel")));
    }
    if step {
        edits.append.push((
            at,
            "textFitStep",
            obj([
                ("kind", text("length")),
                ("unit", text("px")),
                ("value", n(scale.recip())),
            ]),
        ));
    }
    edits
}

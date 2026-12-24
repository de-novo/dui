//! Media conditions of `@media` rules.

use super::length::IntoLength;
use dui_core::source_model as m;

/// Media facts for one `@media` prelude or `media` attribute value. Unsupported query
/// syntax stays listed in `unsupported`, so it can never be proven false.
pub fn media_condition(query: &str) -> m::BuiltCssMediaCondition {
    let compact = query.trim();
    let mut out = m::BuiltCssMediaCondition {
        query: compact.into(),
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        color_scheme: None,
        hover: None,
        pointer: None,
        prefers_reduced_motion: None,
        prefers_contrast: None,
        forced_colors: None,
        boolean_features: vec![],
        unsupported: vec![],
    };
    let lower = compact.to_ascii_lowercase();
    if lower.contains(',') || lower.contains(" or ") || lower.starts_with("not ") {
        out.unsupported.push(format!("media-logic:{compact}"));
        return out;
    }
    for feature in lower.split(" and ").map(str::trim) {
        let feature = feature.strip_prefix("screen").unwrap_or(feature).trim();
        if feature.is_empty() || feature == "only" {
            continue;
        }
        let inner = feature
            .strip_prefix('(')
            .and_then(|f| f.strip_suffix(')'))
            .unwrap_or(feature)
            .trim();
        if is_boolean_feature(inner) {
            out.boolean_features.push(inner.to_owned());
        } else if !apply_feature(&mut out, inner) {
            out.unsupported.push(format!("media-feature:{inner}"));
        }
    }
    out.boolean_features.sort();
    out.boolean_features.dedup();
    out
}

fn is_boolean_feature(feature: &str) -> bool {
    matches!(
        feature,
        "width"
            | "height"
            | "hover"
            | "pointer"
            | "prefers-reduced-motion"
            | "prefers-contrast"
            | "forced-colors"
            | "prefers-color-scheme"
    )
}

/// Record one feature with a value. False when the condition cannot hold it.
fn apply_feature(out: &mut m::BuiltCssMediaCondition, feature: &str) -> bool {
    if let Some((name, value)) = feature.split_once(':') {
        return apply_named_feature(out, name.trim(), value.trim());
    }
    if let Some(range) = feature.strip_prefix("width") {
        return apply_range(range, &mut out.min_width, &mut out.max_width);
    }
    if let Some(range) = feature.strip_prefix("height") {
        return apply_range(range, &mut out.min_height, &mut out.max_height);
    }
    false
}

fn apply_named_feature(out: &mut m::BuiltCssMediaCondition, name: &str, value: &str) -> bool {
    match name {
        "min-width" => set_known(&mut out.min_width, length(value)),
        "max-width" => set_known(&mut out.max_width, length(value)),
        "width" => {
            set_known(&mut out.min_width, length(value))
                && set_known(&mut out.max_width, length(value))
        }
        "min-height" => set_known(&mut out.min_height, length(value)),
        "max-height" => set_known(&mut out.max_height, length(value)),
        "height" => {
            set_known(&mut out.min_height, length(value))
                && set_known(&mut out.max_height, length(value))
        }
        "prefers-color-scheme" => {
            let scheme = match value {
                "light" => Some(m::ColorScheme::Light),
                "dark" => Some(m::ColorScheme::Dark),
                _ => None,
            };
            set_agreeing(&mut out.color_scheme, scheme)
        }
        "hover" => {
            let hover = match value {
                "none" => Some(m::MediaHover::None),
                "hover" => Some(m::MediaHover::Hover),
                _ => None,
            };
            set_known(&mut out.hover, hover)
        }
        "pointer" => {
            let pointer = match value {
                "none" => Some(m::MediaPointer::None),
                "coarse" => Some(m::MediaPointer::Coarse),
                "fine" => Some(m::MediaPointer::Fine),
                _ => None,
            };
            set_known(&mut out.pointer, pointer)
        }
        "forced-colors" => set_agreeing(
            &mut out.forced_colors,
            m::MediaForcedColors::from_keyword(value),
        ),
        "prefers-contrast" => set_agreeing(
            &mut out.prefers_contrast,
            m::MediaContrast::from_keyword(value),
        ),
        "prefers-reduced-motion" => {
            let motion = match value {
                "no-preference" => Some(m::MediaReducedMotion::NoPreference),
                "reduce" => Some(m::MediaReducedMotion::Reduce),
                _ => None,
            };
            set_known(&mut out.prefers_reduced_motion, motion)
        }
        _ => false,
    }
}

/// `<op> <length>` after `width` or `height`.
fn apply_range(range: &str, min: &mut Option<m::Length>, max: &mut Option<m::Length>) -> bool {
    let range = range.trim_start();
    let parsed = [">=", "<=", ">", "<", "="].into_iter().find_map(|op| {
        let length = length(range.strip_prefix(op)?.trim())?;
        Some((op, length))
    });
    let Some((op, length)) = parsed else {
        return false;
    };
    match op {
        ">=" => *min = Some(length),
        "<=" => *max = Some(length),
        ">" => {
            *min = Some(m::Length {
                value: length.value.next_up(),
                unit: length.unit,
            })
        }
        "<" => {
            *max = Some(m::Length {
                value: length.value.next_down(),
                unit: length.unit,
            })
        }
        _ => {
            *min = Some(length.clone());
            *max = Some(length);
        }
    }
    true
}

fn length(raw: &str) -> Option<m::Length> {
    crate::value::length(raw).into_length()
}

/// The last conjunct wins.
fn set_known<T>(slot: &mut Option<T>, value: Option<T>) -> bool {
    let known = value.is_some();
    if known {
        *slot = value;
    }
    known
}

/// Conflicting conjuncts cannot be reduced to the last one.
fn set_agreeing<T: PartialEq>(slot: &mut Option<T>, value: Option<T>) -> bool {
    if value.is_none() || (slot.is_some() && *slot != value) {
        return false;
    }
    *slot = value;
    true
}

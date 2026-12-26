//! Media conditions of `@media` rules.

use super::size::SizeRange;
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
    if let Some((axis, range)) = dimension(feature) {
        let (min, max) = if axis == "width" {
            (&mut out.min_width, &mut out.max_width)
        } else {
            (&mut out.min_height, &mut out.max_height)
        };
        if let Some((mut value, strict)) = range.min {
            if strict {
                value.value = value.value.next_up();
            }
            // Negative thresholds are valid media operands but cannot be written
            // into the model's nonnegative dimension fields. Keep them in query.
            *min = (value.value >= 0.0 && value.value.is_finite()).then_some(value);
        }
        if let Some((mut value, strict)) = range.max {
            if strict {
                value.value = value.value.next_down();
            }
            *max = (value.value >= 0.0 && value.value.is_finite()).then_some(value);
        }
        return true;
    }
    let Some((name, value)) = feature.split_once(':') else {
        return false;
    };
    let value = value.trim();
    match name.trim() {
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

fn dimension(feature: &str) -> Option<(&'static str, SizeRange)> {
    let axis = if feature.contains("width") {
        "width"
    } else if feature.contains("height") {
        "height"
    } else {
        return None;
    };
    Some((axis, SizeRange::media(feature, axis)?))
}

/// The v1 fields hold at most one nonnegative, inclusive bound per side.
/// Recover every comparison from the preserved conjunction before conversion:
/// the tighter of pt and em depends on the initial font, and strict comparisons
/// have no tolerance. Retain typed bounds when no written term supplies them.
pub fn media_limits(condition: &m::BuiltCssMediaCondition) -> [Vec<(m::Length, bool)>; 4] {
    let mut limits: [Vec<_>; 4] = Default::default();
    let lower = condition.query.to_ascii_lowercase();
    if !lower.contains(',') && !lower.starts_with("not ") && !lower.contains(" or ") {
        for term in lower.split(" and ") {
            let term = term.trim();
            let inner = term
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .unwrap_or(term);
            if let Some((axis, range)) = dimension(inner.trim()) {
                let i = if axis == "width" { 0 } else { 2 };
                limits[i].extend(range.min);
                limits[i + 1].extend(range.max);
            }
        }
    }
    let stored = [
        &condition.min_width,
        &condition.max_width,
        &condition.min_height,
        &condition.max_height,
    ];
    for (side, bound) in limits.iter_mut().zip(stored) {
        if side.is_empty()
            && let Some(length) = bound
        {
            side.push((length.clone(), false));
        }
    }
    limits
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

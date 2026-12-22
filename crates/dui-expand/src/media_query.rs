//! Media queries evaluated in the viewport's environment.

use crate::cascade;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Tri-state result of evaluating one media condition against a viewport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaQueryMatch {
    DoesNotMatch,
    Unknown,
    Matches,
}

/// Evaluate the media-condition facts extracted by `dui-css`. Unsupported or missing
/// environment input stays unknown; it is never rounded to a match or a non-match.
pub fn media_query_match(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> MediaQueryMatch {
    match cascade::media_state(condition, viewport, color_scheme).0 {
        cascade::Tri::No => MediaQueryMatch::DoesNotMatch,
        cascade::Tri::Maybe => MediaQueryMatch::Unknown,
        cascade::Tri::Yes => MediaQueryMatch::Matches,
    }
}

fn media_length_px(text: &str, initial_font_size: f64) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    if text == "0" {
        return Some(0.0);
    }
    for (suffix, scale) in [
        ("px", 1.0),
        ("rem", initial_font_size),
        ("em", initial_font_size),
    ] {
        if let Some(number) = text.strip_suffix(suffix) {
            let value = number.trim().parse::<f64>().ok()?;
            return value.is_finite().then_some(value * scale);
        }
    }
    None
}

fn media_range_feature(feature: &str, viewport: Viewport) -> Option<bool> {
    let parts = feature.split_whitespace().collect::<Vec<_>>();
    let length = |text: &str| media_length_px(text, viewport.initial_font_size);
    let dimension = |name: &str| match name {
        "width" => Some(viewport.width),
        "height" => viewport.height,
        _ => None,
    };
    let compare = |actual: f64, op: &str, bound: f64| match op {
        "<" => actual < bound,
        "<=" => actual <= bound,
        ">" => actual > bound,
        ">=" => actual >= bound,
        _ => false,
    };
    match parts.as_slice() {
        [name, op, bound] if matches!(*op, "<" | "<=" | ">" | ">=") => {
            Some(compare(dimension(name)?, op, length(bound)?))
        }
        [bound, op, name] if matches!(*op, "<" | "<=" | ">" | ">=") => {
            // In range syntax the operator faces the dimension: 400px <= width means width >= 400px.
            let reversed = match *op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                _ => "<=",
            };
            Some(compare(dimension(name)?, reversed, length(bound)?))
        }
        [lower, lower_op, name, upper_op, upper]
            if matches!(*lower_op, "<" | "<=") && matches!(*upper_op, "<" | "<=") =>
        {
            let actual = dimension(name)?;
            let lower = length(lower)?;
            let upper = length(upper)?;
            let lower_ok = if *lower_op == "<" {
                actual > lower
            } else {
                actual >= lower
            };
            let upper_ok = if *upper_op == "<" {
                actual < upper
            } else {
                actual <= upper
            };
            Some(lower_ok && upper_ok)
        }
        _ => None,
    }
}

fn media_feature_matches(feature: &str, viewport: Viewport) -> Option<bool> {
    let feature = feature.trim().to_ascii_lowercase();
    if let Some((name, raw_value)) = feature.split_once(':') {
        let name = name.trim();
        let value = raw_value.trim();
        if name == "prefers-color-scheme" {
            let wanted = match value {
                "light" => sm::ColorScheme::Light,
                "dark" => sm::ColorScheme::Dark,
                _ => return None,
            };
            return viewport
                .media
                .prefers_color_scheme
                .or(viewport.color_scheme)
                .map(|actual| actual == wanted);
        }
        let length = media_length_px(value, viewport.initial_font_size)?;
        let actual = if name.ends_with("width") || name == "width" {
            viewport.width
        } else if name.ends_with("height") || name == "height" {
            viewport.height?
        } else {
            return None;
        };
        return Some(match name {
            "min-width" | "min-height" => actual >= length,
            "max-width" | "max-height" => actual <= length,
            "width" | "height" => actual == length,
            _ => return None,
        });
    }
    media_range_feature(&feature, viewport)
}

/// Evaluate a bounded media-query subset exactly. Any unknown logic or feature makes the
/// whole query unresolved unless another comma alternative is already true.
pub(crate) fn media_query_matches(query: &str, viewport: Viewport) -> Option<bool> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return None;
    }
    let mut all_false = true;
    for alternative in query.split(',') {
        let mut alternative = alternative.trim();
        if alternative.is_empty() || alternative.starts_with("not ") {
            all_false = false;
            continue;
        }
        if let Some(rest) = alternative.strip_prefix("only ") {
            alternative = rest.trim();
        }
        for prefix in ["all and ", "screen and "] {
            if let Some(rest) = alternative.strip_prefix(prefix) {
                alternative = rest.trim();
            }
        }
        if matches!(alternative, "all" | "screen") {
            return Some(true);
        }
        let mut known = true;
        let mut matched = true;
        for term in alternative.split(" and ") {
            let term = term.trim();
            if term.is_empty() {
                known = false;
                break;
            }
            let Some(inner) = term
                .strip_prefix('(')
                .and_then(|term| term.strip_suffix(')'))
            else {
                known = false;
                break;
            };
            let Some(feature) = media_feature_matches(inner, viewport) else {
                known = false;
                break;
            };
            matched &= feature;
        }
        if known {
            if matched {
                return Some(true);
            }
        } else {
            all_false = false;
        }
    }
    all_false.then_some(false)
}

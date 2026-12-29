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

fn media_feature_matches(feature: &str, viewport: Viewport) -> Option<bool> {
    let query = format!("({feature})");
    let condition = dui_css::cascade::media_condition(&query);
    if condition.min_width.is_none()
        && condition.max_width.is_none()
        && condition.min_height.is_none()
        && condition.max_height.is_none()
        && condition.color_scheme.is_none()
    {
        return None;
    }
    match media_query_match(&condition, Some(viewport), viewport.color_scheme) {
        MediaQueryMatch::Matches => Some(true),
        MediaQueryMatch::DoesNotMatch => Some(false),
        MediaQueryMatch::Unknown => None,
    }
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
        if alternative.starts_with("not ") {
            let condition = dui_css::cascade::media_condition(alternative);
            match media_query_match(&condition, Some(viewport), viewport.color_scheme) {
                MediaQueryMatch::Matches => return Some(true),
                MediaQueryMatch::DoesNotMatch => {}
                MediaQueryMatch::Unknown => all_false = false,
            }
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

//! Media queries and style conditions evaluated in the viewport's environment.

use super::evidence::Tri;
use crate::options::{MediaEnvironment, Viewport};
use dui_core::source_model as sm;
use dui_css::evaluation::media_length_px;
use serde_json::Value;

/// Evaluate the media-type conjunct of a simple query for the screen medium used by
/// expansion. Media Queries 4 §3.1 makes every media type except `all` and `screen`
/// (including types a browser does not know) false on a screen. Queries whose top-level
/// logic the extractor could not represent stay unknown here.
fn screen_media_type_state(query: &str) -> Tri {
    let lower = query.trim().to_ascii_lowercase();
    if lower.is_empty()
        || lower.contains(',')
        || lower.contains(" or ")
        || lower.starts_with("not ")
    {
        return Tri::Maybe;
    }
    let query = lower
        .strip_prefix("only ")
        .map(str::trim_start)
        .unwrap_or(lower.as_str());
    if query.is_empty() || query.starts_with('(') {
        return Tri::Yes;
    }
    let end = query
        .find(|ch: char| ch.is_ascii_whitespace() || ch == '(')
        .unwrap_or(query.len());
    match &query[..end] {
        "all" | "screen" => Tri::Yes,
        _ => Tri::No,
    }
}

/// The stored cascade preserves legacy device features as unsupported tokens.
/// Only a selected output device can discharge a simple pixel comparison.
fn device_feature_matches(feature: &str, viewport: Option<Viewport>) -> Option<bool> {
    let (width, height) = viewport?.media.screen_size?;
    let (name, raw) = feature.strip_prefix("media-feature:")?.split_once(':')?;
    let name = name.trim();
    let value = raw.trim().strip_suffix("px")?;
    if !value.bytes().all(|b| b.is_ascii_digit() || b == b'.') || value.ends_with('.') {
        return None;
    }
    let threshold = value.parse::<f64>().ok().filter(|v| v.is_finite())?;
    let (op, axis) = name.split_once("device-")?;
    let actual = f64::from(match axis {
        "width" => width,
        "height" => height,
        _ => return None,
    });
    match op {
        "min-" => Some(actual >= threshold),
        "max-" => Some(actual <= threshold),
        "" => Some(actual == threshold),
        _ => None,
    }
}

/// Facts joined with `and`, and why the ones that are not known are not.
struct Conjunction {
    state: Tri,
    reasons: Vec<String>,
}

impl Conjunction {
    fn and(&mut self, state: Tri) {
        self.state = self.state.and(state);
    }

    fn require(&mut self, holds: Result<bool, String>) {
        let state = match holds {
            Ok(true) => Tri::Yes,
            Ok(false) => Tri::No,
            Err(reason) => {
                self.reasons.push(reason);
                Tri::Maybe
            }
        };
        self.and(state);
    }
}

/// Whether a media query holds in the viewport's environment, and why that is unknown.
pub(crate) fn media_state(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    let logic_evidence = format!("media-logic:{}", condition.query);
    if condition.unsupported == [logic_evidence.as_str()]
        && let Some(answer) = negated_feature_state(&condition.query, viewport, color_scheme)
            .or_else(|| negated_media_type_state(&condition.query))
            .or_else(|| query_list_state(condition, viewport, color_scheme))
    {
        return answer;
    }
    let initial_font_size = viewport.map_or(16.0, |viewport| viewport.initial_font_size);
    let mut all = Conjunction {
        state: Tri::Yes,
        reasons: Vec::new(),
    };
    all.and(screen_media_type_state(&condition.query));
    let width = viewport.map(|viewport| viewport.width);
    let height = viewport.and_then(|viewport| viewport.height);
    let limits = dui_css::cascade::media_limits(condition);
    let dimensions = [
        ("min-width", width),
        ("max-width", width),
        ("min-height", height),
        ("max-height", height),
    ];
    for ((name, actual), bounds) in dimensions.into_iter().zip(limits) {
        for (limit, strict) in bounds {
            all.require(within_limit(
                name,
                &limit,
                strict,
                actual,
                initial_font_size,
            ));
        }
    }
    require_media_environment(&mut all, condition, viewport.map(|viewport| viewport.media));
    for feature in &condition.boolean_features {
        let state = boolean_feature_state(feature, viewport);
        if state == Tri::Maybe {
            all.reasons
                .push(format!("boolean media feature `{feature}` is unknown"));
        }
        all.and(state);
        if all.state == Tri::No {
            return (Tri::No, all.reasons);
        }
    }
    if let Some(expected) = condition.color_scheme {
        all.require(
            viewport
                .and_then(|viewport| viewport.media.prefers_color_scheme)
                .or(color_scheme)
                .map(|actual| actual == expected)
                .ok_or_else(|| "document colour scheme is unproven".to_owned()),
        );
    }
    let mut unsupported = Vec::new();
    for item in &condition.unsupported {
        match device_feature_matches(item, viewport) {
            Some(true) => {}
            Some(false) => return (Tri::No, Vec::new()),
            None => unsupported.push(item.clone()),
        }
    }
    if !unsupported.is_empty() {
        // A proven-false conjunct falsifies the whole `and` query even when another
        // conjunct is unknown. Unknown top-level logic itself was not reduced to a
        // proven-false state above, so it still turns the query unknown here.
        all.require(Err(format!(
            "unsupported media evidence: {}",
            unsupported.join(", ")
        )));
    }
    (all.state, all.reasons)
}

/// Reuse the positive feature's typed bounds for both forms of negation.
/// Never invert a partial answer for a conjunction or an unsupported function.
fn negated_feature_state(
    query: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<(Tri, Vec<String>)> {
    let (prefix, rest) = query.split_once('(')?;
    let mut words = prefix.split_ascii_whitespace();
    if !words.next()?.eq_ignore_ascii_case("not") {
        return None;
    }
    let simple = words.clone().next().is_none();
    if !simple && !words.map(str::to_ascii_lowercase).eq(["all", "and"]) {
        return None;
    }
    let feature = rest.trim_end().strip_suffix(')')?;
    if feature.contains(['(', ')', ',']) {
        return None;
    }
    let single = dui_css::cascade::media_condition(&query[prefix.len()..]);
    let is_dimension = single.min_width.is_some()
        || single.max_width.is_some()
        || single.min_height.is_some()
        || single.max_height.is_some();
    let is_preference = single.color_scheme.is_some()
        || single.prefers_contrast.is_some()
        || single.forced_colors.is_some()
        || single.boolean_features == ["forced-colors"]
        || single.boolean_features == ["prefers-contrast"];
    (single.unsupported.is_empty() && (is_dimension || (simple && is_preference))).then(|| {
        let (state, evidence) = media_state(&single, viewport, color_scheme);
        (state.not(), evidence)
    })
}

/// A bare negated media type needs no viewport dimensions on screen.
fn negated_media_type_state(query: &str) -> Option<(Tri, Vec<String>)> {
    let mut words = query.split_ascii_whitespace();
    let (Some(negation), Some(medium), None) = (words.next(), words.next(), words.next()) else {
        return None;
    };
    if !negation.eq_ignore_ascii_case("not") {
        return None;
    }
    let state = match medium.to_ascii_lowercase().as_str() {
        "print" => Tri::Yes,
        "all" | "screen" => Tri::No,
        _ => return None,
    };
    Some((state, Vec::new()))
}

/// A comma joins complete queries with OR. Keep nested functions and unsupported logical
/// structure opaque. Evaluate each conjunct separately so repeated constraints on the same
/// axis cannot overwrite one another.
fn query_list_state(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<(Tri, Vec<String>)> {
    if !condition.query.contains(',') {
        return None;
    }
    let mut result = Tri::No;
    let mut reasons = Vec::new();
    for arm in condition.query.split(',').map(str::trim) {
        let normalized = arm
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        let features = [
            "only screen and ",
            "only all and ",
            "screen and ",
            "all and ",
        ]
        .iter()
        .find_map(|prefix| normalized.strip_prefix(prefix))
        .unwrap_or(&normalized);
        let mut state = Tri::Yes;
        for term in features.split(" and ") {
            let simple = term
                .strip_prefix('(')
                .and_then(|term| term.strip_suffix(')'))
                .is_some_and(|inner| !inner.contains(['(', ')']) && !inner.trim().is_empty());
            if !simple {
                return Some((Tri::Maybe, condition.unsupported.clone()));
            }
            let feature = dui_css::cascade::media_condition(term);
            let (part, evidence) = media_state(&feature, viewport, color_scheme);
            state = state.and(part);
            reasons.extend(evidence);
        }
        result = result.or(state);
    }
    if result != Tri::Maybe {
        reasons.clear();
    }
    Some((result, reasons))
}

/// Whether `actual` is within the `min-` or `max-` limit `name`.
fn within_limit(
    name: &str,
    limit: &sm::Length,
    strict: bool,
    actual: Option<f64>,
    initial_font_size: f64,
) -> Result<bool, String> {
    let (side, axis) = name.split_at("min-".len());
    let actual = actual.ok_or_else(|| format!("viewport {axis} is not available"))?;
    let limit = media_length_px(limit, initial_font_size)
        .ok_or_else(|| format!("media {name} unit is not compile-time evidence"))?;
    Ok(dui_css::evaluation::media_limit_matches(
        actual,
        limit,
        side == "min-",
        strict,
    ))
}

/// The features of the output device and of the user's preferences.
fn require_media_environment(
    all: &mut Conjunction,
    condition: &sm::BuiltCssMediaCondition,
    media: Option<MediaEnvironment>,
) {
    let hover = condition
        .hover
        .map(|expected| media.map(|media| media.hover == expected));
    let pointer = condition
        .pointer
        .map(|expected| media.map(|media| media.pointer == expected));
    let contrast = condition
        .prefers_contrast
        .map(|expected| media.map(|media| media.prefers_contrast == expected));
    let forced_colors = condition
        .forced_colors
        .map(|expected| media.map(|media| media.forced_colors == expected));
    let reduced_motion = condition
        .prefers_reduced_motion
        .map(|expected| media.map(|media| media.prefers_reduced_motion == expected));
    for (name, holds) in [
        ("hover", hover),
        ("pointer", pointer),
        ("prefers-contrast", contrast),
        ("forced-colors", forced_colors),
        ("reduced-motion", reduced_motion),
    ] {
        if let Some(holds) = holds {
            all.require(holds.ok_or_else(|| format!("media {name} environment is not available")));
        }
    }
}

impl MediaEnvironment {
    /// Boolean context for a discrete feature of this device or user. A feature
    /// outside this set needs other evidence, such as the dimensions of a window.
    pub fn matches_bare_feature(self, feature: &str) -> Option<bool> {
        match feature {
            "prefers-color-scheme" => Some(true),
            "hover" => Some(self.hover != sm::MediaHover::None),
            "pointer" => Some(self.pointer != sm::MediaPointer::None),
            "forced-colors" => Some(self.forced_colors == sm::MediaForcedColors::Active),
            "prefers-contrast" => Some(self.prefers_contrast != sm::MediaContrast::NoPreference),
            "prefers-reduced-motion" => {
                Some(self.prefers_reduced_motion == sm::MediaReducedMotion::Reduce)
            }
            _ => None,
        }
    }
}

/// A feature written without a value holds when its value is not zero or `none`.
fn boolean_feature_state(feature: &str, viewport: Option<Viewport>) -> Tri {
    let holds = match feature {
        // Both schemes are truthy even without a selected preference.
        "prefers-color-scheme" if viewport.is_none() => Some(true),
        "width" => viewport.map(|v| v.width > 0.0),
        "height" => viewport.and_then(|v| v.height).map(|height| height > 0.0),
        _ => viewport.and_then(|v| v.media.matches_bare_feature(feature)),
    };
    match holds {
        Some(true) => Tri::Yes,
        Some(false) => Tri::No,
        None => Tri::Maybe,
    }
}

pub(super) fn style_condition_state(
    condition: Option<&sm::Condition>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Tri {
    let Some(condition) = condition else {
        return Tri::Yes;
    };
    // A highlight style applies to part of the text, never to the element itself.
    if condition.highlight.is_some() {
        return Tri::No;
    }
    let mut state = Tri::Yes;
    if let Some(interaction) = condition.interaction {
        state = state.and(match interaction {
            sm::Interaction::Hover | sm::Interaction::Pressed => Tri::No,
            sm::Interaction::Focus | sm::Interaction::Disabled => Tri::Maybe,
        });
    }
    if let Some(expr) = &condition.expr {
        let expr_state = match expr {
            sm::Expr::Literal { value } => match &condition.equals {
                Some(expected) => {
                    if value == expected {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }
                None => match value {
                    Value::Bool(true) => Tri::Yes,
                    Value::Bool(false) => Tri::No,
                    _ => Tri::Maybe,
                },
            },
            _ => Tri::Maybe,
        };
        state = state.and(expr_state);
    } else if condition.equals.is_some() {
        state = state.and(Tri::Maybe);
    }
    if let Some(expected) = condition.color_scheme {
        state = state.and(match color_scheme {
            Some(actual) if actual == expected => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Maybe,
        });
    }
    let initial_font_size = viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    for (bound, is_min) in [(&condition.min_width, true), (&condition.max_width, false)] {
        let Some(bound) = bound else {
            continue;
        };
        let bound_state = match (viewport, media_length_px(bound, initial_font_size)) {
            (Some(viewport), Some(px)) => {
                let matched = if is_min {
                    viewport.width >= px
                } else {
                    viewport.width <= px
                };
                if matched { Tri::Yes } else { Tri::No }
            }
            _ => Tri::Maybe,
        };
        state = state.and(bound_state);
    }
    state
}

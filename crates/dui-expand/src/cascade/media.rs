//! Media queries and style conditions evaluated in the viewport's environment.

use super::evidence::Tri;
use crate::options::Viewport;
use dui_core::source_model as sm;
use serde_json::Value;

fn length_px(length: &sm::Length, initial_font_size: f64) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(length.value),
        sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(length.value * initial_font_size),
        _ => None,
    }
}

fn width_query_state(
    query: &str,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<Tri> {
    // A negated media type inverts the whole query. Accept a single
    // parenthesized legacy width feature, never a prefix of a conjunction.
    if let Some((prefix, feature)) = query.split_once('(')
        && prefix
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .eq(["not", "all", "and"].map(String::from))
        && let Some((name, value)) = feature.trim_end().strip_suffix(')')?.split_once(':')
    {
        let min = match name.trim().to_ascii_lowercase().as_str() {
            "min-width" => true,
            "max-width" => false,
            _ => return None,
        };
        let length = dui_css::value::numeric_length(&value.to_ascii_lowercase())?;
        let px = length_px(&length, initial_font_size).filter(|v| v.is_finite())?;
        return Some(match viewport {
            None => Tri::Maybe,
            Some(v) if (min && v.width < px) || (!min && v.width > px) => Tri::Yes,
            Some(_) => Tri::No,
        });
    }
    let compact = query
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    let (negated, compact) = if let Some(rest) = compact.strip_prefix("notalland") {
        (true, rest)
    } else if let Some(rest) = compact.strip_prefix("alland") {
        (false, rest)
    } else {
        (false, compact.as_str())
    };
    let legacy_inner = compact
        .strip_prefix("not(")
        .and_then(|rest| rest.strip_suffix(')'));
    let (negated, compact) = if let Some(inner) = legacy_inner {
        (!negated, inner)
    } else {
        (negated, compact)
    };
    let (operator, value_text) = if let Some(inner) = compact
        .strip_prefix("(width")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        if let Some(rest) = inner.strip_prefix(">=") {
            (">=", rest)
        } else if let Some(rest) = inner.strip_prefix("<=") {
            ("<=", rest)
        } else if let Some(rest) = inner.strip_prefix('>') {
            (">", rest)
        } else {
            ("<", inner.strip_prefix('<')?)
        }
    } else if let Some(rest) = compact.strip_prefix("min-width:") {
        (">=", rest)
    } else {
        ("<=", compact.strip_prefix("max-width:")?)
    };
    let unit = if value_text.ends_with("rem") {
        sm::LengthUnit::Rem
    } else if value_text.ends_with("em") {
        sm::LengthUnit::Em
    } else if value_text.ends_with("px") {
        sm::LengthUnit::Px
    } else {
        return None;
    };
    let digits = value_text
        .trim_end_matches("rem")
        .trim_end_matches("em")
        .trim_end_matches("px");
    let value = digits.parse::<f64>().ok()?;
    let length = sm::Length { value, unit };
    let px = length_px(&length, initial_font_size)?;
    let mut state = if let Some(viewport) = viewport {
        let matched = match operator {
            ">=" => viewport.width >= px,
            "<=" => viewport.width <= px,
            ">" => viewport.width > px,
            _ => viewport.width < px,
        };
        if matched { Tri::Yes } else { Tri::No }
    } else {
        Tri::Maybe
    };
    if negated {
        state = state.not();
    }
    Some(state)
}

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

pub(crate) fn media_state(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    // Only negate one complete preference feature. Do not reverse a
    // partial result for compound or unsupported media logic.
    if condition.unsupported == [format!("media-logic:{}", condition.query)]
        && let Some((negation, arm)) = condition.query.trim().split_once(char::is_whitespace)
        && negation.eq_ignore_ascii_case("not")
        && let Some(inner) = arm
            .trim()
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
        && !inner.contains(['(', ')', ','])
    {
        let single = dui_css::cascade::media_condition(arm.trim());
        if single.unsupported.is_empty()
            && (single.color_scheme.is_some()
                || single.prefers_contrast.is_some()
                || single.forced_colors.is_some()
                || single.boolean_features == ["forced-colors"]
                || single.boolean_features == ["prefers-contrast"])
        {
            let (state, evidence) = media_state(&single, viewport, color_scheme);
            return (state.not(), evidence);
        }
    }
    // A bare negated media type needs no viewport dimensions on screen.
    if condition.unsupported == [format!("media-logic:{}", condition.query)] {
        let mut words = condition.query.split_ascii_whitespace();
        if let (Some(negation), Some(medium), None) = (words.next(), words.next(), words.next())
            && negation.eq_ignore_ascii_case("not")
        {
            match medium.to_ascii_lowercase().as_str() {
                "print" => return (Tri::Yes, Vec::new()),
                "all" | "screen" => return (Tri::No, Vec::new()),
                _ => {}
            }
        }
    }
    // A comma joins complete queries with OR. Keep nested functions and
    // unsupported logical structure opaque. Evaluate each conjunct separately
    // so repeated constraints on the same axis cannot overwrite one another.
    if condition.query.contains(',')
        && condition.unsupported == [format!("media-logic:{}", condition.query)]
    {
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
                let Some(inner) = term.strip_prefix('(').and_then(|s| s.strip_suffix(')')) else {
                    return (Tri::Maybe, condition.unsupported.clone());
                };
                if inner.contains(['(', ')']) || inner.trim().is_empty() {
                    return (Tri::Maybe, condition.unsupported.clone());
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
        return (result, reasons);
    }
    let media_type = screen_media_type_state(&condition.query);
    let mut state = Tri::Yes;
    let mut reasons = Vec::new();
    let initial_font_size = viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    let parsed_width = width_query_state(&condition.query, viewport, initial_font_size);
    // `not` negates the whole query, not only its media type. When the width parser can
    // evaluate that negated query, its result already includes the type fact; applying the
    // conservative type-only answer as another conjunct would erase that proof.
    let apply_media_type = parsed_width.is_none()
        || !condition
            .query
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("not ");
    if apply_media_type {
        state = state.and(media_type);
    }
    if let Some(width_state) = parsed_width {
        state = state.and(width_state);
    } else {
        if let Some(min) = &condition.min_width {
            if let Some(viewport) = viewport {
                match length_px(min, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width >= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media min-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
        if let Some(max) = &condition.max_width {
            if let Some(viewport) = viewport {
                match length_px(max, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width <= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media max-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
    }
    if let Some(min) = &condition.min_height {
        if let Some(viewport) = viewport {
            match viewport.height {
                Some(height) => match length_px(min, viewport.initial_font_size) {
                    Some(px) => state = state.and(if height >= px { Tri::Yes } else { Tri::No }),
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media min-height unit is not compile-time evidence".into());
                    }
                },
                None => {
                    state = state.and(Tri::Maybe);
                    reasons.push("viewport height is not available".into());
                }
            }
        } else {
            state = state.and(Tri::Maybe);
            reasons.push("viewport height is not available".into());
        }
    }
    if let Some(max) = &condition.max_height {
        if let Some(viewport) = viewport {
            match viewport.height {
                Some(height) => match length_px(max, viewport.initial_font_size) {
                    Some(px) => state = state.and(if height <= px { Tri::Yes } else { Tri::No }),
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media max-height unit is not compile-time evidence".into());
                    }
                },
                None => {
                    state = state.and(Tri::Maybe);
                    reasons.push("viewport height is not available".into());
                }
            }
        } else {
            state = state.and(Tri::Maybe);
            reasons.push("viewport height is not available".into());
        }
    }
    if let Some(expected) = condition.hover {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.hover == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media hover environment is not available".into());
            }
        }
    }
    if let Some(expected) = condition.pointer {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.pointer == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media pointer environment is not available".into());
            }
        }
    }
    for (name, selected) in [
        (
            "prefers-contrast",
            condition
                .prefers_contrast
                .map(|expected| viewport.map(|v| v.media.prefers_contrast == expected)),
        ),
        (
            "forced-colors",
            condition
                .forced_colors
                .map(|expected| viewport.map(|v| v.media.forced_colors == expected)),
        ),
    ] {
        let Some(selected) = selected else { continue };
        state = state.and(match selected {
            Some(true) => Tri::Yes,
            Some(false) => Tri::No,
            None => {
                reasons.push(format!("media {name} environment is not available"));
                Tri::Maybe
            }
        });
    }
    if let Some(expected) = condition.prefers_reduced_motion {
        match viewport {
            Some(viewport) => {
                state = state.and(if viewport.media.prefers_reduced_motion == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("media reduced-motion environment is not available".into());
            }
        }
    }
    for feature in &condition.boolean_features {
        let boolean_state =
            match feature.as_str() {
                "width" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.width > 0.0 {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "height" => viewport.map_or(Tri::Maybe, |viewport| {
                    viewport.height.map_or(Tri::Maybe, |height| {
                        if height > 0.0 { Tri::Yes } else { Tri::No }
                    })
                }),
                "hover" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.hover != sm::MediaHover::None {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "pointer" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.pointer != sm::MediaPointer::None {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "forced-colors" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.forced_colors == sm::MediaForcedColors::Active {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                "prefers-contrast" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.prefers_contrast == sm::MediaContrast::NoPreference {
                        Tri::No
                    } else {
                        Tri::Yes
                    }
                }),
                "prefers-reduced-motion" => viewport.map_or(Tri::Maybe, |viewport| {
                    if viewport.media.prefers_reduced_motion == sm::MediaReducedMotion::Reduce {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }),
                // Both defined prefers-color-scheme values are truthy in boolean context.
                "prefers-color-scheme" => Tri::Yes,
                _ => Tri::Maybe,
            };
        if boolean_state == Tri::Maybe {
            reasons.push(format!("boolean media feature `{feature}` is unknown"));
        }
        state = state.and(boolean_state);
        if state == Tri::No {
            return (Tri::No, reasons);
        }
    }
    if let Some(expected) = condition.color_scheme {
        match viewport
            .and_then(|v| v.media.prefers_color_scheme)
            .or(color_scheme)
        {
            Some(actual) => {
                state = state.and(if actual == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("document colour scheme is unproven".into());
            }
        }
    }
    let logic_evidence = format!("media-logic:{}", condition.query);
    let mut unsupported = Vec::new();
    for item in &condition.unsupported {
        if parsed_width.is_some() && *item == logic_evidence {
            continue;
        }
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
        if state != Tri::No {
            state = state.and(Tri::Maybe);
        }
        reasons.push(format!(
            "unsupported media evidence: {}",
            unsupported.join(", ")
        ));
    }
    (state, reasons)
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
        let bound_state = match (viewport, length_px(bound, initial_font_size)) {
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

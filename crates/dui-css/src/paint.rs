//! SVG 2 §13 "Painting" fill and stroke values, parsed into the platform-neutral
//! vector-paint vocabulary of the union model.
//!
//! The parser is deliberately bounded: `<url>` paint server references and the
//! `context-fill`/`context-stroke` marker context paints are valid SVG the model does
//! not represent, so they stay unresolved with a precise reason instead of dropping the
//! paint or guessing the referenced server. Unitless numbers convert to absolute
//! user-unit lengths exactly as the SVG 2 computed-value rules require; in the SVG user
//! coordinate system one user unit is one CSS px, so the conversion is lossless.

use crate::css_text::css_wide_keyword;
use dui_core::source_model::{self as m, StyleValue as V};

fn unresolved(text: &str, reason: &str) -> V {
    V::Unresolved {
        text: text.into(),
        reason: reason.into(),
        refinement: None,
    }
}

const PAINT_SERVER_REASON: &str =
    "SVG paint server references (url() to a gradient or pattern) are not modeled";
const CONTEXT_PAINT_REASON: &str =
    "SVG context-fill and context-stroke require a marker context the model does not represent";

fn numeric_length(raw: &str) -> Option<m::Length> {
    crate::value::numeric_length(raw)
        .or_else(|| crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new()))
}

/// One stroke length in the SVG length grammar shared by stroke-width, stroke-dashoffset
/// and the dash array entries: a length-percentage or a unitless number. Numbers are
/// user units and convert to absolute lengths at computed-value time (SVG 2 §13.5.3);
/// zero converts the same way, because the SVG length grammar has no unitless-zero
/// special case separate from other numbers.
fn stroke_length(raw: &str) -> Option<m::Length> {
    let trimmed = raw.trim();
    if let Some(length) = numeric_length(trimmed) {
        return Some(length);
    }
    if let Ok(value) = trimmed.parse::<f64>()
        && value.is_finite()
    {
        return Some(m::Length {
            value,
            unit: m::LengthUnit::Px,
        });
    }
    if let Some(crate::evaluation::CalcValue::Number(value)) =
        crate::evaluation::calc_value(trimmed, &std::collections::BTreeMap::new())
        && value.is_finite()
    {
        return Some(m::Length {
            value,
            unit: m::LengthUnit::Px,
        });
    }
    None
}

/// SVG 2 §13.2 `<paint>`: `none | <color> | <url> [none | <color>]? | context-fill |
/// context-stroke`. Solid colors and `none` are the representable paints; `currentcolor`
/// stays its lowercase keyword for the expansion's color-cascade resolution. A paint
/// server reference never becomes a guessed color, even when it carries a fallback:
/// whether the reference resolves decides whether the fallback applies, and the model
/// represents no paint server to decide it with.
pub fn paint_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "none" {
        return V::Keyword {
            value: "none".into(),
        };
    }
    if lower == "currentcolor" {
        return V::Keyword {
            value: "currentcolor".into(),
        };
    }
    if lower == "context-fill" || lower == "context-stroke" {
        return unresolved(trimmed, CONTEXT_PAINT_REASON);
    }
    if lower.starts_with("url(") {
        return unresolved(trimmed, PAINT_SERVER_REASON);
    }
    if let Some(value) = crate::value::color(trimmed) {
        return value;
    }
    // Color functions the bounded color parser cannot evaluate (for example a
    // relative color or an unmodeled color space) are still paint syntax, so they are
    // unresolved paint rather than an untyped string.
    if lower.contains('(') && lower.ends_with(')') {
        return unresolved(trimmed, "Cannot evaluate the paint color function locally");
    }
    unresolved(trimmed, "Unsupported SVG paint value")
}

/// SVG 2 §13.5.3 stroke-width and §13.5.6 stroke-dashoffset: one length or number.
/// A negative width is invalid in the reference grammar; it stays unresolved here so
/// no thinner stroke is invented. The dash offset sign is meaningful and kept.
pub fn stroke_width_or_offset_value(raw: &str, nonnegative: bool) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    if let Some(length) = stroke_length(trimmed) {
        if nonnegative && length.value < 0.0 {
            return unresolved(trimmed, "Unsupported SVG stroke length value");
        }
        return V::Length {
            value: length.value,
            unit: length.unit,
        };
    }
    let Ok(expression) = crate::math::length_expression(trimmed) else {
        return unresolved(trimmed, "Unsupported SVG stroke length value");
    };
    // CSS Values 4 §10.12 checks the range of a math function after
    // calculation. Offsets keep their sign.
    let expression = if nonnegative {
        m::LengthExpressionNode::Max {
            values: vec![
                m::LengthExpressionNode::dimension(0.0, m::LengthUnit::Px),
                expression,
            ],
        }
    } else {
        expression
    };
    V::LengthExpression { expression }
}

/// SVG 2 §13.5.4 stroke-linecap.
pub fn stroke_linecap_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "butt" | "round" | "square") {
        return V::Keyword { value: lower };
    }
    unresolved(raw.trim(), "Unsupported stroke-linecap value")
}

/// SVG 2 §13.5.5 stroke-linejoin. The level-3 `arcs`, `crop` and `miter-clip` joins
/// have no reference-engine behavior to measure against, so they stay unresolved
/// rather than approximating the SVG 2 three-keyword grammar.
pub fn stroke_linejoin_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "miter" | "round" | "bevel") {
        return V::Keyword { value: lower };
    }
    unresolved(raw.trim(), "Unsupported stroke-linejoin value")
}

/// SVG 2 §13.5.5 stroke-miterlimit: a number; negative values are invalid in the
/// reference grammar.
pub fn stroke_miterlimit_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let value = trimmed.parse::<f64>().ok().or_else(|| {
        match crate::evaluation::calc_value(trimmed, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
            _ => None,
        }
    });
    match value {
        Some(value) if value.is_finite() && value >= 0.0 => V::Number { value },
        _ => unresolved(trimmed, "Unsupported stroke-miterlimit value"),
    }
}

/// CSS Color 4 §opacity, and SVG 2 §13.4.3 and §13.5.2 fill-opacity and stroke-opacity
/// (`<'opacity'>`): a number clamped to [0, 1] at computed-value time. A percentage is the
/// number divided by 100.
pub fn opacity_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let value = if let Some(percent) = trimmed.strip_suffix('%') {
        percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value / 100.0)
    } else {
        trimmed.parse::<f64>().ok().or_else(|| {
            match crate::evaluation::calc_value(trimmed, &std::collections::BTreeMap::new()) {
                Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
                Some(crate::evaluation::CalcValue::Length(m::Length {
                    value,
                    unit: m::LengthUnit::Percent,
                })) => Some(value / 100.0),
                _ => None,
            }
        })
    };
    match value {
        Some(value) if value.is_finite() => V::Number {
            value: value.clamp(0.0, 1.0),
        },
        _ => unresolved(trimmed, "Unsupported opacity value"),
    }
}

/// SVG 2 §13.5.6 stroke-dasharray: `none` or a comma-or-space separated list of
/// lengths and numbers. The list is the written pattern; the even-count doubling is a
/// painting-time repetition. A negative or untypable entry invalidates the whole list
/// in the reference grammar, so the value stays unresolved rather than dropping entries.
pub fn stroke_dasharray_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return V::Keyword {
            value: "none".into(),
        };
    }
    // Entries separate on commas, whitespace, or both; a comma with no entry either
    // side invalidates the list.
    let mut entries = Vec::new();
    let mut invalid = trimmed.is_empty();
    for part in trimmed.split([',', ' ', '\t', '\n', '\r', '\x0c']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match stroke_length(part) {
            Some(length) if length.value >= 0.0 => entries.push(length.into()),
            _ => {
                invalid = true;
                break;
            }
        }
    }
    if invalid || entries.is_empty() {
        return unresolved(trimmed, "Unsupported stroke-dasharray value");
    }
    // A repeated comma or a trailing comma leaves an empty segment in the middle of
    // the list; the whitespace split above cannot tell it from valid separation, so
    // check the comma structure exactly.
    let mut comma_segments = trimmed.split(',');
    if comma_segments.any(|segment| segment.trim().is_empty()) {
        return unresolved(trimmed, "Unsupported stroke-dasharray value");
    }
    V::DashPattern { dashes: entries }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_none_and_color_and_currentcolor() {
        assert_eq!(
            paint_value("none"),
            V::Keyword {
                value: "none".into()
            }
        );
        assert_eq!(
            paint_value("currentColor"),
            V::Keyword {
                value: "currentcolor".into()
            }
        );
        assert!(matches!(paint_value("#0080ff"), V::Color { .. }));
        assert!(matches!(paint_value("red"), V::Color { .. }));
    }

    #[test]
    fn paint_servers_and_context_stay_unresolved() {
        let V::Unresolved { reason, .. } = paint_value("url(#grad)") else {
            panic!("expected unresolved");
        };
        assert_eq!(reason, PAINT_SERVER_REASON);
        let V::Unresolved { reason, .. } = paint_value("url(#grad) red") else {
            panic!("expected unresolved");
        };
        assert_eq!(reason, PAINT_SERVER_REASON);
        let V::Unresolved { reason, .. } = paint_value("context-fill") else {
            panic!("expected unresolved");
        };
        assert_eq!(reason, CONTEXT_PAINT_REASON);
    }

    #[test]
    fn stroke_width_numbers_convert_to_user_unit_lengths() {
        assert_eq!(
            stroke_width_or_offset_value("2", true),
            V::Length {
                value: 2.0,
                unit: m::LengthUnit::Px
            }
        );
        assert!(matches!(
            stroke_width_or_offset_value("10%", true),
            V::Length {
                unit: m::LengthUnit::Percent,
                ..
            }
        ));
        assert!(matches!(
            stroke_width_or_offset_value("-1px", true),
            V::Unresolved { .. }
        ));
        assert!(matches!(
            stroke_width_or_offset_value("-1px", false),
            V::Length { .. }
        ));
    }

    #[test]
    fn dasharray_splits_commas_and_whitespace() {
        let V::DashPattern { dashes } = stroke_dasharray_value("2 4") else {
            panic!("expected dashes");
        };
        assert_eq!(dashes.len(), 2);
        let V::DashPattern { dashes } = stroke_dasharray_value("2px, 4%,1") else {
            panic!("expected dashes");
        };
        assert_eq!(dashes.len(), 3);
        assert!(matches!(stroke_dasharray_value("none"), V::Keyword { .. }));
        assert!(matches!(
            stroke_dasharray_value("2,,4"),
            V::Unresolved { .. }
        ));
        assert!(matches!(
            stroke_dasharray_value("2 -4"),
            V::Unresolved { .. }
        ));
    }

    #[test]
    fn opacity_clamps_to_zero_one() {
        assert_eq!(opacity_value("50%"), V::Number { value: 0.5 });
        assert_eq!(opacity_value("1.5"), V::Number { value: 1.0 });
        assert_eq!(opacity_value("-0.5"), V::Number { value: 0.0 });
    }
}

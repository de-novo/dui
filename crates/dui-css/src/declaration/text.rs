//! Spacing, indentation and wrapping of text.

use super::keyword::keyword_value;
use super::text_indent::text_indent_value;
use crate::css_text::css_wide_keyword;
use crate::value::length;
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleValue as V};

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "white-space" => (
            P::WhiteSpace,
            css_wide_keyword(raw)
                .or_else(|| crate::value::white_space::parse(raw))
                .map(|value| V::Keyword {
                    value: value.to_owned(),
                }),
        ),
        "text-shadow" => (
            P::TextShadow,
            css_wide_keyword(raw)
                .map(|keyword| V::Keyword {
                    value: keyword.to_owned(),
                })
                .or_else(|| crate::evaluation::text_shadow(raw)),
        ),
        "word-spacing" => (P::WordSpacing, crate::value::word_spacing(raw)),
        "letter-spacing" => (P::LetterSpacing, crate::value::letter_spacing(raw)),
        "line-height" => (P::LineHeight, crate::value::line_height(raw)),
        "text-indent" => (P::TextIndent, Some(text_indent_value(raw))),
        "text-wrap-style" => (
            P::LineBreakStrategy,
            keyword_value(
                raw,
                &[
                    ("auto", "greedy"),
                    // CSS Text 4 §6.2: `stable` differs from `auto` only while text is
                    // edited, so a static line layout is the greedy one.
                    ("stable", "greedy"),
                    ("balance", "balance"),
                    ("pretty", "pretty"),
                ],
            ),
        ),
        "tab-size" => {
            let trimmed = raw.trim();
            let parsed = if let Ok(value) = trimmed.parse::<f64>()
                && value.is_finite()
                && value >= 0.0
            {
                Some(V::Number { value })
            } else {
                length(trimmed).filter(|v| match v {
                    V::Length { value, unit } => {
                        value.is_finite() && *value >= 0.0 && *unit != LengthUnit::Percent
                    }
                    V::Clamp {
                        min,
                        preferred,
                        max,
                    } => {
                        min.value >= 0.0
                            && preferred.value >= 0.0
                            && max.value >= 0.0
                            && min.unit != LengthUnit::Percent
                            && preferred.unit != LengthUnit::Percent
                            && max.unit != LengthUnit::Percent
                    }
                    _ => false,
                })
            };
            (P::TabSize, parsed)
        }
        _ => return None,
    })
}

//! `zoom`.

use crate::css_text::css_wide_keyword;
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// CSS Viewport 1 §zoom. Percentages compute to the equivalent number, the
/// web-compatibility zero computes as one, and `normal` computes to one under the
/// CSSWG resolution. `reset` is not part of the standardized property and is not
/// supported by current engines.
pub(super) fn zoom_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "normal" {
        return V::Number { value: 1.0 };
    }
    if lower == "reset" {
        return V::Unresolved {
            text: raw.into(),
            reason: "zoom reset is not part of the standardized CSS zoom property".into(),
            refinement: None,
        };
    }
    let factor = if lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
    {
        match crate::evaluation::calc_value(&lower, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
            Some(crate::evaluation::CalcValue::Length(length))
                if length.unit == m::LengthUnit::Percent =>
            {
                Some(length.value / 100.0)
            }
            Some(crate::evaluation::CalcValue::Length(_)) | None => None,
        }
    } else if let Some(percent) = trimmed.strip_suffix('%') {
        percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value / 100.0)
    } else {
        trimmed.parse::<f64>().ok()
    };
    match factor {
        Some(value) if value.is_finite() && value > 0.0 => V::Number { value },
        Some(0.0) => V::Number { value: 1.0 },
        Some(value) if value.is_finite() && value < 0.0 => V::Unresolved {
            text: raw.into(),
            reason: "Negative zoom factors are illegal".into(),
            refinement: None,
        },
        _ => V::Unresolved {
            text: raw.into(),
            reason: "Unsupported zoom value".into(),
            refinement: None,
        },
    }
}

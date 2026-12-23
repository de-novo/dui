//! `text-indent`.

use super::grid::numeric_or_calc_length;
use crate::css_text::css_wide_keyword;
use crate::value::length;
use dui_core::source_model::StyleValue as V;

pub(super) fn length_or_calc(raw: &str) -> Option<V> {
    length(raw).or_else(|| {
        numeric_or_calc_length(raw).map(|length| V::Length {
            value: length.value,
            unit: length.unit,
        })
    })
}

/// CSS Text 3 §8.1. The model carries the length-percentage exactly, but has no
/// representation for the hanging or each-line line-selection modifiers.
pub(super) fn text_indent_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(parts) = crate::value::css_components(raw) else {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    };
    let mut length = None;
    let mut modifiers = false;
    let mut invalid = parts.is_empty();
    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "hanging" | "each-line" => modifiers = true,
            _ if length.is_none() => {
                length = length_or_calc(part);
                invalid |= length.is_none();
            }
            _ => invalid = true,
        }
    }
    if invalid {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    }
    let Some(length) = length else {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    };
    if modifiers {
        return V::Unresolved {
            text: raw.into(),
            reason: "text-indent hanging or each-line line selection is not representable".into(),
            refinement: None,
        };
    }
    length
}

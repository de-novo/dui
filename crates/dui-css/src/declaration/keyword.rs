//! Keyword values and the CSS-wide keywords.

use crate::css_text::css_wide_keyword;
use dui_core::source_model::StyleValue as V;

pub(super) fn keyword_value(raw: &str, values: &[(&str, &str)]) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword {
            value: keyword.to_owned(),
        });
    }
    let lower = raw.trim().to_ascii_lowercase();
    values
        .iter()
        .find(|(css, _)| *css == lower)
        .map(|(_, model)| V::Keyword {
            value: (*model).into(),
        })
}

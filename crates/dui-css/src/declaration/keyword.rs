//! Keyword values and the CSS-wide keywords.

use dui_core::source_model::StyleValue as V;

pub(super) fn css_wide_keyword(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial".into()),
        "inherit" => Some("inherit".into()),
        "unset" => Some("unset".into()),
        "revert" => Some("revert".into()),
        "revert-layer" => Some("revert-layer".into()),
        _ => None,
    }
}

pub(super) fn keyword_value(raw: &str, values: &[(&str, &str)]) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword { value: keyword });
    }
    let lower = raw.trim().to_ascii_lowercase();
    values
        .iter()
        .find(|(css, _)| *css == lower)
        .map(|(_, model)| V::Keyword {
            value: (*model).into(),
        })
}

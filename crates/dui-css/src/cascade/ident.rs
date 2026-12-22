//! CSS-wide keywords and container names.

use crate::syntax::{is_css_ident_with_escapes, unescape_css};

pub(crate) fn css_wide_keyword(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial"),
        "inherit" => Some("inherit"),
        "unset" => Some("unset"),
        "revert" => Some("revert"),
        "revert-layer" => Some("revert-layer"),
        _ => None,
    }
}

pub(super) fn container_name_ident(raw: &str) -> Option<String> {
    if !is_css_ident_with_escapes(raw) {
        return None;
    }
    let decoded = unescape_css(raw);
    let lower = decoded.to_ascii_lowercase();
    (!matches!(
        lower.as_str(),
        "none"
            | "and"
            | "not"
            | "or"
            | "default"
            | "initial"
            | "inherit"
            | "unset"
            | "revert"
            | "revert-layer"
    ))
    .then_some(decoded)
}

//! Served-content-type facts and the browser stylesheet response decision.

use dui_core::html_parser::HtmlDocumentMode;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

fn served_content_types() -> &'static BTreeMap<String, String> {
    static TABLE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str::<serde_json::Value>(include_str!(
            "../../../rules/served-content-types.v1.json"
        ))
        .ok()
        .and_then(|value| {
            value.get("extensions")?.as_object().map(|extensions| {
                extensions
                    .iter()
                    .filter_map(|(extension, content_type)| {
                        content_type
                            .as_str()
                            .map(|content_type| (extension.clone(), content_type.to_owned()))
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
    })
}

/// The content type dui serves a local file with, keyed by its lower-case extension.
pub fn served_content_type(path: &str) -> Option<&'static str> {
    let extension = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    served_content_types()
        .get(&format!(".{extension}"))
        .map(String::as_str)
}

fn mime_essence(content_type: &str) -> &str {
    content_type
        .split(';')
        .next()
        .unwrap_or(content_type)
        .trim()
}

/// A browser decision for a response requested as a stylesheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StylesheetResponseDecision {
    Accepted {
        content_type: String,
    },
    Refused {
        content_type: String,
        reason: String,
    },
    Unknown {
        content_type: Option<String>,
        reason: String,
    },
}

impl StylesheetResponseDecision {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted { .. })
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Accepted { .. } => None,
            Self::Refused { reason, .. } | Self::Unknown { reason, .. } => Some(reason),
        }
    }

    pub fn content_type(&self) -> Option<&str> {
        match self {
            Self::Accepted { content_type } | Self::Refused { content_type, .. } => {
                Some(content_type)
            }
            Self::Unknown { content_type, .. } => content_type.as_deref(),
        }
    }
}

/// HTML "process the linked resource" for a stylesheet: a non-CSS response is refused,
/// except that a quirks-mode document applies a same-origin response of any type. Every
/// local file this extractor serves is same-origin. Unknown input stays unknown rather
/// than becoming either fact.
pub fn stylesheet_response_decision(
    file: &str,
    href: &str,
    document_mode: Option<HtmlDocumentMode>,
) -> StylesheetResponseDecision {
    let Some(content_type) = served_content_type(file) else {
        let name = Path::new(file)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(file);
        return StylesheetResponseDecision::Unknown {
            content_type: None,
            reason: format!(
                "stylesheet {href} is served from {name} without a known content type, so whether a browser applies it is unproven"
            ),
        };
    };
    if mime_essence(content_type).eq_ignore_ascii_case("text/css") {
        return StylesheetResponseDecision::Accepted {
            content_type: content_type.to_owned(),
        };
    }
    let Some(mode) = document_mode else {
        return StylesheetResponseDecision::Unknown {
            content_type: Some(content_type.to_owned()),
            reason: format!(
                "stylesheet {href} is served as {content_type} and the document's compat mode is unknown, so whether a browser applies it is unproven"
            ),
        };
    };
    if mode == HtmlDocumentMode::Quirks {
        return StylesheetResponseDecision::Accepted {
            content_type: content_type.to_owned(),
        };
    }
    StylesheetResponseDecision::Refused {
        content_type: content_type.to_owned(),
        reason: format!(
            "stylesheet {href} is served as {content_type}, not text/css; a {} document refuses it, so it contributes no rules and its link fires error",
            mode.as_str()
        ),
    }
}

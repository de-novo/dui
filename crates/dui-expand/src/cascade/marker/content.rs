//! What a marker shows and on which side of the item box.

use super::counter_style::{CounterSystem, predefined_counter_style, predefined_counter_text};
use super::font::keyword;
use super::snapshot::{ElementSnapshot, final_keyword, final_value};
use super::winners::{MarkerOverrides, MarkerWinner};
use dui_core::source_model as sm;

fn literal_string(raw: &str) -> Option<String> {
    if raw.trim() == "\"\"" || raw.trim() == "''" {
        return Some(String::new());
    }
    dui_css::syntax::literal_content(raw)
}

enum ContentOverride {
    Absent,
    None,
    Text(String),
    /// One `url()` image (CSS Lists 3 §3.2: `::marker` accepts `content`).
    Image(sm::FillImageReference),
}

fn content_override(winner: Option<&MarkerWinner>) -> Result<ContentOverride, String> {
    let Some(winner) = winner else {
        return Ok(ContentOverride::Absent);
    };
    match &winner.value {
        sm::StyleValue::Keyword { value } if value == "normal" => Ok(ContentOverride::Absent),
        sm::StyleValue::Keyword { value } if value == "none" => Ok(ContentOverride::None),
        sm::StyleValue::Unresolved { text, reason, .. } => literal_string(text)
            .map(ContentOverride::Text)
            .or_else(|| content_image(text).map(ContentOverride::Image))
            .ok_or_else(|| format!("::marker content is unsupported: {reason}")),
        sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        } => {
            let proxy = MarkerWinner {
                value: resolved.as_ref().clone(),
                priority: winner.priority,
            };
            content_override(Some(&proxy))
        }
        _ => Err("::marker content is not a proven literal string".to_owned()),
    }
}

/// The image of a `::marker` `content` value that is exactly one `url()`.
fn content_image(text: &str) -> Option<sm::FillImageReference> {
    let text = text.trim();
    // `get` keeps a multi-byte character at byte 4 from splitting: it is then no `url(`.
    let single = text
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("url("))
        && text.ends_with(')')
        && text
            .get(4..)
            .is_some_and(|rest| !rest.to_ascii_lowercase().contains("url("));
    match dui_css::fill::parse_image_paint(text) {
        Some(sm::FillPaint::Image { reference, .. }) if single => Some(reference),
        _ => None,
    }
}

pub(super) fn list_position(snapshot: &ElementSnapshot) -> sm::ListMarkerPosition {
    match final_keyword(snapshot, sm::StyleProperty::ListStylePosition) {
        Ok(None) => sm::ListMarkerPosition::Outside,
        Ok(Some(value)) if value == "inside" => sm::ListMarkerPosition::Inside,
        Ok(Some(value)) if value == "outside" => sm::ListMarkerPosition::Outside,
        Ok(Some(_)) => sm::ListMarkerPosition::Unresolved {
            reason: "list-style-position keyword is unsupported".to_owned(),
        },
        Err(reason) => sm::ListMarkerPosition::Unresolved { reason },
    }
}

fn type_content(
    value: Option<sm::StyleValue>,
    counter: &Result<i64, String>,
) -> sm::ListMarkerContent {
    let value = value.unwrap_or_else(|| keyword("disc"));
    match value {
        sm::StyleValue::Keyword { value } if value == "none" => sm::ListMarkerContent::None,
        sm::StyleValue::Keyword { value } if value.len() >= 2 && value.starts_with('"') => {
            sm::ListMarkerContent::Text {
                text: value[1..value.len() - 1].to_owned(),
                counter_style: None,
            }
        }
        sm::StyleValue::Keyword { value } => {
            // Counter Styles 3 §2: names defined by the specification are ASCII
            // lowercased on parse wherever they are used as counter styles.
            let predefined_name = value.to_ascii_lowercase();
            let Some(style) = predefined_counter_style(&predefined_name) else {
                return sm::ListMarkerContent::Unresolved {
                    reason: format!(
                        "list counter style {value} is not a supported predefined counter style"
                    ),
                };
            };
            if matches!(style.system, CounterSystem::Cyclic { .. }) {
                // Cyclic symbols have one representation for every counter value,
                // so numeric counter evidence cannot affect the generated text.
                sm::ListMarkerContent::Text {
                    text: predefined_counter_text(&predefined_name, 0)
                        .expect("cyclic predefined counter styles have a representation"),
                    counter_style: Some(predefined_name),
                }
            } else if let Ok(value) = counter.as_ref() {
                sm::ListMarkerContent::Text {
                    text: predefined_counter_text(&predefined_name, *value)
                        .expect("predefined counter styles fall back to decimal"),
                    counter_style: Some(predefined_name),
                }
            } else {
                sm::ListMarkerContent::Unresolved {
                    reason: counter
                        .as_ref()
                        .err()
                        .cloned()
                        .unwrap_or_else(|| "the list-item counter is not proven".to_owned()),
                }
            }
        }
        sm::StyleValue::Unresolved { text, reason, .. } => literal_string(&text)
            .map(|text| sm::ListMarkerContent::Text {
                text,
                counter_style: None,
            })
            .unwrap_or(sm::ListMarkerContent::Unresolved { reason }),
        _ => sm::ListMarkerContent::Unresolved {
            reason: "list-style-type is not a proven counter style or string".to_owned(),
        },
    }
}

pub(super) fn list_content(
    snapshot: &ElementSnapshot,
    overrides: &MarkerOverrides,
    counter: &Result<i64, String>,
) -> sm::ListMarkerContent {
    if !overrides.uncertain.is_empty() {
        return sm::ListMarkerContent::Unresolved {
            reason: overrides.uncertain[0].clone(),
        };
    }
    match content_override(overrides.values.get("content")) {
        Ok(ContentOverride::Absent) => {}
        Ok(ContentOverride::None) => return sm::ListMarkerContent::None,
        Ok(ContentOverride::Text(text)) => {
            return sm::ListMarkerContent::Text {
                text,
                counter_style: None,
            };
        }
        Ok(ContentOverride::Image(reference)) => {
            return sm::ListMarkerContent::Image {
                image: Box::new(sm::StyleValue::Image {
                    paint: sm::FillPaint::Image {
                        reference,
                        part: None,
                    },
                    intrinsic_width: None,
                    intrinsic_height: None,
                    intrinsic_ratio: None,
                }),
                from_content: true,
            };
        }
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    }
    let image = match final_value(snapshot, sm::StyleProperty::ListStyleImage) {
        Ok(value) => value,
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    };
    match image {
        Some(value @ sm::StyleValue::Image { .. }) => {
            return sm::ListMarkerContent::Image {
                image: Box::new(value),
                from_content: false,
            };
        }
        Some(sm::StyleValue::Keyword { value }) if value == "none" => {}
        None => {}
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            return sm::ListMarkerContent::Unresolved { reason };
        }
        Some(_) => {
            return sm::ListMarkerContent::Unresolved {
                reason: "list-style-image is not a proven image or none".to_owned(),
            };
        }
    }
    let type_value = match final_value(snapshot, sm::StyleProperty::ListStyleType) {
        Ok(value) => value,
        Err(reason) => return sm::ListMarkerContent::Unresolved { reason },
    };
    type_content(type_value, counter)
}

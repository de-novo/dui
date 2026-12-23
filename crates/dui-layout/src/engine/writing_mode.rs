//! Collects writing modes, which decide the axis a size belongs to.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WritingModeOrientation {
    Horizontal,
    Vertical,
    Unknown,
}

fn unmodeled_simple_keyword(style: &sm::UnmodeledStyle) -> Option<String> {
    let raw = style.substituted_value.as_deref().unwrap_or_else(|| {
        style
            .text
            .split_once(':')
            .map_or(style.text.as_str(), |(_, value)| value)
    });
    let mut value = raw.trim().trim_end_matches(';').trim();
    if value
        .get(value.len().saturating_sub(10)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        value = value[..value.len() - 10].trim_end();
    }
    (value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
    .then(|| value.to_ascii_lowercase())
}

pub(super) fn collect_writing_mode_evidence(
    node: &sm::Node,
    inherited: Option<WritingModeOrientation>,
    out: &mut BTreeMap<String, WritingModeOrientation>,
) {
    let mut effective = inherited;
    if let sm::Node::Element(element) = node {
        let mut orientation = None;
        for style in element.unmodeled_style.iter().filter(|style| {
            matches!(
                style.css_property.as_str(),
                "writing-mode" | "-webkit-writing-mode"
            )
        }) {
            let next = match unmodeled_simple_keyword(style).as_deref() {
                Some("horizontal-tb" | "initial") => WritingModeOrientation::Horizontal,
                Some("vertical-rl" | "vertical-lr" | "sideways-rl" | "sideways-lr") => {
                    WritingModeOrientation::Vertical
                }
                _ => WritingModeOrientation::Unknown,
            };
            orientation = match (orientation, next) {
                (None, next) => Some(next),
                (Some(current), next) if current == next => Some(current),
                _ => Some(WritingModeOrientation::Unknown),
            };
        }
        // The modeled `writingMode` (CSS Writing Modes 4 §3.1); the last declaration is
        // the winner, as the expansion orders them.
        if let Some(declaration) = element
            .style
            .iter()
            .rev()
            .find(|declaration| declaration.property == sm::StyleProperty::WritingMode)
        {
            orientation = Some(match &declaration.value {
                sm::StyleValue::Keyword { value }
                    if value == "horizontal-tb" || value == "initial" =>
                {
                    WritingModeOrientation::Horizontal
                }
                sm::StyleValue::Keyword { value } if value == "inherit" => {
                    inherited.unwrap_or(WritingModeOrientation::Horizontal)
                }
                sm::StyleValue::Keyword { .. } => WritingModeOrientation::Vertical,
                _ => WritingModeOrientation::Unknown,
            });
        }
        if let Some(orientation) = orientation {
            effective = Some(orientation);
        }
        if let Some(orientation) = effective {
            out.insert(element.id.clone(), orientation);
        }
    }
    for child in node.children() {
        collect_writing_mode_evidence(child, effective, out);
    }
}

/// The layout engine lays out horizontal-tb only (CSS Writing Modes 4 §3.1). A box in a
/// vertical or unproven writing mode is still placed, but never silently as if its
/// block axis were vertical.
pub(super) fn vertical_writing_mode_reason(
    orientation: WritingModeOrientation,
) -> Option<&'static str> {
    match orientation {
        WritingModeOrientation::Horizontal => None,
        WritingModeOrientation::Vertical => Some(
            "writingMode: a vertical writing mode is laid out as horizontal-tb; this box's block and inline axes are not drawn",
        ),
        WritingModeOrientation::Unknown => {
            Some("writingMode: the writing mode of this box is unproven")
        }
    }
}

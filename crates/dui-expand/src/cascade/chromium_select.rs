//! The values Chromium forces on native `select` controls.

use super::presentation::react_attr_value;
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeSet;

const CHROMIUM_SELECT_LINE_HEIGHT_REASON: &str = "Chromium computes line-height: normal for a select with native appearance; the select's appearance is unproven";

/// Chromium baseline (rules/browser-chromium-ua-baseline.v1.json, `adjusters`): a `select`
/// whose used appearance is not `none` computes `line-height: normal`, whatever the author
/// cascade says. With `appearance: none` the cascaded value applies. Measured in Chrome
/// 158.0.8127.107 on macOS; other engines are tracked in #681.
pub(super) fn apply_chromium_select_control_values(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node
        && element.tag == "select"
    {
        adjust_select_line_height(element);
        adjust_select_overflow(element);
    }
    for child in node.children_mut() {
        apply_chromium_select_control_values(child);
    }
}

fn adjust_select_line_height(element: &mut sm::Element) {
    let appearances: Vec<&sm::StyleDeclaration> = element
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::Appearance)
        .collect();
    let native = if appearances
        .iter()
        .any(|declaration| declaration.when.is_some())
    {
        None
    } else {
        match appearances.last().map(|declaration| &declaration.value) {
            None => Some(true),
            Some(sm::StyleValue::Keyword { value }) => Some(value != "none"),
            Some(_) => None,
        }
    };
    match native {
        Some(false) => {}
        Some(true) => {
            element
                .style
                .retain(|declaration| declaration.property != sm::StyleProperty::LineHeight);
            element.style.push(sm::StyleDeclaration {
                important: None,
                property: sm::StyleProperty::LineHeight,
                value: sm::StyleValue::Keyword {
                    value: "normal".into(),
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: chromium_select_line_height_source(),
            });
        }
        None => {
            for declaration in &mut element.style {
                if declaration.property == sm::StyleProperty::LineHeight
                    && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                {
                    declaration.value = sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: CHROMIUM_SELECT_LINE_HEIGHT_REASON.into(),
                        refinement: None,
                    };
                }
            }
        }
    }
}

fn select_list_box(element: &sm::Element) -> bool {
    // multiple is a presence attribute, including multiple="" in executed HTML.
    // An unknown value cannot prove a drop-down.
    if element
        .props
        .get("multiple")
        .is_some_and(|value| !matches!(react_attr_value("multiple", value), Some(None)))
    {
        return true;
    }
    match element.props.get("size") {
        Some(sm::Expr::Literal { value }) => match value {
            Value::Number(value) => value.as_f64().is_some_and(|size| size > 1.0),
            Value::String(value) => value.trim().parse::<u64>().is_ok_and(|size| size > 1),
            _ => false,
        },
        Some(_) => true,
        None => false,
    }
}

fn native_select_appearance(element: &sm::Element) -> Option<bool> {
    let appearances: Vec<&sm::StyleDeclaration> = element
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::Appearance)
        .collect();
    if appearances
        .iter()
        .any(|declaration| declaration.when.is_some())
    {
        None
    } else {
        match appearances.last().map(|declaration| &declaration.value) {
            None => Some(true),
            Some(sm::StyleValue::Keyword { value }) => Some(value != "none"),
            Some(_) => None,
        }
    }
}

/// Chromium baseline (rules/browser-chromium-ua-baseline.v1.json, `adjusters`): a
/// drop-down select with native appearance uses overflow clip even when the author
/// cascade supplies another overflow value. List-box selects keep their cascade.
fn adjust_select_overflow(element: &mut sm::Element) {
    if select_list_box(element) {
        return;
    }
    let mut seen_overflow = BTreeSet::new();
    element.style.retain(|declaration| {
        if matches!(
            declaration.property,
            sm::StyleProperty::OverflowX | sm::StyleProperty::OverflowY
        ) {
            seen_overflow.insert(declaration.property)
        } else {
            true
        }
    });
    let clip = sm::StyleValue::Keyword {
        value: "clip".into(),
    };
    match native_select_appearance(element) {
        Some(false) => {}
        Some(true) => {
            for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
                // Replace all winning-declaration evidence together. Inline priority
                // and cascade proofs do not describe the user-agent adjustment.
                let adjusted = sm::StyleDeclaration {
                    important: None,
                    property,
                    value: clip.clone(),
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: chromium_select_overflow_source(),
                };
                if let Some(slot) = element
                    .style
                    .iter_mut()
                    .find(|entry| entry.property == property)
                {
                    *slot = adjusted;
                } else {
                    element.style.push(adjusted);
                }
            }
        }
        None => {
            for declaration in &mut element.style {
                if matches!(
                    declaration.property,
                    sm::StyleProperty::OverflowX | sm::StyleProperty::OverflowY
                ) && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                {
                    declaration.value = sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: "Chromium computes overflow: clip for a native drop-down select; the select's appearance is unproven".into(),
                        refinement: None,
                    };
                }
            }
        }
    }
}

fn chromium_select_overflow_source() -> sm::StyleSource {
    let json = dui_css::ua::CHROMIUM_UA_BASELINE;
    let needle = "\"property\": \"overflow\"";
    let start = json.find(needle).unwrap_or(0);
    let before = &json[..start];
    let line = before.matches('\n').count() as u32 + 1;
    let column = (start - before.rfind('\n').map_or(0, |index| index + 1)) as u32 + 1;
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: "overflow: clip".into(),
        location: sm::Location {
            file: dui_css::ua::CHROMIUM_UA_BASELINE_PATH.into(),
            line,
            column,
            start: start as u32,
            end: (start + needle.len()) as u32,
        },
    }
}

fn chromium_select_line_height_source() -> sm::StyleSource {
    let css = dui_css::ua::HTML_USER_AGENT_CSS;
    let needle = "line-height: normal;";
    let start = css.find(needle).unwrap_or(0);
    let before = &css[..start];
    let line = before.matches('\n').count() as u32 + 1;
    let column = (start - before.rfind('\n').map_or(0, |index| index + 1)) as u32 + 1;
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: needle.into(),
        location: sm::Location {
            file: dui_css::ua::HTML_USER_AGENT_PATH.into(),
            line,
            column,
            start: start as u32,
            end: (start + needle.len()) as u32,
        },
    }
}

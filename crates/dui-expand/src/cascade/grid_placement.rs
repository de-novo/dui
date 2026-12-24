//! Grid spans and placements composed from their start and end lines.

use super::evidence::Decision;
use dui_core::source_model as sm;

pub(super) fn derive_grid_span_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    if !matches!(
        property,
        sm::StyleProperty::GridColumnSpan | sm::StyleProperty::GridRowSpan
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if let Some(span) = dui_css::value::numeric_grid_span(&value) {
                return Decision::Winner {
                    value: sm::StyleValue::Number { value: span },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            let inherit = matches!(
                &value,
                sm::StyleValue::Keyword { value } if value == "inherit"
            );
            let possibly_span = match &value {
                sm::StyleValue::Unresolved { text, reason, .. } => {
                    let text = text.to_ascii_lowercase();
                    let reason = reason.to_ascii_lowercase();
                    text.contains("span")
                        || text.contains("var(")
                        || reason.contains("span")
                        || reason.contains("custom property")
                }
                _ => false,
            };
            if inherit || possibly_span {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            } else {
                Decision::Absent
            }
        }
        decision => decision,
    }
}

fn grid_style_index(element: &sm::Element, property: sm::StyleProperty) -> Option<usize> {
    element
        .style
        .iter()
        .position(|declaration| declaration.property == property)
}

fn upsert_grid_span(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    span: f64,
    from: sm::StyleSource,
) {
    if let Some(index) = grid_style_index(element, property) {
        let declaration = &mut element.style[index];
        declaration.value = sm::StyleValue::Number { value: span };
        declaration.when = None;
        declaration.cascade = None;
        declaration.from = from;
        return;
    }
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Number { value: span },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    });
}

fn compose_grid_axis(
    element: &mut sm::Element,
    start_property: sm::StyleProperty,
    end_property: sm::StyleProperty,
    span_property: sm::StyleProperty,
) {
    let start_index = grid_style_index(element, start_property);
    let end_index = grid_style_index(element, end_property);
    let start_span = start_index
        .and_then(|index| dui_css::value::numeric_grid_span(&element.style[index].value));
    let end_span =
        end_index.and_then(|index| dui_css::value::numeric_grid_span(&element.style[index].value));
    let Some(span) = start_span.or(end_span) else {
        return;
    };
    let span_source = if start_span.is_some() {
        start_index
    } else {
        end_index
    };
    let from = span_source
        .map(|index| element.style[index].from.clone())
        .unwrap_or_else(|| sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: "grid span".into(),
            location: element.location.clone(),
        });
    upsert_grid_span(element, span_property, span, from);
}

pub(super) fn compose_grid_placement_node(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        compose_grid_axis(
            element,
            sm::StyleProperty::GridColumnStart,
            sm::StyleProperty::GridColumnEnd,
            sm::StyleProperty::GridColumnSpan,
        );
        compose_grid_axis(
            element,
            sm::StyleProperty::GridRowStart,
            sm::StyleProperty::GridRowEnd,
            sm::StyleProperty::GridRowSpan,
        );
    }
    for child in node.children_mut() {
        compose_grid_placement_node(child);
    }
}

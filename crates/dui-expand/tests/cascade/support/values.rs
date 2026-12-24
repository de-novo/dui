//! Values read from an expanded model.

use crate::support::model::keyframe_var_panel;
use crate::support::rules::{border_width_value, keyframe_var_source};
use dui_core::source_model as sm;

pub(crate) fn target(model: &sm::SourceModel) -> sm::Element {
    let sm::Node::Element(root) = &model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(target) = &root.children[0] else {
        panic!("target")
    };
    target.clone()
}

pub(crate) fn width(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Width)
        .map(|declaration| &declaration.value)
}

pub(crate) fn opacity(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Opacity)
        .map(|declaration| &declaration.value)
}

pub(crate) fn transform(target: &sm::Element) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .map(|declaration| &declaration.value)
}

pub(crate) fn grid_style_value(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(crate) fn number(value: Option<&sm::StyleValue>) -> Option<f64> {
    match value {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        _ => None,
    }
}

pub(crate) fn keyword_auto(value: Option<&sm::StyleValue>) -> bool {
    matches!(
        value,
        Some(sm::StyleValue::Keyword { value }) if value == "auto"
    )
}

pub(crate) fn assert_border_width_px(
    target: &sm::Element,
    property: sm::StyleProperty,
    expected: f64,
) {
    assert!(
        matches!(border_width_value(target, property), Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if (*value - expected).abs() <= f64::EPSILON),
        "expected {property:?} to compute to {expected}px: {target:#?}"
    );
}

pub(crate) fn style_value(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(crate) fn assert_keyword(element: &sm::Element, property: sm::StyleProperty, expected: &str) {
    assert!(
        matches!(style_value(element, property), Some(sm::StyleValue::Keyword { value }) if value == expected),
        "{property:?} must be {expected}: {element:#?}"
    );
}

pub(crate) fn border_value(
    target: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(crate) fn px(value: Option<sm::StyleValue>) -> Option<f64> {
    match value {
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => Some(value),
        _ => None,
    }
}

pub(crate) fn display_of(el: &sm::Element) -> Option<sm::StyleValue> {
    el.style
        .iter()
        .rfind(|d| d.property == sm::StyleProperty::Display)
        .map(|d| d.value.clone())
}

pub(crate) fn style_of(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(crate) fn assert_length_px(target: &sm::Element, property: sm::StyleProperty, expected: f64) {
    let value = style_value(target, property);
    assert!(
        matches!(
            value,
            Some(sm::StyleValue::Length { value, unit })
                if (*value - expected).abs() < 0.000001 && *unit == sm::LengthUnit::Px
        ),
        "{property:?} must compute to {expected}px: {target:#?}"
    );
}

pub(crate) fn panel_value(css: &str, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    style_value(&panel, property).cloned()
}

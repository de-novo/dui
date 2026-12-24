//! Border and outline widths computed from their style.

use super::evidence::Tri;
use super::media::style_condition_state;
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(super) fn border_width_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::BorderWidth
            | sm::StyleProperty::BorderTopWidth
            | sm::StyleProperty::BorderRightWidth
            | sm::StyleProperty::BorderBottomWidth
            | sm::StyleProperty::BorderLeftWidth
    )
}

pub(crate) fn border_width_keyword_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> bool {
    border_width_property(property)
        && matches!(
            value,
            sm::StyleValue::Keyword { value }
                if dui_css::value::border_width_keyword_px(value).is_some()
        )
}

/// CSS Basic User Interface 4 §4.2 uses the same `<line-width>` type as border widths.
/// The keyword thicknesses are implementation-defined, so they stay outside the neutral
/// model vocabulary and compute to the reference engine's absolute lengths below.
pub(crate) fn outline_width_keyword_value(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
) -> bool {
    property == sm::StyleProperty::OutlineWidth
        && matches!(
            value,
            sm::StyleValue::Keyword { value }
                if dui_css::value::border_width_keyword_px(value).is_some()
        )
}

fn unresolved_border_width(text: String, reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text,
        reason: reason.into(),
        refinement: None,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BorderStyleComputation {
    ZeroWidth,
    Other,
    Unknown,
}

fn winning_border_style_computation(
    style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<BorderStyleComputation> {
    let mut relevant = None;
    for (index, declaration) in style.iter().enumerate() {
        if declaration.property != property {
            continue;
        }
        let state = style_condition_state(declaration.when.as_ref(), viewport, color_scheme);
        if state != Tri::No {
            relevant = Some((index, state));
        }
    }
    let (index, state) = relevant?;
    if state == Tri::Maybe {
        return Some(BorderStyleComputation::Unknown);
    }
    Some(match &style[index].value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("hidden") =>
        {
            BorderStyleComputation::ZeroWidth
        }
        sm::StyleValue::Keyword { value }
            if matches!(
                value.to_ascii_lowercase().as_str(),
                "dotted" | "dashed" | "solid" | "double" | "groove" | "ridge" | "inset" | "outset"
            ) =>
        {
            BorderStyleComputation::Other
        }
        _ => BorderStyleComputation::Unknown,
    })
}

fn border_style_computation(
    style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BorderStyleComputation {
    if let Some(computation) =
        winning_border_style_computation(style, property, viewport, color_scheme)
    {
        return computation;
    }
    if let Some(computation) = winning_border_style_computation(
        style,
        sm::StyleProperty::BorderStyle,
        viewport,
        color_scheme,
    ) {
        return computation;
    }
    BorderStyleComputation::ZeroWidth
}

fn border_width_is_zero(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { value, .. } => value.abs() <= f64::EPSILON,
        sm::StyleValue::Number { value } => value.abs() <= f64::EPSILON,
        _ => false,
    }
}

fn specified_border_width_keyword_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Keyword { value } => dui_css::value::border_width_keyword_px(value),
        sm::StyleValue::Unresolved { text, reason, .. }
            if reason == crate::runtime::style_input::NO_NEUTRAL_TYPED_REPRESENTATION =>
        {
            dui_css::value::border_width_keyword_px(text.trim())
        }
        _ => None,
    }
}

pub(super) fn computed_border_width_value(
    style: &[sm::StyleDeclaration],
    width_property: sm::StyleProperty,
    width_value: &sm::StyleValue,
    width_text: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> sm::StyleValue {
    use sm::StyleProperty as P;
    const SIDES: [P; 4] = [
        P::BorderTopStyle,
        P::BorderRightStyle,
        P::BorderBottomStyle,
        P::BorderLeftStyle,
    ];
    let (style_properties, uniform) = match width_property {
        P::BorderWidth => (&SIDES[..], true),
        P::BorderTopWidth => (&SIDES[0..1], false),
        P::BorderRightWidth => (&SIDES[1..2], false),
        P::BorderBottomWidth => (&SIDES[2..3], false),
        P::BorderLeftWidth => (&SIDES[3..4], false),
        _ => return width_value.clone(),
    };
    if border_width_is_zero(width_value) {
        return width_value.clone();
    }
    let styles = style_properties
        .iter()
        .map(|property| border_style_computation(style, *property, viewport, color_scheme))
        .collect::<Vec<_>>();
    let zero_styles = styles
        .iter()
        .filter(|style| **style == BorderStyleComputation::ZeroWidth)
        .count();
    if zero_styles == styles.len() {
        return sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        };
    }
    let keyword_px = specified_border_width_keyword_px(width_value);
    if matches!(width_value, sm::StyleValue::Unresolved { .. }) && keyword_px.is_none() {
        return width_value.clone();
    }
    if styles.contains(&BorderStyleComputation::Unknown) {
        return unresolved_border_width(
            width_text.to_owned(),
            "Cannot prove the border style needed to compute the border width",
        );
    }
    if uniform && zero_styles > 0 {
        return unresolved_border_width(
            width_text.to_owned(),
            "constituent border widths do not compute to one uniform value",
        );
    }
    if let Some(px) = keyword_px {
        return sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        };
    }
    match width_value {
        sm::StyleValue::Keyword { value } => unresolved_border_width(
            width_text.to_owned(),
            &format!(
                "the winning border-width keyword `{value}` is outside the union model border-width keyword vocabulary"
            ),
        ),
        _ => width_value.clone(),
    }
}

fn compute_border_widths_element(
    element: &mut sm::Element,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    for index in 0..element.style.len() {
        let width_property = element.style[index].property;
        if !border_width_property(width_property) {
            continue;
        }
        let computed = computed_border_width_value(
            &element.style,
            width_property,
            &element.style[index].value,
            &element.style[index].from.text,
            viewport,
            color_scheme,
        );
        element.style[index].value = computed;
    }
}

pub(super) fn compute_border_widths_node(
    node: &mut sm::Node,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    match node {
        sm::Node::Element(element) => {
            compute_border_widths_element(element, viewport, color_scheme);
            for child in &mut element.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    compute_border_widths_node(child, viewport, color_scheme);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                compute_border_widths_node(child, viewport, color_scheme);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn specified_outline_width_keyword_px(value: &sm::StyleValue) -> Option<f64> {
    match value {
        sm::StyleValue::Keyword { value } => dui_css::value::border_width_keyword_px(value),
        sm::StyleValue::Unresolved { text, reason, .. }
            if reason == crate::runtime::style_input::NO_NEUTRAL_TYPED_REPRESENTATION =>
        {
            dui_css::value::border_width_keyword_px(text.trim())
        }
        _ => None,
    }
}

/// Unlike border widths, the outline width does not compute to zero when the style is
/// none: CSS Basic User Interface 4 removed that special case (csswg issue 11494) and
/// the reference engine keeps the specified thickness, so only the keyword conversion
/// remains.
fn computed_outline_width_value(value: &sm::StyleValue, text: &str) -> sm::StyleValue {
    if let Some(px) = specified_outline_width_keyword_px(value) {
        return sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        };
    }
    match value {
        sm::StyleValue::Keyword { value: keyword } => sm::StyleValue::Unresolved {
            text: text.to_owned(),
            reason: format!(
                "the winning outline-width keyword `{keyword}` is outside the union model outline-width keyword vocabulary"
            ),
            refinement: None,
        },
        _ => value.clone(),
    }
}

fn compute_outline_widths_element(element: &mut sm::Element) {
    for declaration in &mut element.style {
        if declaration.property != sm::StyleProperty::OutlineWidth {
            continue;
        }
        declaration.value =
            computed_outline_width_value(&declaration.value, &declaration.from.text);
    }
}

pub(super) fn compute_outline_widths_node(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            compute_outline_widths_element(element);
            for child in &mut element.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    compute_outline_widths_node(child);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                compute_outline_widths_node(child);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

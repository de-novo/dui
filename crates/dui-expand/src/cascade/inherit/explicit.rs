//! `inherit` on properties that do not inherit by themselves.

use super::initial::ComputedValueProjection;
use super::length::{is_box_length, value_compounds_on_inheritance};
use super::properties::is_inherited_property;
use crate::cascade::evidence::Tri;
use crate::cascade::font_size::computed_by_layout;
use crate::cascade::line_widths::{border_width_property, computed_border_width_value};
use crate::cascade::media::style_condition_state;
use crate::cascade::property_names::style_css_property;
use crate::cascade::text_align::unresolved_match_parent;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;

fn proven_parent_style_value(
    parent_style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    let active =
        |d: &sm::StyleDeclaration| style_condition_state(d.when.as_ref(), viewport, color_scheme);
    let mut candidates = parent_style.iter().filter(|d| d.property == property);
    if is_box_length(property) && candidates.clone().any(|d| active(d) == Tri::Maybe) {
        return None;
    }
    let winner = candidates.rfind(|d| active(d) == Tri::Yes)?;
    let winner_value = if border_width_property(property) {
        computed_border_width_value(
            parent_style,
            property,
            &winner.value,
            &winner.from.text,
            viewport,
            color_scheme,
        )
    } else {
        winner.value.clone()
    };
    if !accepts_style_value(property, &winner_value) {
        return None;
    }
    // Freeze an em length that must be fixed before inheritance at the parent's
    // font size. Reusing the declaration would scale it again when the child changes font size.
    if (is_box_length(property) || property == sm::StyleProperty::TextDecorationThickness)
        && let sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Em,
        } = &winner_value
    {
        let mut fonts = parent_style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::FontSize && active(d) != Tri::No);
        let font = fonts.next()?;
        if fonts.next().is_some() || active(font) != Tri::Yes {
            return None;
        }
        let px = value * font.font_size_evidence.as_ref()?.specified_px;
        return px.is_finite().then_some(sm::StyleValue::Length {
            value: px,
            unit: sm::LengthUnit::Px,
        });
    }
    Some(winner_value)
}

/// Whether only layout knows what the parent computed for an inherited property. It reads
/// `inherit` itself then: the parent's declared value would count again from this element.
fn left_to_layout(
    parent_style: &[sm::StyleDeclaration],
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    is_inherited_property(property)
        && proven_parent_style_value(parent_style, property, viewport, color_scheme)
            .is_some_and(|value| computed_by_layout(property, &value))
}

fn is_word(value: &sm::StyleValue, word: &str) -> bool {
    matches!(value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case(word))
}

fn unproven_inherit(property: sm::StyleProperty) -> sm::StyleValue {
    let css_property = style_css_property(property).unwrap_or("unknown");
    sm::StyleValue::Unresolved {
        text: "inherit".into(),
        reason: format!(
            "Cannot prove the parent computed value of `{css_property}` for explicit inherit"
        ),
        refinement: None,
    }
}

/// What the parent computed for a property, or none when nothing proves it.
fn parent_computed_value(
    parent: (&str, &[sm::StyleDeclaration]),
    property: sm::StyleProperty,
    box_default: &dyn Fn(&str, sm::StyleProperty) -> ComputedValueProjection,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<ComputedValueProjection> {
    let (id, style) = parent;
    // The parent's declared value is its computed value only when it does
    // not depend on the parent's own font metrics; a declared `2em` would
    // scale again on this element.
    if let Some(value) = proven_parent_style_value(style, property, viewport, color_scheme) {
        return Some(ComputedValueProjection::Value(value));
    }
    // A missing computed value is not proof of absence. A
    // competing or unresolved parent declaration still wins
    // over the initial value.
    if style.iter().any(|d| d.property == property) {
        return None;
    }
    Some(box_default(id, property))
}

fn resolve_explicit_inherit(
    element: &mut sm::Element,
    parent: Option<(&str, &[sm::StyleDeclaration])>,
    box_default: &dyn Fn(&str, sm::StyleProperty) -> ComputedValueProjection,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    element.style.retain_mut(|declaration| {
        let property = declaration.property;
        if property == sm::StyleProperty::TextAlign && is_word(&declaration.value, "match-parent") {
            declaration.value = unresolved_match_parent();
        }
        if !is_word(&declaration.value, "inherit") {
            return true;
        }
        let Some(parent) = parent else {
            declaration.value = unproven_inherit(property);
            return true;
        };
        if left_to_layout(parent.1, property, viewport, color_scheme) {
            return true;
        }
        match parent_computed_value(parent, property, box_default, viewport, color_scheme) {
            Some(ComputedValueProjection::Value(value))
                if !value_compounds_on_inheritance(property, &value, 0) =>
            {
                declaration.value = value;
            }
            Some(ComputedValueProjection::Absent) => return false,
            Some(ComputedValueProjection::Value(_) | ComputedValueProjection::Unknown) | None => {
                declaration.value = unproven_inherit(property)
            }
        }
        true
    });
}

pub(in crate::cascade) fn resolve_explicit_inherit_node(
    node: &mut sm::Node,
    parent: Option<(&str, &[sm::StyleDeclaration])>,
    box_default: &dyn Fn(&str, sm::StyleProperty) -> ComputedValueProjection,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    if let sm::Node::Element(element) = node {
        resolve_explicit_inherit(element, parent, box_default, viewport, color_scheme);
        for child in &mut element.children {
            resolve_explicit_inherit_node(
                child,
                Some((&element.id, &element.style)),
                box_default,
                viewport,
                color_scheme,
            );
        }
    } else {
        for child in node.children_mut() {
            resolve_explicit_inherit_node(child, parent, box_default, viewport, color_scheme);
        }
    }
}

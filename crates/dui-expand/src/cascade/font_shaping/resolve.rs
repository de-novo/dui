//! Writes the composed shaping inputs onto each node.

use super::axes::compose_font_variation_axes;
use super::evidence::{FONT_SHAPING_INPUT_PROPERTIES, normalize_font_input_key};
use super::features::{
    FontScalar, FontScalarEnv, FontScalarInheritance, compose_font_features,
    font_scalar_inheritance_update,
};
use super::states::FontInputState;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::inherit::initial::inherited_initial_source;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn handled_font_input_key(key: &str) -> bool {
    key == "font-variant" || FONT_SHAPING_INPUT_PROPERTIES.contains(&key)
}

/// Model properties one CSS spelling feeds through the font-shaping union resolution
/// of CSS Fonts 4 §6–7. This is evidence-only query data for support reporting: the
/// resolution pass composes the union maps from these inputs, but the cascade winner
/// machinery must not project them, so they stay out of the cascade mapping registry.
pub(crate) fn font_shaping_model_properties_for_css_property(
    css_property: &str,
) -> Vec<sm::StyleProperty> {
    use sm::StyleProperty as P;
    let key = match normalize_font_input_key(css_property) {
        Some(key) => key,
        None => return Vec::new(),
    };
    match key.as_str() {
        "font-feature-settings"
        | "font-kerning"
        | "font-variant"
        | "font-variant-ligatures"
        | "font-variant-position"
        | "font-variant-caps"
        | "font-variant-numeric"
        | "font-variant-alternates"
        | "font-variant-east-asian"
        | "font-variant-emoji" => {
            vec![P::FontFeatures]
        }
        "font-variation-settings" | "font-optical-sizing" | "font-width" => {
            vec![P::FontVariationAxes]
        }
        _ => Vec::new(),
    }
}

fn font_input_key_from_text(text: &str) -> Option<String> {
    let (key, _) = text.split_once(':')?;
    normalize_font_input_key(key).filter(|key| handled_font_input_key(key))
}

fn clean_font_shaping_extraction_evidence(element: &mut sm::Element) {
    element.unmodeled_style.retain(|style| {
        !handled_font_input_key(&normalize_font_input_key(&style.css_property).unwrap_or_default())
    });
    element.unresolved_style.retain(|style| {
        if let Some(css_property) = &style.css_property
            && normalize_font_input_key(css_property)
                .as_deref()
                .is_some_and(handled_font_input_key)
        {
            return false;
        }
        font_input_key_from_text(&style.text).is_none()
    });
}

fn font_style_declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
    from: sm::StyleSource,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    }
}

pub(in crate::cascade) fn initial_font_scalars(
    tree: &ElementTree,
    initial_font_size: f64,
) -> FontScalarInheritance {
    FontScalarInheritance {
        weight: FontScalar::Value(400.0, inherited_initial_source("font-weight", tree)),
        font_size_px: FontScalar::Value(
            initial_font_size,
            inherited_initial_source("font-size", tree),
        ),
        italic: FontScalar::Value(false, inherited_initial_source("font-style", tree)),
        letter_spacing_nonzero: FontScalar::Value(
            false,
            inherited_initial_source("letter-spacing", tree),
        ),
    }
}

/// Whether text is shaped directly under this element's own style: a literal text
/// child, generated ::before/::after content, or loose text inside a transparent
/// wrapper. Descendant elements recompose their own shaping unions, so their text
/// never depends on this element's declarations. An unresolved union value on an
/// element without such text cannot change any measurement, so emitting it would
/// only degrade geometry evidence that font shaping never influenced.
fn element_shapes_own_text(element: &sm::Element) -> bool {
    fn loose_text(node: &sm::Node) -> bool {
        match node {
            sm::Node::Text(_) => true,
            sm::Node::Element(_) => false,
            other => other.children().into_iter().any(loose_text),
        }
    }
    element.generated_text.is_some() || element.children.iter().any(loose_text)
}

pub(in crate::cascade) fn apply_font_shaping_resolution_node(
    node: &mut sm::Node,
    states: &[BTreeMap<&'static str, FontInputState>],
    tree: &ElementTree,
    inherited_scalars: &FontScalarInheritance,
    initial_scalars: &FontScalarInheritance,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    let mut element_scalars = None;
    if let sm::Node::Element(element) = node
        && tree.by_id.contains_key(&element.id)
    {
        element_scalars = Some(font_scalar_inheritance_update(
            element,
            inherited_scalars,
            initial_scalars,
            FontScalarEnv {
                viewport,
                color_scheme,
            },
        ));
    }
    let child_scalars = element_scalars.as_ref().unwrap_or(inherited_scalars);
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let features = compose_font_features(element, states, element_index, child_scalars);
        let caps = super::caps::compose_font_variant_caps(states, element_index);
        let axes = compose_font_variation_axes(element, states, element_index, child_scalars);
        element.style.retain(|declaration| {
            !matches!(
                declaration.property,
                sm::StyleProperty::FontFeatures
                    | sm::StyleProperty::FontVariationAxes
                    | sm::StyleProperty::FontVariantCaps
            )
        });
        clean_font_shaping_extraction_evidence(element);
        let text_shaped = element_shapes_own_text(element);
        if let Some((value, from)) = features
            && (text_shaped || !matches!(value, sm::StyleValue::Unresolved { .. }))
        {
            element.style.push(font_style_declaration(
                sm::StyleProperty::FontFeatures,
                value,
                from,
            ));
        }
        if let Some((value, from)) = caps {
            element.style.push(font_style_declaration(
                sm::StyleProperty::FontVariantCaps,
                value,
                from,
            ));
        }
        if let Some((value, from)) = axes
            && (text_shaped || !matches!(value, sm::StyleValue::Unresolved { .. }))
        {
            element.style.push(font_style_declaration(
                sm::StyleProperty::FontVariationAxes,
                value,
                from,
            ));
        }
    }
    for child in node.children_mut() {
        apply_font_shaping_resolution_node(
            child,
            states,
            tree,
            child_scalars,
            initial_scalars,
            viewport,
            color_scheme,
        );
    }
}

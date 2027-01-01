//! Initial values of inherited properties and of the document element.

use super::properties::is_inherited_property;
use crate::cascade::alignment::derive_alignment_normal_decision;
use crate::cascade::css_wide::{css_initial_value, initial_model_value};
use crate::cascade::declaration_projection::project_shared_css_declaration;
use crate::cascade::element_tree::{ElementRecord, ElementTree};
use crate::cascade::evidence::{Decision, Tri};
use crate::cascade::fill::derive_fill_scalar_decision;
use crate::cascade::font_weight::absolute_font_weight_number;
use crate::cascade::grid_placement::derive_grid_span_decision;
use crate::cascade::line_widths::border_width_keyword_value;
use crate::cascade::media::style_condition_state;
use crate::cascade::property_names::{model_property_for_css_property, style_css_property};
use crate::cascade::shadow::derive_shadow_scalar_decision;
use crate::cascade::transform::{
    initial_grid_template_none_decision, initial_transform_none_decision,
};
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeMap;

pub(super) fn initial_inherited_value(
    css_property: &str,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    let property = model_property_for_css_property(css_property)?;
    match spec_initial_model_projection(property, viewport) {
        ComputedValueProjection::Value(value) => Some(value),
        ComputedValueProjection::Absent | ComputedValueProjection::Unknown => None,
    }
}

pub(in crate::cascade) fn inherited_initial_source(
    css_property: &str,
    tree: &ElementTree,
) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: format!("{css_property}: initial"),
        location: written_place(&tree.elements),
    }
}

/// The place for a value that no source writes: that of the first written element, which stands
/// for the document it is in, else the style sheet of the browser.
pub(in crate::cascade) fn written_place(elements: &[ElementRecord]) -> sm::Location {
    let mut places = elements
        .iter()
        .filter_map(|element| element.location.as_ref());
    let written = places.find(|location| !location.file.is_empty());
    written.cloned().unwrap_or(sm::Location {
        file: dui_css::ua::HTML_USER_AGENT_PATH.into(),
        line: 1,
        column: 1,
        start: 0,
        end: 0,
    })
}

/// Proven inherited values from one document-element style evidence block
/// (`documentStyle.root` or `documentStyle.body`). Extraction asserts these are the
/// computed values effective on that element, so they are the inheritance input exactly
/// as CSS Cascade 5 §7.2 defines it; unresolved or css-wide entries are not proofs.
pub(super) fn document_element_inherited_values(
    style: Option<&sm::DocumentElementStyle>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BTreeMap<sm::StyleProperty, (sm::StyleValue, sm::StyleSource)> {
    let mut out = BTreeMap::new();
    let Some(style) = style else {
        return out;
    };
    for declaration in &style.style {
        let property = declaration.property;
        if !is_inherited_property(property) {
            continue;
        }
        if style_condition_state(declaration.when.as_ref(), viewport, color_scheme) != Tri::Yes {
            continue;
        }
        if matches!(&declaration.value, sm::StyleValue::Unresolved { .. }) {
            continue;
        }
        if let sm::StyleValue::Keyword { value } = &declaration.value
            && matches!(
                value.to_ascii_lowercase().as_str(),
                "inherit" | "initial" | "unset" | "revert" | "revert-layer"
            )
        {
            continue;
        }
        if !accepts_style_value(property, &declaration.value) {
            continue;
        }
        out.insert(
            property,
            (declaration.value.clone(), declaration.from.clone()),
        );
    }
    out
}

pub(in crate::cascade) enum ComputedValueProjection {
    Value(sm::StyleValue),
    Absent,
    Unknown,
}

pub(in crate::cascade) fn spec_initial_model_projection(
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> ComputedValueProjection {
    let (value, css_property) = if let Some(value) = initial_model_value(property, viewport) {
        let Some(css_property) = style_css_property(property) else {
            return ComputedValueProjection::Unknown;
        };
        (value, css_property)
    } else {
        let Some(css_property) = style_css_property(property) else {
            return ComputedValueProjection::Unknown;
        };
        let Ok(value) = css_initial_value(css_property, "initial") else {
            return ComputedValueProjection::Unknown;
        };
        (value, css_property)
    };
    let source = sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: format!("{css_property}: initial"),
        location: sm::Location {
            file: dui_css::property_values::CSS_PROPERTY_VALUES_PATH.into(),
            line: 0,
            column: 0,
            start: 0,
            end: 0,
        },
    };
    let decision = Decision::Winner {
        value,
        from: source,
        rule_id: "css:initial".into(),
        declaration_css_property: css_property.into(),
    };
    let lengths = crate::cascade::calc::LengthContext {
        viewport,
        root_px: viewport.map(|v| v.initial_font_size),
    };
    let decision = project_shared_css_declaration(decision, property, lengths);
    let decision = derive_grid_span_decision(decision, property);
    let decision = derive_fill_scalar_decision(decision, property);
    let decision = derive_shadow_scalar_decision(decision, property);
    let decision = derive_alignment_normal_decision(decision, property);
    let decision = initial_transform_none_decision(decision);
    let decision = initial_grid_template_none_decision(decision, property);
    let decision = if property == sm::StyleProperty::FontWeight {
        match decision {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                from,
                rule_id,
                declaration_css_property,
            } if absolute_font_weight_number(&value).is_some() => Decision::Winner {
                value: sm::StyleValue::Number {
                    value: absolute_font_weight_number(&value).unwrap_or(400.0),
                },
                from,
                rule_id,
                declaration_css_property,
            },
            decision => decision,
        }
    } else {
        decision
    };
    match decision {
        Decision::Winner { value, .. }
            if accepts_style_value(property, &value)
                || border_width_keyword_value(property, &value) =>
        {
            ComputedValueProjection::Value(value)
        }
        Decision::Absent => ComputedValueProjection::Absent,
        _ => ComputedValueProjection::Unknown,
    }
}

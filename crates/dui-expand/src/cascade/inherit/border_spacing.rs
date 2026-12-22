//! The computed `border-spacing` a child inherits.

use super::computed_math::{inherited_math_length_px, spacing_dimension};
use super::font_state::FontSizeState;
use super::length::length_unit_compounds_on_inheritance;
use crate::options::Viewport;
use dui_core::source_model as sm;

fn spacing_expression_has_local_context_unit(expression: &sm::LengthExpressionNode) -> bool {
    let mut local = false;
    expression.dimensions(&mut |_, unit| {
        local |= length_unit_compounds_on_inheritance(unit)
            || matches!(
                unit,
                sm::LengthUnit::Cqw
                    | sm::LengthUnit::Cqh
                    | sm::LengthUnit::Cqi
                    | sm::LengthUnit::Cqb
                    | sm::LengthUnit::Cqmin
                    | sm::LengthUnit::Cqmax
            );
    });
    local
}

pub(super) fn compute_border_spacing_inherited(
    horizontal: &sm::LengthExpressionNode,
    vertical: &sm::LengthExpressionNode,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> (sm::StyleValue, Option<f64>) {
    let property = sm::StyleProperty::BorderSpacing;
    let horizontal_px = inherited_math_length_px(
        horizontal,
        property,
        reference_font_size,
        root_font_size,
        viewport,
    );
    let vertical_px = inherited_math_length_px(
        vertical,
        property,
        reference_font_size,
        root_font_size,
        viewport,
    );
    let unresolved = |reason: String| {
        (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason,
                refinement: None,
            },
            None,
        )
    };
    match (horizontal_px, vertical_px) {
        // CSS Values 4 §10.12 clamps a top-level calculation to the property's
        // range at computed-value time. Literal negatives are rejected during
        // parsing; a finite negative result here therefore clamps to zero.
        (Ok(Some(x)), Ok(Some(y)))
            if x.is_finite() && y.is_finite() && (x as f32).is_finite() && (y as f32).is_finite() =>
        {
            (
                sm::StyleValue::BorderSpacing {
                    horizontal: spacing_dimension(x.max(0.0)),
                    vertical: spacing_dimension(y.max(0.0)),
                },
                None,
            )
        }
        (Err(reason), _) | (_, Err(reason)) => unresolved(reason),
        (Ok(Some(_)), Ok(Some(_))) => unresolved(
            "Cannot resolve inherited border-spacing because a length is non-finite".into(),
        ),
        _ if spacing_expression_has_local_context_unit(horizontal)
            || spacing_expression_has_local_context_unit(vertical) =>
        {
            unresolved(
                "Cannot resolve inherited border-spacing because it depends on element font metrics or container units"
                    .into(),
            )
        }
        // Root, viewport and platform-scale units are identical on a descendant, so an
        // unresolved environment does not change the inherited meaning of the calculation.
        _ => (value.clone(), None),
    }
}

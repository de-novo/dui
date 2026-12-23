//! Variation axes composed from weight, width, style and `font-variation-settings`.

use super::features::{FontScalar, FontScalarInheritance, font_composition_fallback_source};
use super::states::FontInputState;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn axis_input_problem(
    css_property: &str,
    reason: impl Into<String>,
    from: Option<sm::StyleSource>,
) -> (String, Option<sm::StyleSource>) {
    (
        format!(
            "{css_property} could not be composed into font variation axes: {}",
            reason.into()
        ),
        from,
    )
}

fn insert_variation_axes(
    entries: &mut BTreeMap<String, (f64, sm::FontVariationAxisOrigin)>,
    primary_source: &mut Option<sm::StyleSource>,
    axes: &[sm::FontVariationAxis],
    from: &sm::StyleSource,
) {
    if axes.is_empty() {
        return;
    }
    for axis in axes {
        entries.insert(axis.tag.clone(), (axis.value, axis.origin));
    }
    *primary_source = Some(from.clone());
}

pub(super) fn compose_font_variation_axes(
    element: &sm::Element,
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
    scalars: &FontScalarInheritance,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    let state = states.get(element_index)?;
    let mut entries = BTreeMap::<String, (f64, sm::FontVariationAxisOrigin)>::new();
    let mut primary_source: Option<sm::StyleSource> = None;
    let mut problem: Option<(String, Option<sm::StyleSource>)> = None;

    match &scalars.weight {
        FontScalar::Value(value, from) => insert_variation_axes(
            &mut entries,
            &mut primary_source,
            &[sm::FontVariationAxis {
                tag: "wght".into(),
                value: *value,
                origin: sm::FontVariationAxisOrigin::FontMatching,
            }],
            from,
        ),
        // The unresolved font-weight scalar already degrades measurement through its
        // own fontWeight declaration. The wght axis is only its projection, so the
        // axis stays absent instead of double-poisoning the element and every
        // descendant inheriting the scalar.
        FontScalar::Unresolved => {}
    }

    if let Some(input) = state.get("font-width") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontVariationAxes { axes },
                from,
            } => insert_variation_axes(&mut entries, &mut primary_source, axes, from),
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-width",
                    "the input value is not a resolved width axis",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    match &scalars.italic {
        FontScalar::Value(true, from) => insert_variation_axes(
            &mut entries,
            &mut primary_source,
            &[sm::FontVariationAxis {
                tag: "ital".into(),
                value: 1.0,
                origin: sm::FontVariationAxisOrigin::FontMatching,
            }],
            from,
        ),
        FontScalar::Value(false, _) => {}
        // Same projection rule as font-weight: the unresolved font-style scalar is
        // already recorded through its own declaration.
        FontScalar::Unresolved => {}
    }

    if let Some(input) = state.get("font-optical-sizing") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                from,
            } if value == "none" => {
                let _ = from;
            }
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                from,
            } if value == "auto" => match &scalars.font_size_px {
                FontScalar::Value(size, _) => insert_variation_axes(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontVariationAxis {
                        tag: "opsz".into(),
                        value: *size,
                        origin: sm::FontVariationAxisOrigin::OpticalSizing,
                    }],
                    from,
                ),
                // The opsz axis value is a projection of the computed font size.
                // Its uncertainty already degrades measurement through the fontSize
                // declaration itself, so no separate union error is fabricated.
                FontScalar::Unresolved => {
                    let _ = from;
                }
            },
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-optical-sizing",
                    "the input value is not `auto` or `none`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if let Some(input) = state.get("font-variation-settings") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontVariationAxes { axes },
                from,
            } => insert_variation_axes(&mut entries, &mut primary_source, axes, from),
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "normal" => {}
            FontInputState::Value { from, .. } => {
                problem = Some(axis_input_problem(
                    "font-variation-settings",
                    "the input value is not a resolved axis map or `normal`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if entries.is_empty() && problem.is_none() {
        return None;
    }
    let source = problem
        .as_ref()
        .and_then(|(_, from)| from.clone())
        .or_else(|| primary_source.clone())
        .unwrap_or_else(|| {
            font_composition_fallback_source(element, "font variation axes: initial")
        });
    let axes = entries
        .iter()
        .map(|(tag, (value, origin))| sm::FontVariationAxis {
            tag: tag.clone(),
            value: *value,
            origin: *origin,
        })
        .collect::<Vec<_>>();
    if let Some((reason, from)) = problem {
        return Some((
            sm::StyleValue::Unresolved {
                text: from
                    .as_ref()
                    .map(|from| from.text.clone())
                    .unwrap_or_else(|| "font variation axes".into()),
                reason,
                refinement: (!axes.is_empty())
                    .then(|| Box::new(sm::StyleValue::FontVariationAxes { axes })),
            },
            from.unwrap_or(source),
        ));
    }
    Some((sm::StyleValue::FontVariationAxes { axes }, source))
}

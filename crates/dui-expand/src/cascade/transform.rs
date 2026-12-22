//! `transform`, `translate`, `rotate` and `scale` composed into one transform.

use super::css_wide::resolve_css_wide_keyword_before_mapping;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::presentation::{svg_presentation_attribute_applies, svg_presentation_attribute_name};
use super::rule_lookup::{exact_rule_ids, singleton};
use super::substitution::resolve_custom_properties;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// `translate(0px, 0px)`, the identity as a model transform list.
pub(super) fn identity_transform_value() -> sm::StyleValue {
    let zero = sm::Length {
        value: 0.0,
        unit: sm::LengthUnit::Px,
    };
    sm::StyleValue::Transforms {
        operations: vec![sm::TransformOperation::Translate(sm::TranslateOperation {
            translate: sm::TranslateAxes {
                x: zero.clone(),
                y: zero,
                z: None,
            },
        })],
    }
}

/// Whether the element sits inside a drawing and has a transform attribute of its own.
/// The outermost `svg` is a CSS box, where `none` is no transform at all.
pub(super) fn svg_child_with_transform_attribute(tree: &ElementTree, element: usize) -> bool {
    let record = tree.element(element);
    record.svg_namespace
        && record
            .parent
            .is_some_and(|parent| tree.element(parent).svg_namespace)
        && record.attrs.keys().any(|attr| {
            svg_presentation_attribute_name(attr) == Some("transform")
                && svg_presentation_attribute_applies(&record.tag, attr, "transform")
        })
}

pub(super) fn initial_transform_none_decision(decision: Decision) -> Decision {
    let Decision::Winner {
        value,
        declaration_css_property,
        ..
    } = &decision
    else {
        return decision;
    };
    if !matches!(
        declaration_css_property.as_str(),
        "transform" | "translate" | "rotate" | "scale"
    ) {
        return decision;
    }
    // `none` is no transform at all
    // (CSS Transforms 2 §5): it neither composes nor creates a stacking context, exactly like
    // an absent declaration. CSS-wide `initial` is resolved to this value before model
    // mapping. Extraction types the keyword directly while older or substituted
    // evidence can keep it as unresolved text.
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case("none")
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none")
    );
    if none { Decision::Absent } else { decision }
}

pub(super) fn initial_grid_template_none_decision(
    decision: Decision,
    property: sm::StyleProperty,
) -> Decision {
    let Decision::Winner { value, .. } = &decision else {
        return decision;
    };
    if !matches!(
        property,
        sm::StyleProperty::GridTemplateColumns
            | sm::StyleProperty::GridTemplateRows
            | sm::StyleProperty::GridColumnMinimum
    ) {
        return decision;
    }
    let none = matches!(
        value,
        sm::StyleValue::Unresolved { text, .. }
            if text.trim().eq_ignore_ascii_case("none")
    ) || matches!(
        value,
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("none")
    );
    if none { Decision::Absent } else { decision }
}

/// Cascade decision for one independent CSS Transforms 2 property (`translate`, `scale`
/// or `rotate`) evaluated on its own, so it can compose with the `transform` list winner
/// in the spec-defined order regardless of which declaration expansion happened to read.
pub(super) fn independent_transform_property_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    css_property: &str,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    // Only `transform` is also an SVG presentation attribute, which needs no rule.
    if rule_ids.is_empty() && !(css_property == "transform" && tree.element(element).svg_namespace)
    {
        return Decision::Absent;
    }
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_custom_properties(
        decision,
        sm::StyleProperty::Transform,
        &properties,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
    );
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        sm::StyleProperty::Transform,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        Some(rule_ids.identity),
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    initial_transform_none_decision(decision)
}

pub(super) fn independent_translate_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    independent_transform_property_decision(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        "translate",
    )
}

/// Whether the `offset-path` decision puts the element on a path. `none` has no offset
/// transform (Motion Path 1 §2.1).
pub(super) fn motion_path_present(decision: &Decision) -> bool {
    match decision {
        Decision::Absent => false,
        Decision::Unresolved { .. } => true,
        Decision::Winner { value, .. } => !matches!(
            value,
            sm::StyleValue::Unresolved { text: value, .. } | sm::StyleValue::Keyword { value }
                if value.trim().eq_ignore_ascii_case("none")
        ),
    }
}

fn empty_transform_value(value: &sm::StyleValue) -> bool {
    matches!(
        value,
        sm::StyleValue::Transforms { operations } if operations.is_empty()
    )
}

/// Compose the `transform` list winner with the independent CSS Transforms 2 property
/// winners. The spec composition equals the written order `translate rotate scale
/// <transform list>`; the model stores paint-time order, which is the reverse, so the
/// composed operations are the transform-list operations, then scale, then rotate, then
/// translate. Any unrepresentable or unresolved winner keeps the composed transform
/// explicitly unresolved rather than dropping it.
pub(super) fn compose_transform_decisions(
    transform: Decision,
    scale: Decision,
    translate: Decision,
    rotate: Decision,
    motion: bool,
) -> Decision {
    for decision in [&transform, &scale, &rotate, &translate] {
        if let Decision::Unresolved { .. } = decision {
            return (*decision).clone();
        }
    }
    // Paint-time composition order: transform-list operations first, then scale, then
    // rotate, then translate, because the model list is the reverse of the spec's written order.
    let mut operations = Vec::new();
    let mut provenance = None;
    for decision in [&transform, &scale, &rotate, &translate] {
        let Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } = decision
        else {
            continue;
        };
        if empty_transform_value(value) {
            continue;
        }
        let sm::StyleValue::Transforms {
            operations: winner_operations,
        } = value
        else {
            if matches!(value, sm::StyleValue::Unresolved { .. }) {
                return (*decision).clone();
            }
            let reason = format!(
                "CSS {declaration_css_property} winner cannot be represented in 2D transform composition"
            );
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: Some(from.clone()),
            };
        };
        if provenance.is_none() {
            provenance = Some((
                from.clone(),
                rule_id.clone(),
                declaration_css_property.clone(),
            ));
        }
        operations.extend(winner_operations.iter().cloned());
        // CSS Transforms 2 §6: the offset transform of a motion path composes between
        // `transform` and the individual transform properties.
        if motion && std::ptr::eq(decision, &transform) {
            operations.push(sm::TransformOperation::Offset(sm::OffsetOperation {
                offset: sm::OffsetSlot::Path,
            }));
        }
    }
    if motion
        && !operations.is_empty()
        && !operations
            .iter()
            .any(|operation| matches!(operation, sm::TransformOperation::Offset(_)))
    {
        // Only individual transform properties: the offset transform comes after them
        // in paint order, at the start of the list.
        operations.insert(
            0,
            sm::TransformOperation::Offset(sm::OffsetOperation {
                offset: sm::OffsetSlot::Path,
            }),
        );
    }
    if operations.is_empty() {
        return Decision::Absent;
    }
    match provenance {
        Some((from, rule_id, declaration_css_property)) => Decision::Winner {
            value: sm::StyleValue::Transforms { operations },
            from,
            rule_id,
            declaration_css_property,
        },
        None => Decision::Absent,
    }
}

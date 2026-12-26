//! `transform`, `translate`, `rotate` and `scale` composed into one transform.

pub(super) mod font;

use super::animation_override::css_animation_may_override;
use super::css_wide::unresolved_css_wide_decision;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::inline::Sheets;
use super::longhand::decide_longhand;
use super::presentation::{svg_presentation_attribute_applies, svg_presentation_attribute_name};
use super::rule_lookup::exact_rule_ids;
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
    record.namespace.is_svg()
        && record
            .parent
            .is_some_and(|parent| tree.element(parent).namespace.is_svg())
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
    ctx: ElementCascadeCtx<'_>,
    css_property: &str,
) -> Decision {
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
    // Only `transform` is also an SVG presentation attribute, which needs no rule.
    if rule_ids.is_empty()
        && !(css_property == "transform" && ctx.tree.element(ctx.element).namespace.is_svg())
    {
        return Decision::Absent;
    }
    // Keep an important `none` until inline competition has finished.
    decide_longhand(ctx, &rule_ids, sm::StyleProperty::Transform, css_property)
}

/// CSS Cascade 5 §7.2: inherit the computed value of this longhand alone.
/// An omitted value stops the search at `none`. Only another explicit request
/// continues the chain. Keep the requesting declaration as the child's source.
pub(super) fn resolve_transform_inherit(
    mut sheets: Sheets<'_>,
    name: &str,
    decision: Decision,
) -> Decision {
    let Decision::Winner {
        value: sm::StyleValue::Keyword { value },
        from,
        ..
    } = &decision
    else {
        return decision;
    };
    if value != "inherit" {
        return decision;
    }
    let unknown = |reason: &str| {
        unresolved_css_wide_decision(
            format!("Cannot prove inherited CSS {name}: {reason}"),
            from.clone(),
        )
    };
    while let Some(parent) = sheets.ctx.tree.element(sheets.ctx.element).parent {
        sheets.ctx = sheets.ctx.at(parent);
        if css_animation_may_override(sheets.ctx, sheets.settled_execution, name) {
            return unknown("an animation may change the parent's value");
        }
        let input = &sheets.ctx.tree.element(parent).inline_transform;
        match input.part(sheets, name) {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "inherit" => continue,
            Decision::Absent => break,
            Decision::Unresolved { reason, .. } => return unknown(&reason),
            Decision::Winner { mut value, .. } => {
                if let sm::StyleValue::Transforms { operations } = &mut value
                    && let Err(reason) = freeze_distances(sheets, operations)
                {
                    return unknown(reason);
                }
                return decision.with_value(value);
            }
        }
    }
    decision.with_value(sm::StyleValue::Keyword {
        value: "none".into(),
    })
}

/// Only local units need the declaring element. Percentages stay relative
/// to the inheriting element's reference box, even beside a frozen distance.
fn freeze_distances(
    sheets: Sheets<'_>,
    operations: &mut [sm::TransformOperation],
) -> Result<(), &'static str> {
    use sm::{LengthUnit as U, TransformOperation as Op};
    let mut size = None;
    let mut freeze = |length: &mut sm::Length| {
        if length.unit == U::Em {
            let px = size
                .get_or_insert_with(|| font::specified_px(sheets))
                .ok_or("the declaring element's font size is unproven")?;
            length.value *= px;
            if !length.value.is_finite() {
                return Err("the inherited distance is not finite");
            }
            length.unit = U::Px;
        } else if matches!(length.unit, U::Ex | U::Ch | U::Cap | U::Ic | U::Lh) {
            return Err("font metrics are required");
        } else if super::inherit::length::container_unit(length.unit) {
            return Err("container metrics are required");
        }
        Ok(())
    };
    for operation in operations {
        match operation {
            Op::Translate(op) => {
                freeze(&mut op.translate.x)?;
                freeze(&mut op.translate.y)?;
                if let Some(z) = &mut op.translate.z {
                    freeze(z)?;
                }
            }
            Op::Perspective(op) => {
                if let Some(distance) = &mut op.perspective.distance {
                    freeze(distance)?;
                }
            }
            Op::Scale(_)
            | Op::Rotate(_)
            | Op::Rotate3d(_)
            | Op::Skew(_)
            | Op::Matrix(_)
            | Op::Matrix3d(_) => {}
            Op::Offset(_) | Op::TranslateInContainer(_) => {
                return Err("layout geometry is required");
            }
        }
    }
    Ok(())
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

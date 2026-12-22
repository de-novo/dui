//! Whether logical declarations may compete with a physical property on an element.

use super::animation_override::animation_override_evidence;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{AnimationLookup, AnimationOverrideEvidence, Tri};
use super::rule_lookup::{exact_rule_ids, rule_index_by_id};
use super::rule_state::rule_state;

pub(super) fn physical_size_property(css_property: &str) -> bool {
    matches!(
        css_property,
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height"
    )
}

/// Whether any evidence can make a logical size longhand compete with a physical size.
/// Physical sizes do not intrinsically depend on writing mode; the writing proof is
/// needed only when a logical size declaration, inline style, unknown sheet or
/// animation can enter the same cascade. Logical sizes are not inherited, so only the
/// element's own inline evidence is relevant here.
pub(super) fn size_logical_competition_may_apply(
    ctx: ElementCascadeCtx<'_>,
    settled_execution: bool,
) -> bool {
    const LOGICAL_SIZES: [&str; 6] = [
        "inline-size",
        "block-size",
        "min-inline-size",
        "min-block-size",
        "max-inline-size",
        "max-block-size",
    ];
    let inline = ctx.tree.element(ctx.element).inline_logical_size_possible;
    logical_competition_may_apply(ctx, settled_execution, &LOGICAL_SIZES, inline)
}

/// Whether a logical corner shape can compete with a physical one on this element. A
/// physical corner does not depend on the writing mode when none can.
pub(super) fn corner_logical_competition_may_apply(
    ctx: ElementCascadeCtx<'_>,
    settled_execution: bool,
) -> bool {
    let logical: Vec<&str> = dui_css::simple::LOGICAL_CORNER_SHAPES
        .iter()
        .map(|(logical, _)| *logical)
        .chain([
            "corner-block-start-shape",
            "corner-block-end-shape",
            "corner-inline-start-shape",
            "corner-inline-end-shape",
        ])
        .collect();
    let inline = ctx.tree.element(ctx.element).inline_style_possible;
    logical_competition_may_apply(ctx, settled_execution, &logical, inline)
}

#[allow(clippy::too_many_arguments)]
fn logical_competition_may_apply(
    ctx: ElementCascadeCtx<'_>,
    settled_execution: bool,
    logical: &[&str],
    inline_possible: bool,
) -> bool {
    let record = ctx.tree.element(ctx.element);
    if inline_possible || record.attrs_open {
        return true;
    }
    for &property in logical {
        for id in exact_rule_ids(ctx.table, ctx.tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(ctx.table, ctx.tree.table_identity, id) else {
                return true;
            };
            if rule_state(&ctx.table.rules[index], index, ctx).0 != Tri::No {
                return true;
            }
        }
    }
    match animation_override_evidence(ctx, AnimationLookup::Property { settled_execution }).as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties
            .iter()
            .any(|animated| logical.contains(&animated.as_str())),
    }
}

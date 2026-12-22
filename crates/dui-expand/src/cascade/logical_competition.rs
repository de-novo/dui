//! Whether logical declarations may compete with a physical property on an element.

use super::animation_override::animation_override_evidence;
use super::element_tree::ElementTree;
use super::evidence::{AnimationLookup, AnimationOverrideEvidence, Tri};
use super::rule_lookup::{exact_rule_ids, rule_index_by_id};
use super::rule_state::rule_state;
use crate::options::Viewport;
use dui_core::source_model as sm;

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
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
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
    let inline = tree.element(element).inline_logical_size_possible;
    logical_competition_may_apply(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        &LOGICAL_SIZES,
        inline,
    )
}

/// Whether a logical corner shape can compete with a physical one on this element. A
/// physical corner does not depend on the writing mode when none can.
pub(super) fn corner_logical_competition_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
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
    let inline = tree.element(element).inline_style_possible;
    logical_competition_may_apply(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        &logical,
        inline,
    )
}

#[allow(clippy::too_many_arguments)]
fn logical_competition_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    logical: &[&str],
    inline_possible: bool,
) -> bool {
    let record = tree.element(element);
    if inline_possible || record.attrs_open {
        return true;
    }
    for &property in logical {
        for id in exact_rule_ids(table, tree.table_identity, property).iter() {
            let Some(index) = rule_index_by_id(table, tree.table_identity, id) else {
                return true;
            };
            if rule_state(
                &table.rules[index],
                index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
            {
                return true;
            }
        }
    }
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties
            .iter()
            .any(|animated| logical.contains(&animated.as_str())),
    }
}

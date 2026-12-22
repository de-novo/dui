//! The container features and `display` values that decide whether size containment applies.

use crate::cascade::decide_simple::decide_simple;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{Decision, Tri, WritingProof, unresolved_decision};
use crate::cascade::logical_competitors::{logical_competitors, logical_competitors_in};
use crate::cascade::rule_lookup::{exact_rule_ids, inferred_candidate_rule_ids, singleton};
use crate::cascade::writing_proof::writing_proof;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub(super) type ContainerResolutionCache = BTreeMap<(usize, usize, Option<String>, bool), Tri>;

thread_local! {
    pub(super) static CONTAINER_EVAL_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    pub(super) static CONTAINER_RESOLUTION_CACHE: RefCell<ContainerResolutionCache> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Decide one non-inherited keyword/length property on one element as container-establishing
/// evidence. Only proven winners or proven absence count; everything else is uncertainty.
pub(super) fn container_side_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    let properties = singleton(css_property);
    decide_simple(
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
    )
}

pub(super) fn container_horizontal_side_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
    let mut properties = singleton(css_property);
    if logical_competitors(css_property).is_some() {
        let rule_ids_of = |property| {
            exact_rule_ids(table, tree.table_identity, property)
                .iter()
                .cloned()
                .collect()
        };
        match writing_proof(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            rule_ids_of("direction"),
            rule_ids_of("writing-mode"),
            false,
        ) {
            WritingProof::Proven(mode) => {
                if let Some(competitors) = logical_competitors_in(css_property, mode) {
                    properties.extend(competitors.iter().cloned());
                }
            }
            WritingProof::Unknown => {
                let reason = "document writing mode or direction is unproven".to_owned();
                return unresolved_decision(reason.clone(), vec![reason]);
            }
        }
    }
    decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        Some(css_property),
        None,
        Some(rule_ids.identity),
    )
}

/// Whether one unsupported feature is a block-axis or two-axis size feature. Those
/// features require `container-type: size`; an inline-size container is not eligible for
/// the query at all, even when Boolean short-circuiting would make the leaf irrelevant
/// (CSS Containment 3 §4.4 and the WPT unsupported-axis cases).
fn unsupported_container_feature_requires_size(reason: &str) -> bool {
    let Some(feature) = reason.strip_prefix("container-feature:") else {
        return false;
    };
    if feature.starts_with("style") {
        return false;
    }
    let decoded = dui_css::syntax::unescape_css(feature).to_ascii_lowercase();
    [&feature.to_ascii_lowercase(), &decoded]
        .into_iter()
        .any(|text| {
            text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .any(|word| {
                    matches!(
                        word,
                        "height"
                            | "min-height"
                            | "max-height"
                            | "block-size"
                            | "min-block-size"
                            | "max-block-size"
                            | "aspect-ratio"
                            | "min-aspect-ratio"
                            | "max-aspect-ratio"
                            | "orientation"
                    )
                })
        })
}

pub(super) fn container_condition_requires_size(
    condition: &sm::BuiltCssContainerCondition,
) -> bool {
    condition
        .unsupported
        .iter()
        .any(|reason| unsupported_container_feature_requires_size(reason))
}

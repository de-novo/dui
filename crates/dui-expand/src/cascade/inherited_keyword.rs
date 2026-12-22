//! The keyword an element inherits for a property, walking up its ancestors.

use super::candidates::Candidates;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{Decision, InheritedKeyword};
use super::rule_lookup::{exact_rule_ids, singleton};
use dui_core::source_model as sm;

pub(super) fn inherited_keyword(ctx: ElementCascadeCtx<'_>, property: &str) -> InheritedKeyword {
    // Each hop follows a parent in this finite tree. Reuse one candidate list
    // even when a deeply nested component inherits all the way to the root.
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, property);
    let properties = singleton(property);
    let mut current = ctx.element;
    for _ in 0..ctx.tree.elements.len() {
        if let Some(value) = ctx
            .tree
            .element(current)
            .inline_custom_properties
            .get(property)
        {
            match value.as_str() {
                "inherit" | "unset" => {
                    let Some(parent) = ctx.tree.element(current).parent else {
                        return InheritedKeyword::Initial;
                    };
                    current = parent;
                    continue;
                }
                "initial" => return InheritedKeyword::Initial,
                "revert" | "revert-layer" => return InheritedKeyword::Unknown,
                _ => return InheritedKeyword::Value(value.clone()),
            }
        }
        match decide_simple(
            ctx.at(current),
            Candidates::interned(&rule_ids, &properties),
        ) {
            Decision::Absent => {}
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => match value.as_str() {
                "inherit" | "unset" => {}
                "initial" => return InheritedKeyword::Initial,
                "revert" | "revert-layer" => return InheritedKeyword::Unknown,
                _ => return InheritedKeyword::Value(value),
            },
            Decision::Winner { .. } | Decision::Unresolved { .. } => {
                return InheritedKeyword::Unknown;
            }
        }
        let Some(parent) = ctx.tree.element(current).parent else {
            return InheritedKeyword::Initial;
        };
        current = parent;
    }
    // A cycle cannot supply an inherited value.
    InheritedKeyword::Unknown
}

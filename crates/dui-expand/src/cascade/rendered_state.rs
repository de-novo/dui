//! Whether each element is rendered at all, from its own and its ancestors' `display`.

use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{Decision, Tri};
use super::rule_lookup::{exact_rule_ids, singleton};
use crate::cascade::selectors::state::attr_presence_state;
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(super) fn compute_rendered_states(
    table: &sm::BuiltCssCascade,
    tree: &mut ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    let rule_ids = exact_rule_ids(table, tree.table_identity, "display")
        .iter()
        .cloned()
        .collect();
    let set = sm::BuiltCssCandidateSet {
        id: "display-prepass".into(),
        rule_ids,
    };
    let mut local = Vec::with_capacity(tree.elements.len());
    for index in 0..tree.elements.len() {
        let properties = singleton("display");
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: index,
                viewport,
                color_scheme,
            },
            &set.rule_ids,
            &properties,
            None,
            None,
            None,
        );
        let explicit_display = matches!(decision, Decision::Winner { .. });
        let mut state = match decision {
            Decision::Absent => Tri::Yes,
            Decision::Winner { value, .. } => match value {
                sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("none") => Tri::No,
                sm::StyleValue::Keyword { .. } => Tri::Yes,
                _ => Tri::Maybe,
            },
            Decision::Unresolved { .. } => Tri::Maybe,
        };
        match attr_presence_state(&tree.elements[index], "hidden") {
            Tri::Yes if !explicit_display => state = Tri::No,
            Tri::Yes => state = state.and(Tri::Maybe),
            Tri::Maybe => state = state.and(Tri::Maybe),
            Tri::No => {}
        }
        local.push(if tree.elements[index].inline_display {
            Tri::Maybe
        } else {
            state
        });
    }
    for (index, local_state) in local.iter().enumerate() {
        let inherited = tree.elements[index]
            .parent
            .map(|parent| tree.elements[parent].rendered)
            .unwrap_or(Tri::Yes);
        tree.elements[index].rendered = (*local_state).and(inherited);
    }
}

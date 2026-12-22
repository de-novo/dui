//! One container condition: its name, query and width bounds.

use super::names::container_name_token_end;
use super::query::{ContainerQueryParser, collect_container_logic_unsupported};
use super::size::merge_width_bound;
use crate::cascade::ident::container_name_ident;
use dui_core::source_model as m;

/// Copy the legacy conjunctive representation when the tree is exactly a conjunction.
/// Negation, disjunction and parentheses that change grouping need the structured tree.
fn plain_container_conjunction(
    logic: &m::BuiltCssContainerLogic,
    out: &mut m::BuiltCssContainerCondition,
) -> bool {
    let mut width_leaves = Vec::new();
    let mut stack = vec![logic];
    while let Some(current) = stack.pop() {
        match current {
            m::BuiltCssContainerLogic::Width { .. } => width_leaves.push(current),
            // An unsupported conjunct is still part of the Boolean value. Collapsing the
            // width leaves into the legacy fields would silently drop it.
            m::BuiltCssContainerLogic::Unsupported { .. } => return false,
            m::BuiltCssContainerLogic::And { queries } => stack.extend(queries.iter()),
            m::BuiltCssContainerLogic::Not { .. } | m::BuiltCssContainerLogic::Or { .. } => {
                return false;
            }
        }
    }
    let mut min_width = None;
    let mut max_width = None;
    let mut legacy_inline_size = false;
    for leaf in width_leaves {
        let m::BuiltCssContainerLogic::Width {
            min_width: leaf_min,
            min_width_exclusive,
            max_width: leaf_max,
            max_width_exclusive,
            inline_size,
        } = leaf
        else {
            continue;
        };
        // The legacy fields have inclusive semantics. Keep strict range comparisons in
        // the typed tree rather than approximating them with floating-point neighbors.
        if *min_width_exclusive || *max_width_exclusive {
            return false;
        }
        legacy_inline_size |= *inline_size;
        if let Some(min) = leaf_min
            && !merge_width_bound(&mut min_width, min.clone(), false, true)
        {
            return false;
        }
        if let Some(max) = leaf_max
            && !merge_width_bound(&mut max_width, max.clone(), false, false)
        {
            return false;
        }
    }
    out.inline_size = legacy_inline_size;
    out.min_width = min_width.map(|(length, _)| length);
    out.max_width = max_width.map(|(length, _)| length);
    true
}

/// Container facts for one `@container` prelude (CSS Containment 3 §4.4). Width and
/// inline-size leaves are structured. Boolean combinations over those leaves keep a
/// typed tree for tri-state evaluation; non-width and style features stay explicit
/// unsupported leaves rather than becoming false.
pub fn container_condition(prelude: &str) -> m::BuiltCssContainerCondition {
    let compact = prelude.trim();
    let mut out = m::BuiltCssContainerCondition {
        query: compact.into(),
        name: None,
        min_width: None,
        max_width: None,
        inline_size: false,
        logic: None,
        unsupported: vec![],
    };
    let mut query = compact.trim_start();
    if !query.starts_with('(') {
        let token_end = container_name_token_end(query);
        let token = &query[..token_end];
        if let Some(name) = container_name_ident(token) {
            // Container names are custom identifiers and therefore case-sensitive;
            // only the query operators and feature spelling are ASCII-insensitive.
            out.name = Some(name);
            query = query[token_end..].trim_start();
        }
    }
    let lower = query.to_ascii_lowercase();
    let rest = lower.as_str().trim_start();
    if rest.is_empty() {
        out.unsupported.push(format!("container-logic:{compact}"));
        return out;
    }
    let Some(logic) = ContainerQueryParser::new(rest).parse() else {
        out.unsupported.push(format!("container-logic:{compact}"));
        return out;
    };
    collect_container_logic_unsupported(&logic, &mut out.unsupported);
    if !plain_container_conjunction(&logic, &mut out) {
        out.logic = Some(logic);
    }
    out.unsupported.sort();
    out.unsupported.dedup();
    out
}

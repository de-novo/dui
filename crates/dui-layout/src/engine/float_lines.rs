//! Shortens lines beside floats.

use super::{
    float_shape,
    inline::tokens::has_anywhere,
    leaf_context::FloatRect,
    output::{BoxNode, LayoutError, LayoutFacts, NodeLayoutFacts},
    tree_build::{builder::Builder, record::record_unresolved},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct BoxGeometry<'a> {
    node: &'a BoxNode,
    participating_bfc: &'a str,
    establishes_bfc: bool,
    float_applies: bool,
}

fn float_applies(fact: &NodeLayoutFacts, parent_display: Option<&str>) -> bool {
    fact.float.is_some()
        && !matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
        && !matches!(
            parent_display,
            Some("flex" | "inline-flex" | "grid" | "inline-grid")
        )
}

fn box_establishes_bfc(
    node: &BoxNode,
    facts: &LayoutFacts,
    root: bool,
    parent_display: Option<&str>,
) -> bool {
    if root {
        return true;
    }
    let Some(fact) = facts.get(&node.id) else {
        return false;
    };
    float_applies(fact, parent_display)
        // HTML §15.3.13: a fieldset establishes a block formatting context.
        || (node.tag.as_deref() == Some("fieldset") && fact.display.as_deref() == Some("block"))
        // CSS Overflow 4 §continue: a line-clamp container is an independent BFC.
        || fact.max_lines.is_some()
        || matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
        || matches!(
            fact.display.as_deref(),
            Some(
                "flow-root"
                    | "inline-block"
                    | "table"
                    | "inline-table"
                    | "table-cell"
                    | "table-caption"
                    | "flex"
                    | "inline-flex"
                    | "grid"
                    | "inline-grid"
            )
        )
        || fact
            .overflow_x
            .as_deref()
            .is_some_and(|value| value != "visible")
        || fact
            .overflow_y
            .as_deref()
            .is_some_and(|value| value != "visible")
}

fn collect_box_geometry<'a>(
    node: &'a BoxNode,
    facts: &'a LayoutFacts,
    participating_bfc: &'a str,
    root: bool,
    parent_display: Option<&'a str>,
    out: &mut Vec<BoxGeometry<'a>>,
) {
    let establishes = box_establishes_bfc(node, facts, root, parent_display);
    let float_applies = facts
        .get(&node.id)
        .is_some_and(|fact| float_applies(fact, parent_display));
    out.push(BoxGeometry {
        node,
        participating_bfc,
        establishes_bfc: establishes,
        float_applies,
    });
    let child_bfc = if establishes {
        node.id.as_str()
    } else {
        participating_bfc
    };
    let display = facts.get(&node.id).and_then(|fact| fact.display.as_deref());
    for child in &node.children {
        collect_box_geometry(child, facts, child_bfc, false, display, out);
    }
}

/// Margin-box rectangles of floats, translated into each inline container's content
/// coordinate system. Only floats participating in the same block formatting context
/// shorten that container's line boxes (CSS 2.1 §9.4.2, §9.5 and §10.6.7).
pub(super) fn float_line_constraints(
    root_box: &BoxNode,
    facts: &LayoutFacts,
    shapes: &BTreeMap<String, std::sync::Arc<float_shape::FloatShape>>,
) -> BTreeMap<String, Vec<FloatRect>> {
    let mut geometry = Vec::new();
    collect_box_geometry(
        root_box,
        facts,
        root_box.id.as_str(),
        true,
        None,
        &mut geometry,
    );
    let floats: Vec<_> = geometry
        .iter()
        .filter_map(|entry| {
            if !entry.float_applies {
                return None;
            }
            let fact = facts.get(&entry.node.id)?;
            let side = fact.float.as_deref()?;
            Some((
                entry.participating_bfc,
                entry.node,
                fact.margin,
                side == "left",
                fact.relative_offset,
            ))
        })
        .collect();
    let mut out = BTreeMap::<String, Vec<FloatRect>>::new();
    for target in &geometry {
        let target_bfc = if target.establishes_bfc {
            target.node.id.as_str()
        } else {
            target.participating_bfc
        };
        let content_x = target.node.x + target.node.border.left + target.node.padding.left;
        let content_y = target.node.y + target.node.border.top + target.node.padding.top;
        let rects: Vec<FloatRect> = floats
            .iter()
            .filter(|(float_bfc, float_node, _, _, _)| {
                *float_bfc == target_bfc && float_node.id != target.node.id
            })
            .map(|(_, float_node, margin, left_float, (dx, dy))| FloatRect {
                id: float_node.id.clone(),
                // The unmoved place of a relatively positioned float.
                top: float_node.y - dy - margin.top - content_y,
                bottom: float_node.y - dy + float_node.height + margin.bottom - content_y,
                left: float_node.x - dx - margin.left - content_x,
                right: float_node.x - dx + float_node.width + margin.right - content_x,
                left_float: *left_float,
                shape: shapes.get(&float_node.id).cloned(),
            })
            .collect();
        if !rects.is_empty() {
            out.insert(target.node.id.clone(), rects);
        }
    }
    out
}

/// The floats beside each run of inline content between two blocks, as wide as they are
/// together. They are in the inline formatting context of the run.
pub(super) fn floats_on_lines(
    node: &BoxNode,
    facts: &LayoutFacts,
    widths: &mut BTreeMap<String, f64>,
) {
    let display = facts.get(&node.id).and_then(|fact| fact.display.as_deref());
    let mut runs: Vec<&str> = Vec::new();
    let mut floats = 0.0;
    let mut end = |runs: &mut Vec<&str>, floats: &mut f64| {
        let width = std::mem::take(floats);
        if let [run] = runs.as_slice()
            && width > 0.0
        {
            widths.insert((*run).to_owned(), width);
        }
        runs.clear();
    };
    for child in &node.children {
        let fact = facts.get(&child.id);
        if let Some(fact) = fact.filter(|fact| float_applies(fact, display)) {
            floats += child.width + fact.margin.left + fact.margin.right;
        } else if child.kind == "anonymous-block" {
            runs.push(&child.id);
        } else if fact
            .is_none_or(|fact| !matches!(fact.position.as_deref(), Some("absolute" | "fixed")))
        {
            end(&mut runs, &mut floats);
        }
    }
    end(&mut runs, &mut floats);
    for child in &node.children {
        floats_on_lines(child, facts, widths);
    }
}

pub(super) fn update_float_line_contexts(
    builder: &mut Builder<'_>,
    constraints: &BTreeMap<String, Vec<FloatRect>>,
    widths: &BTreeMap<String, f64>,
) -> Result<Vec<String>, LayoutError> {
    let mut updates = Vec::new();
    for record in &mut builder.records {
        if record.inline_tokens.is_empty() {
            continue;
        }
        let rects = constraints
            .get(&record.model_id)
            .cloned()
            .unwrap_or_default();
        if !rects.is_empty() && record.inline_tokens.iter().any(has_anywhere) {
            record_unresolved(record, "overflow-wrap anywhere with variable float widths");
        }
        let on_line = widths.get(&record.model_id).copied().unwrap_or(0.0);
        let context = builder.tree.get_node_context(record.taffy);
        let same = context.map_or(rects.is_empty() && on_line == 0.0, |context| {
            context.float_rects == rects && (context.floats_on_line - on_line).abs() < 0.01
        });
        if !same {
            updates.push((record.taffy, record.model_id.clone(), rects, on_line));
        }
    }
    let updated_ids = updates
        .iter()
        .map(|(_, model_id, _, _)| model_id.clone())
        .collect::<Vec<_>>();
    for (node, _, rects, on_line) in updates {
        if let Some(context) = builder.tree.get_node_context_mut(node) {
            context.float_rects = rects;
            context.floats_on_line = on_line;
        }
        builder
            .tree
            .mark_dirty(node)
            .map_err(|error| LayoutError(error.to_string()))?;
    }
    Ok(updated_ids)
}

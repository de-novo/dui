//! The baseline an inline-block aligns by in its line (CSS 2.1 §10.8.1, CSS Inline 3
//! §baseline-source, CSS Box Alignment 3 §9.1).

use super::{BoxNode, ComputedStyle, InlineItem, LayoutFacts, keyword};
use dui_core::source_model as sm;

/// Which baseline set of the box is aligned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rule {
    /// The baseline of the first line box in normal flow.
    First,
    /// The baseline of the last line box in normal flow.
    Last,
    /// The bottom margin edge: an inline-block scroll container with `baseline-source: auto`
    /// (CSS Box Alignment 3 §9.1 keeps this for legacy reasons).
    MarginEdge,
}

impl Rule {
    /// `auto` aligns an inline-block by its last baseline and every other box by its first.
    /// Only inline-blocks are taken from their line boxes here; flex and grid containers
    /// align by their items, which this module does not resolve.
    pub fn of(style: &ComputedStyle, display: &str) -> Option<Self> {
        if display != "inline-block" {
            return None;
        }
        Some(
            match keyword(&style.values, sm::StyleProperty::BaselineSource).unwrap_or("auto") {
                "first" => Self::First,
                "last" => Self::Last,
                _ if scrolls(style) => Self::MarginEdge,
                _ => Self::Last,
            },
        )
    }
}

fn scrolls(style: &ComputedStyle) -> bool {
    [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY]
        .into_iter()
        .any(|axis| {
            !matches!(
                keyword(&style.values, axis),
                None | Some("visible" | "clip")
            )
        })
}

/// The reason kept on a flex or grid inline box whose `baseline-source` asks for a
/// baseline this module does not resolve.
const ITEM_BASELINES: &str = "baselineSource: the baselines of inline flex and grid containers come from their items, which are not resolved";

pub(super) fn unresolved(style: &ComputedStyle, display: &str) -> Option<&'static str> {
    let chosen = keyword(&style.values, sm::StyleProperty::BaselineSource)
        .is_some_and(|value| value != "auto");
    (chosen && matches!(display, "inline-flex" | "inline-grid")).then_some(ITEM_BASELINES)
}

/// Distance of the chosen line baseline below the border-box top of `root`, or `None` when
/// the box has line boxes this module cannot see: lines that hold only atomic boxes keep
/// their baseline in the line layout, not in the box tree.
fn line_baseline(root: &BoxNode, facts: &LayoutFacts, last: bool) -> Option<Option<f64>> {
    let mut found = None::<f64>;
    let mut hidden = false;
    collect(root, facts, last, &mut found, &mut hidden);
    if hidden && found.is_none() {
        return None;
    }
    Some(found.map(|baseline| baseline - root.y))
}

fn collect(
    node: &BoxNode,
    facts: &LayoutFacts,
    last: bool,
    found: &mut Option<f64>,
    hidden: &mut bool,
) {
    for line in &node.text_lines {
        let better = found.is_none_or(|known| {
            if last {
                line.baseline > known
            } else {
                line.baseline < known
            }
        });
        if better {
            *found = Some(line.baseline);
        }
    }
    for child in &node.children {
        let Some(fact) = facts.get(&child.id) else {
            continue;
        };
        let out_of_flow =
            fact.float.is_some() || matches!(fact.position.as_deref(), Some("absolute" | "fixed"));
        match fact.inline_item {
            _ if out_of_flow => {}
            // An atomic box sits in a line box whose baseline is not in the tree.
            Some(true) => *hidden = true,
            Some(false) | None => collect(child, facts, last, found, hidden),
        }
    }
}

/// Whether the item's baseline was taken from its laid-out lines, so the box is placed by
/// that baseline rather than centred in the line.
pub(super) fn placed(item: &InlineItem) -> bool {
    item.subtree
        .as_ref()
        .is_some_and(|subtree| subtree.baseline.is_some() && subtree.root.is_some())
}

/// Moves the item's content ascent and descent to the baseline its rule picks from the
/// laid-out subtree. Items without a rule, or whose baseline is not visible, keep the
/// values the line measurement gave them.
pub(super) fn apply(item: &mut InlineItem) {
    let Some(subtree) = item.subtree.as_ref() else {
        return;
    };
    let (Some(rule), Some(root)) = (subtree.baseline, subtree.root.as_deref()) else {
        return;
    };
    let height = item.border_box_height.unwrap_or(root.height);
    let from_top = match rule {
        Rule::MarginEdge => Some(height + item.margin_bottom),
        Rule::First | Rule::Last => match line_baseline(root, &subtree.facts, rule == Rule::Last) {
            None => return,
            Some(Some(baseline)) => Some(baseline),
            // CSS 2.1 §10.8.1: no in-flow line box puts the baseline on the bottom margin edge.
            Some(None) => Some(height + item.margin_bottom),
        },
    };
    let Some(from_top) = from_top else {
        return;
    };
    item.inline_content_ascent = from_top - item.vertical_start;
    item.inline_content_descent = height - from_top - item.vertical_end;
}

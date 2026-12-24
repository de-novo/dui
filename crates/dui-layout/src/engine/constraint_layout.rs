//! `edgeConstraint`: children placed by linear constraints between their edges, centers,
//! baselines and sizes (Android `ConstraintLayout` and `RelativeLayout`, UIKit and AppKit
//! Auto Layout, GTK `ConstraintLayout`, Qt `anchors`).
//!
//! A parent with constrained children is a constraint layout. Its constrained children leave
//! the flow and are measured with their content, as absolutely positioned boxes of automatic
//! size are. [`solve`] places them in the parent's content box; layout then gives them those
//! insets and sizes. [`passes`] measures again where a rule gives a box another width, and
//! sizes a parent that nothing else sizes around its children. The rules hold for the
//! alignment rectangle of a box, which is its frame less its `opticalInset*`. Margins take no
//! part: a converter writes them as constants of the rules. Chains are written on the parent.

mod grammar;
mod passes;
mod simplex;
pub(super) mod solve;

use super::{
    output::LayoutError,
    placed_children,
    reasons::push_unresolved_once,
    style_values::{keyword, number},
    tree_build::{builder::Builder, record::Record},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{AvailableSpace, NodeId, prelude::Size};

/// The `edgeConstraint` text of a box and its direction.
#[derive(Clone, Debug)]
pub(super) struct Constrained {
    text: String,
    rtl: bool,
    keeps: solve::Keeps,
}

/// The priorities at which a box keeps to its measured size, in place of the defaults.
fn keeps(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> solve::Keeps {
    let auto = solve::Keeps::default();
    let of = |property, auto: f64| number(values, property).unwrap_or(auto);
    solve::Keeps {
        hugging: [
            of(sm::StyleProperty::ContentHuggingX, auto.hugging[0]),
            of(sm::StyleProperty::ContentHuggingY, auto.hugging[1]),
        ],
        resistance: [
            of(sm::StyleProperty::ContentResistanceX, auto.resistance[0]),
            of(sm::StyleProperty::ContentResistanceY, auto.resistance[1]),
        ],
    }
}

impl Constrained {
    /// The constraint text of computed `values`, if any.
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        let text = keyword(values, sm::StyleProperty::EdgeConstraint)?;
        (text != "none").then(|| Self {
            text: text.to_owned(),
            rtl: keyword(values, sm::StyleProperty::WritingDirection) == Some("rtl"),
            keeps: keeps(values),
        })
    }
}

/// One constraint layout: the parent record and its constrained child records.
struct Group {
    parent: usize,
    children: Vec<usize>,
}

/// Place the constrained children of every constraint layout.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let groups = groups(builder);
    if groups.is_empty() {
        return Ok(());
    }
    for group in &groups {
        placed_children::take_out_of_flow(builder, group.parent, &group.children)?;
    }
    builder.compute_layout(root, available)?;
    passes::run(builder, &groups, root, available)?;
    builder.compute_layout(root, available)
}

fn groups(builder: &Builder<'_>) -> Vec<Group> {
    let by_node: BTreeMap<u64, usize> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, record) in builder.records.iter().enumerate() {
        if !builder.edge_constraints.contains_key(&record.model_id) {
            continue;
        }
        let Some(parent) = record.parent.and_then(|node| by_node.get(&u64::from(node))) else {
            continue;
        };
        groups.entry(*parent).or_default().push(index);
    }
    groups
        .into_iter()
        .map(|(parent, children)| Group { parent, children })
        .collect()
}

/// The entries of a text, reporting it on the record when it cannot be read.
fn entries(record: &mut Record, text: &str) -> Vec<grammar::Entry> {
    match grammar::parse(text) {
        Ok(entries) => entries,
        Err(problem) => {
            push_unresolved_once(
                &mut record.unresolved,
                &format!("edgeConstraint cannot be read: {problem}"),
            );
            Vec::new()
        }
    }
}

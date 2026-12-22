//! `edgeConstraint`: children placed by linear constraints between their edges, centers,
//! baselines and sizes (Android `ConstraintLayout` and `RelativeLayout`, UIKit and AppKit
//! Auto Layout, GTK `ConstraintLayout`, Qt `anchors`).
//!
//! A parent with constrained children is a constraint layout. Its constrained children leave
//! the flow and are measured with their content, as absolutely positioned boxes of automatic
//! size are. [`solve`] places them in the parent's content box; layout then gives them those
//! insets and sizes. Margins take no part: a converter writes them as constants of the
//! rules. Chains are written on the parent.

mod grammar;
pub(super) mod solve;

use super::*;

/// The `edgeConstraint` text of a box and its direction.
#[derive(Clone, Debug)]
pub(super) struct Constrained {
    text: String,
    rtl: bool,
}

impl Constrained {
    /// The constraint text of computed `values`, if any.
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        let text = keyword(values, sm::StyleProperty::EdgeConstraint)?;
        (text != "none").then(|| Self {
            text: text.to_owned(),
            rtl: keyword(values, sm::StyleProperty::WritingDirection) == Some("rtl"),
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
        take_out_of_flow(builder, group)?;
    }
    builder.compute_layout(root, available)?;
    let root_box = absolute_root_box(builder, root)?;
    for group in &groups {
        place(builder, group, &root_box)?;
    }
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

fn take_out_of_flow(builder: &mut Builder<'_>, group: &Group) -> Result<(), LayoutError> {
    let parent = builder.records[group.parent].taffy;
    let mut style = builder.tree.style(parent)?.clone();
    hold_positioned_descendants(&mut style);
    builder.tree.set_style(parent, style)?;
    for &index in &group.children {
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        style.position = Position::Absolute;
        style.inset = Rect::auto();
        style.margin = Rect::zero();
        builder.tree.set_style(node, style)?;
    }
    Ok(())
}

fn place(builder: &mut Builder<'_>, group: &Group, root_box: &BoxNode) -> Result<(), LayoutError> {
    let parent_layout = *builder.tree.layout(builder.records[group.parent].taffy)?;
    let (padding, border) = (parent_layout.padding, parent_layout.border);
    let content = [
        f64::from(
            parent_layout.size.width - padding.left - padding.right - border.left - border.right,
        ),
        f64::from(
            parent_layout.size.height - padding.top - padding.bottom - border.top - border.bottom,
        ),
    ];
    let mut chains = Vec::new();
    if let Some(own) = builder
        .edge_constraints
        .get(&builder.records[group.parent].model_id)
    {
        chains = entries(&mut builder.records[group.parent], &own.text.clone())
            .into_iter()
            .filter_map(|entry| match entry {
                grammar::Entry::Chain(chain) => Some(chain),
                grammar::Entry::Rule(_) => None,
            })
            .collect();
    }
    let mut children = Vec::new();
    for &index in &group.children {
        children.push(child(builder, index, root_box)?);
    }
    let (frames, reasons) = solve::solve(content, &chains, &children);
    for (at, reason) in reasons {
        push_unresolved_once(&mut builder.records[group.children[at]].unresolved, reason);
    }
    for (&index, frame) in group.children.iter().zip(frames) {
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        style.inset.left = LengthPercentageAuto::length((f64::from(padding.left) + frame.x) as f32);
        style.inset.top = LengthPercentageAuto::length((f64::from(padding.top) + frame.y) as f32);
        style.size = Size {
            width: Dimension::length(frame.width as f32),
            height: Dimension::length(frame.height as f32),
        };
        builder.tree.set_style(node, style)?;
    }
    Ok(())
}

/// The rules of a constrained child as measured.
fn child(
    builder: &mut Builder<'_>,
    index: usize,
    root_box: &BoxNode,
) -> Result<solve::Child, LayoutError> {
    let record = &builder.records[index];
    let layout = *builder.tree.layout(record.taffy)?;
    let style = builder.tree.style(record.taffy)?;
    let fixed =
        |size: Dimension| matches!(size.expand(), taffy::style::ExpandedDimension::Length(_));
    let fixed = [fixed(style.size.width), fixed(style.size.height)];
    let id = record.model_id.clone();
    let baseline =
        find_box(root_box, &id).and_then(|node| first_baseline(node).map(|line| line - node.y));
    let Some(own) = builder.edge_constraints.get(&id).cloned() else {
        return Err(LayoutError(format!("no edge constraints for {id}")));
    };
    let rules = entries(&mut builder.records[index], &own.text)
        .into_iter()
        .filter_map(|entry| match entry {
            grammar::Entry::Rule(rule) => Some(rule),
            grammar::Entry::Chain(_) => None,
        })
        .collect();
    Ok(solve::Child {
        id,
        rtl: own.rtl,
        size: [f64::from(layout.size.width), f64::from(layout.size.height)],
        fixed,
        baseline,
        rules,
    })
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

fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}

/// The page position of the first baseline in a box. A line's baseline is measured from
/// the top of the box that holds it.
fn first_baseline(node: &BoxNode) -> Option<f64> {
    node.text_lines
        .first()
        .map(|line| node.y + line.baseline)
        .or_else(|| node.children.iter().find_map(first_baseline))
}

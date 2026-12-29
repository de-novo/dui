//! Measures, solves and measures again: what a box needs in height follows from the width
//! that the rules give it, and a parent of which nothing gives a side is as long there as
//! its children need.

use std::collections::BTreeMap;

use super::super::{
    box_tree::absolute_root_box,
    optical_insets::OpticalInsets,
    output::{BoxNode, LayoutError},
    placed_children::{self, Frame},
    reasons::push_unresolved_once,
    tree_build::builder::Builder,
};
use super::{Group, entries, grammar, solve};
use taffy::{
    AvailableSpace, Layout, NodeId,
    prelude::{BoxSizing, Dimension, LengthPercentageAuto, Size, Style},
    style::{ExpandedDimension, ExpandedLengthPercentageAuto},
};

/// How often boxes are measured again before the last frames hold. A width that settles
/// needs two passes, one more for each constraint layout inside another.
const PASSES: usize = 4;
/// How strongly a side without content holds to being short. Auto Layout gives a view without
/// an intrinsic size no hugging at all; the weakest rule keeps the result the same one.
const EMPTY: f64 = 1.0;
/// Lengths closer than this are the same one.
const NEAR: f64 = 0.01;

/// A box that rules place, with what does not change from pass to pass.
struct Member {
    fixed: [bool; 2],
    limits: [[Option<f64>; 2]; 2],
    /// Padding and borders along each axis.
    edges: [f64; 2],
    /// The border-box size as measured with its content: the width of the first pass and
    /// the height at the width the rules give.
    natural: [f64; 2],
    /// How far the frame stands out past the rectangle that the rules place.
    optical: OpticalInsets,
}

/// A parent of constrained children.
struct Parent {
    /// Padding and borders along each axis.
    edges: [f64; 2],
    /// The sides that follow from the children, with the least length the style gives them.
    open: [Option<f64>; 2],
}

struct Passes<'g> {
    /// From the outermost constraint layout to the innermost.
    groups: Vec<&'g Group>,
    members: BTreeMap<usize, Member>,
    parents: BTreeMap<usize, Parent>,
}

/// What one pass decides: the frames of the boxes, and the border-box sides of parents
/// that follow from their children.
#[derive(Default)]
struct Placed {
    frames: BTreeMap<usize, Frame>,
    sides: BTreeMap<usize, [Option<f64>; 2]>,
    reasons: Vec<(usize, &'static str)>,
}

/// Gives every constrained child its frame. The tree is laid out without them before.
pub(super) fn run(
    builder: &mut Builder<'_>,
    groups: &[Group],
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut passes = Passes::new(builder, groups)?;
    let mut placed = passes.place(builder, root)?;
    for _ in 1..PASSES {
        if !passes.measure_at(builder, &placed)? {
            break;
        }
        builder.compute_layout(root, available)?;
        passes.remeasure(builder)?;
        placed = passes.place(builder, root)?;
    }
    passes.finish(builder, placed)
}

/// The lengths of the least or the largest size of a style, as border-box lengths.
fn limits(size: Size<LengthPercentageAuto>, edges: [f64; 2]) -> [Option<f64>; 2] {
    let length = |side: LengthPercentageAuto| match side.expand() {
        ExpandedLengthPercentageAuto::Length(length) => Some(f64::from(length)),
        ExpandedLengthPercentageAuto::Percent(_)
        | ExpandedLengthPercentageAuto::Calc(_)
        | ExpandedLengthPercentageAuto::Auto => None,
    };
    [
        length(size.width).map(|width| width + edges[0]),
        length(size.height).map(|height| height + edges[1]),
    ]
}

fn is_length(side: Dimension) -> bool {
    matches!(side.expand(), ExpandedDimension::Length(_))
}

/// The padding and borders of a box along each axis.
fn edges(layout: &Layout) -> [f64; 2] {
    let (padding, border) = (layout.padding, layout.border);
    [
        f64::from(padding.left + padding.right + border.left + border.right),
        f64::from(padding.top + padding.bottom + border.top + border.bottom),
    ]
}

/// What the lengths of a style leave out of the border box.
fn outside(style: &Style, layout: &Layout) -> [f64; 2] {
    match style.box_sizing {
        BoxSizing::BorderBox => [0.0; 2],
        BoxSizing::ContentBox => edges(layout),
    }
}

impl<'g> Passes<'g> {
    fn new(builder: &Builder<'_>, groups: &'g [Group]) -> Result<Self, LayoutError> {
        let mut ordered: Vec<&Group> = groups.iter().collect();
        ordered.sort_by_key(|group| depth(builder, group.parent));
        let mut members = BTreeMap::new();
        let mut parents = BTreeMap::new();
        for group in &ordered {
            parents.insert(group.parent, Parent::of(builder, group.parent)?);
            for &child in &group.children {
                members.insert(child, Member::of(builder, child)?);
            }
        }
        Ok(Self {
            groups: ordered,
            members,
            parents,
        })
    }

    /// Solves the layouts whose parent follows from its children first, from the inside
    /// out, and then every layout from the outside in, when the size of its parent is known.
    fn place(&self, builder: &mut Builder<'_>, root: NodeId) -> Result<Placed, LayoutError> {
        let root_box = absolute_root_box(builder, root)?;
        let mut placed = Placed::default();
        let mut sizes: BTreeMap<usize, [f64; 2]> = self
            .members
            .iter()
            .map(|(&at, member)| (at, member.natural))
            .collect();
        for group in self.groups.iter().rev() {
            let parent = &self.parents[&group.parent];
            if parent.open == [None; 2] {
                continue;
            }
            let own = placed_children::content_box(builder, group.parent)?;
            let content = [0, 1].map(|axis| parent.open[axis].is_none().then_some(own[axis]));
            let children = self.children(builder, group, &root_box, &sizes)?;
            let solved = solve::solve(content, &chains(builder, group), &children);
            let sides = [0, 1].map(|axis| {
                parent.open[axis]
                    .map(|least| (solved.content[axis] + parent.edges[axis]).max(least))
            });
            if let Some(size) = sizes.get_mut(&group.parent) {
                *size = [0, 1].map(|axis| sides[axis].unwrap_or(size[axis]));
            }
            placed.sides.insert(group.parent, sides);
        }
        for group in &self.groups {
            let content = self.content(builder, group.parent, &placed)?;
            let children = self.children(builder, group, &root_box, &sizes)?;
            let solved = solve::solve(content.map(Some), &chains(builder, group), &children);
            let frames = group.children.iter().zip(solved.frames);
            placed
                .frames
                .extend(frames.map(|(&at, inner)| (at, self.members[&at].optical.frame(inner))));
            let named = solved.reasons.into_iter();
            placed
                .reasons
                .extend(named.map(|(at, reason)| (group.children[at], reason)));
        }
        Ok(placed)
    }

    /// The content box of a parent: in the frame that the layout around it gives, or as long
    /// as its children need where nothing gives a side.
    fn content(
        &self,
        builder: &Builder<'_>,
        at: usize,
        placed: &Placed,
    ) -> Result<[f64; 2], LayoutError> {
        let own = placed_children::content_box(builder, at)?;
        let edges = self.parents[&at].edges;
        let given = placed
            .frames
            .get(&at)
            .map(|frame| [Some(frame.width), Some(frame.height)]);
        let sides = given
            .or_else(|| placed.sides.get(&at).copied())
            .unwrap_or_default();
        Ok([0, 1].map(|axis| sides[axis].map_or(own[axis], |side| (side - edges[axis]).max(0.0))))
    }

    /// The rules of the constrained children, with their sizes in this pass.
    fn children(
        &self,
        builder: &mut Builder<'_>,
        group: &Group,
        root_box: &BoxNode,
        sizes: &BTreeMap<usize, [f64; 2]>,
    ) -> Result<Vec<solve::Child>, LayoutError> {
        let child = |&at: &usize| {
            let id = builder.records[at].model_id.clone();
            let Some(own) = builder.edge_constraints.get(&id).cloned() else {
                return Err(LayoutError(format!("no edge constraints for {id}")));
            };
            let node = find_box(root_box, &id);
            let member = &self.members[&at];
            let replaced = builder.box_rules.get(&id).and_then(|own| own.leaf_baseline);
            let below = |line: fn(&BoxNode) -> Option<f64>| {
                if let Some(distance) = replaced {
                    return Some(distance - member.optical.top());
                }
                node.and_then(|node| line(node).map(|line| line - node.y - member.optical.top()))
            };
            let rules = entries(&mut builder.records[at], &own.text)
                .into_iter()
                .filter_map(|entry| match entry {
                    grammar::Entry::Rule(rule) => Some(rule),
                    grammar::Entry::Chain(_) => None,
                })
                .collect();
            let mut keeps = own.keeps;
            for axis in 0..2 {
                if sizes[&at][axis] <= member.edges[axis] + NEAR {
                    keeps.hugging[axis] = EMPTY;
                }
            }
            let less = member.optical.along();
            let inner = |axis: usize, side: f64| (side - less[axis]).max(0.0);
            Ok(solve::Child {
                id,
                rtl: own.rtl,
                size: [0, 1].map(|axis| inner(axis, sizes[&at][axis])),
                fixed: member.fixed,
                limits: [0, 1]
                    .map(|axis| member.limits[axis].map(|side| side.map(|side| inner(axis, side)))),
                keeps,
                baselines: [below(first_baseline), below(last_baseline)],
                rules,
            })
        };
        group.children.iter().map(child).collect()
    }

    /// Gives the boxes the widths of a pass, so that their heights can be measured, and
    /// parents the sides that follow from their children. Returns whether one is new.
    fn measure_at(&self, builder: &mut Builder<'_>, placed: &Placed) -> Result<bool, LayoutError> {
        let mut changed = false;
        for (&at, frame) in &placed.frames {
            let now = placed_children::measured(builder, at)?[0];
            if !self.members[&at].fixed[0] && (frame.width - now).abs() > NEAR {
                placed_children::set_size(builder, at, [Some(frame.width), None])?;
                changed = true;
            }
        }
        for (&at, &sides) in &placed.sides {
            if self.members.contains_key(&at) {
                continue;
            }
            let now = placed_children::measured(builder, at)?;
            if (0..2).any(|axis| sides[axis].is_some_and(|side| (side - now[axis]).abs() > NEAR)) {
                placed_children::set_size(builder, at, sides)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    fn remeasure(&mut self, builder: &Builder<'_>) -> Result<(), LayoutError> {
        for (&at, member) in &mut self.members {
            member.natural[1] = placed_children::measured(builder, at)?[1];
        }
        Ok(())
    }

    fn finish(&self, builder: &mut Builder<'_>, placed: Placed) -> Result<(), LayoutError> {
        for (at, reason) in placed.reasons {
            push_unresolved_once(&mut builder.records[at].unresolved, reason);
        }
        for group in &self.groups {
            for child in &group.children {
                placed_children::set_frame(builder, group.parent, *child, placed.frames[child])?;
            }
        }
        Ok(())
    }
}

impl Member {
    fn of(builder: &Builder<'_>, at: usize) -> Result<Self, LayoutError> {
        let node = builder.records[at].taffy;
        let style = builder.tree.style(node)?;
        let layout = builder.tree.layout(node)?;
        let outside = outside(style, layout);
        let [least, most] = [style.min_size, style.max_size].map(|size| limits(size, outside));
        Ok(Self {
            fixed: [is_length(style.size.width), is_length(style.size.height)],
            limits: [0, 1].map(|axis| [least[axis], most[axis]]),
            edges: edges(layout),
            natural: placed_children::measured(builder, at)?,
            optical: builder
                .optical_insets
                .get(&builder.records[at].model_id)
                .copied()
                .unwrap_or_default(),
        })
    }
}

impl Parent {
    fn of(builder: &Builder<'_>, at: usize) -> Result<Self, LayoutError> {
        let node = builder.records[at].taffy;
        let style = builder.tree.style(node)?;
        let layout = builder.tree.layout(node)?;
        let edges = edges(layout);
        let size = placed_children::measured(builder, at)?;
        let least = limits(style.min_size, outside(style, layout));
        let auto = [style.size.width.is_auto(), style.size.height.is_auto()];
        // Nothing but the constrained children fills a side that is as short as it may be.
        let open = [0, 1].map(|axis| {
            let least = least[axis].unwrap_or(0.0).max(edges[axis]);
            (auto[axis] && size[axis] <= least + NEAR).then_some(least)
        });
        Ok(Self { edges, open })
    }
}

fn depth(builder: &Builder<'_>, at: usize) -> usize {
    let by_node = |node: NodeId| builder.records.iter().find(|record| record.taffy == node);
    let parent = |node: &NodeId| by_node(*node).and_then(|record| record.parent);
    std::iter::successors(builder.records[at].parent, parent).count()
}

/// The chains that the parent carries.
fn chains(builder: &mut Builder<'_>, group: &Group) -> Vec<grammar::Chain> {
    let record = &mut builder.records[group.parent];
    let Some(own) = builder.edge_constraints.get(&record.model_id) else {
        return Vec::new();
    };
    entries(record, &own.text)
        .into_iter()
        .filter_map(|entry| match entry {
            grammar::Entry::Chain(chain) => Some(chain),
            grammar::Entry::Rule(_) => None,
        })
        .collect()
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

fn last_baseline(node: &BoxNode) -> Option<f64> {
    node.text_lines
        .last()
        .map(|line| node.y + line.baseline)
        .or_else(|| node.children.iter().rev().find_map(last_baseline))
}

//! `repeatedCopies`: a box draws its content several times, the first copy in place and each
//! next one moved and recolored by a fixed step (Core Animation `CAReplicatorLayer`).
//!
//! The rule, as Apple's reference documents it:
//! - the step is a transform applied to the previous copy to make the next, around the
//!   center of the box (`instanceTransform`); here it is a move by `repeatedCopyOffsetX`
//!   and `repeatedCopyOffsetY`, a turn by `repeatedCopyTurn` degrees and a scale by
//!   `repeatedCopyScale`, so copy `k` has the step applied `k` times;
//! - each copy's colors are multiplied by a color that starts at `repeatedCopyColor`
//!   (`instanceColor`, opaque white by default) and gains the red, green, blue and opacity
//!   steps once per copy, each part kept between 0 and 1 (`instanceRedOffset`,
//!   `instanceGreenOffset`, `instanceBlueOffset`, `instanceAlphaOffset`); the first copy,
//!   the content in place, takes that color too;
//! - every child of the box is copied; copies are drawn after the content, in order. The lines
//!   of the box itself, which hold text outside any child, are copied in a box of their own.
//!
//! The copies are new boxes after the box's children, with the same ids and layout. The
//! first box of each copy holds the step in [`BoxNode::placed_transform`], and every box of a
//! copy holds its [`CopyTint`], which the painter applies.

use std::collections::BTreeMap;

use dui_core::motion::MOST_COPIES;
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};

use crate::BoxNode;
use crate::style::{LayoutEnvironment, value_length_px};
use crate::transform::{IDENTITY, Matrix4, around, multiply, scaling, translation, turn};

pub(crate) const TOO_MANY: &str = "repeatedCopies: only the first 256 copies are drawn";

/// The factors the colors and the opacity of a copy are multiplied by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyTint {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub opacity: f64,
    /// Whether the box is the first box of its copy, which the factors apply to as a group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub root: bool,
    /// Which copy of its box a first box begins; 0 is the content in place.
    #[serde(default, skip_serializing_if = "is_first")]
    pub copy: usize,
    /// The opacity factor of the copies around that of a first box, in which boxes with copies
    /// lie within each other. Any other box has all factors in `opacity`.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub outer_opacity: f64,
}

fn is_first(copy: &usize) -> bool {
    *copy == 0
}

fn whole() -> f64 {
    1.0
}

fn is_whole(factor: &f64) -> bool {
    *factor == 1.0
}

impl CopyTint {
    /// The tint of a box inside a copy with this one.
    fn within(self, inner: Option<Self>) -> Self {
        match inner {
            // Its group is painted inside that of the outer copy.
            Some(inner) if inner.root => Self {
                outer_opacity: inner.outer_opacity * self.opacity,
                ..inner
            },
            Some(inner) => Self {
                red: inner.red * self.red,
                green: inner.green * self.green,
                blue: inner.blue * self.blue,
                opacity: inner.opacity * self.opacity,
                ..inner
            },
            None => Self {
                root: false,
                copy: 0,
                ..self
            },
        }
    }
}

/// What a box asks of its copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Replicator {
    count: usize,
    offset: (f64, f64),
    scale: f64,
    turn: f64,
    /// Red, green, blue and opacity of the first copy.
    base: [f64; 4],
    /// Red, green, blue and opacity steps.
    steps: [f64; 4],
}

/// The red, green, blue and opacity of a model colour, `#rrggbb` or `#rrggbbaa`, from 0 to 1.
fn channels(value: Option<&sm::StyleValue>) -> Option<[f64; 4]> {
    let Some(sm::StyleValue::Color { value, .. }) = value else {
        return None;
    };
    let hex = value.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
        return None;
    }
    let part = |at: usize| {
        hex.get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map(|byte| f64::from(byte) / 255.0)
    };
    let alpha = if hex.len() == 8 { part(6)? } else { 1.0 };
    Some([part(0)?, part(2)?, part(4)?, alpha])
}

const WHITE: [f64; 4] = [1.0, 1.0, 1.0, 1.0];

impl Replicator {
    pub(crate) fn of(
        values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Self> {
        use sm::StyleProperty as P;
        let number = |property, initial: f64| match values.get(&property) {
            Some(sm::StyleValue::Number { value }) if value.is_finite() => *value,
            _ => initial,
        };
        let count = number(P::RepeatedCopies, 1.0);
        let base = channels(values.get(&P::RepeatedCopyColor)).unwrap_or(WHITE);
        if count < 1.0 || (count < 2.0 && base == WHITE) {
            return None;
        }
        let length = |property| {
            values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
                .unwrap_or(0.0)
        };
        Some(Self {
            count: count as usize,
            offset: (
                length(P::RepeatedCopyOffsetX),
                length(P::RepeatedCopyOffsetY),
            ),
            scale: number(P::RepeatedCopyScale, 1.0),
            turn: number(P::RepeatedCopyTurn, 0.0),
            base,
            steps: [
                number(P::RepeatedCopyRedStep, 0.0),
                number(P::RepeatedCopyGreenStep, 0.0),
                number(P::RepeatedCopyBlueStep, 0.0),
                number(P::RepeatedCopyOpacityStep, 0.0),
            ],
        })
    }

    /// The step in page coordinates, around the center of `node`.
    fn step(&self, node: &BoxNode) -> Matrix4 {
        let local = multiply(
            &translation(self.offset.0, self.offset.1, 0.0),
            &multiply(&turn(self.turn), &scaling(self.scale)),
        );
        around(
            &local,
            node.x + node.width / 2.0,
            node.y + node.height / 2.0,
            0.0,
        )
    }

    /// The tint of copy `k`.
    fn tint(&self, k: usize) -> CopyTint {
        let part = |at: usize| (self.base[at] + k as f64 * self.steps[at]).clamp(0.0, 1.0);
        CopyTint {
            red: part(0),
            green: part(1),
            blue: part(2),
            opacity: part(3),
            root: true,
            copy: k,
            outer_opacity: 1.0,
        }
    }
}

fn tint_all(node: &mut BoxNode, tint: CopyTint) {
    node.copy_tint = Some(tint);
    for child in &mut node.children {
        tint_within(child, tint);
    }
}

fn tint_within(node: &mut BoxNode, tint: CopyTint) {
    node.copy_tint = Some(tint.within(node.copy_tint));
    for child in &mut node.children {
        tint_within(child, tint);
    }
}

/// The lines of the box as an anonymous block at its place, without its background and borders.
fn own_lines(node: &BoxNode) -> Option<BoxNode> {
    (!node.text_lines.is_empty()).then(|| BoxNode {
        id: format!("{}::copied-lines", node.id),
        kind: "anonymous-block".to_owned(),
        text_lines: node.text_lines.clone(),
        block_ellipsis: node.block_ellipsis.clone(),
        inline_ellipses: node.inline_ellipses.clone(),
        ..BoxNode::at((node.x, node.y), (node.width, node.height))
    })
}

/// Add the copies of every replicating box in the tree.
pub(crate) fn apply(node: &mut BoxNode, replicators: &BTreeMap<String, Replicator>) {
    if replicators.is_empty() {
        return;
    }
    for child in &mut node.children {
        apply(child, replicators);
    }
    let Some(replicator) = replicators.get(&node.id) else {
        return;
    };
    let count = replicator.count.min(MOST_COPIES);
    if replicator.count > MOST_COPIES {
        node.unresolved.push(TOO_MANY.to_owned());
    }
    let step = replicator.step(node);
    let mut originals = node.children.clone();
    originals.extend(own_lines(node));
    if replicator.base != WHITE {
        for original in &mut node.children {
            tint_all(original, replicator.tint(0));
        }
    }
    let mut page = IDENTITY;
    for k in 1..count {
        page = multiply(&step, &page);
        for original in &originals {
            let mut copy = original.clone();
            let local = around(&page, -copy.x, -copy.y, 0.0);
            copy.placed_transform = Some(Box::new(match &copy.placed_transform {
                Some(placed) => multiply(&local, placed),
                None => local,
            }));
            tint_all(&mut copy, replicator.tint(k));
            node.children.push(copy);
        }
    }
}

//! `repeatedCopies`: a box draws its content several times, the first copy in place and each
//! next one moved and recolored by a fixed step (Core Animation `CAReplicatorLayer`).
//!
//! The rule, as Apple's reference documents it:
//! - the step is a transform applied to the previous copy to make the next, around the
//!   center of the box (`instanceTransform`); here it is a move by `repeatedCopyOffsetX`
//!   and `repeatedCopyOffsetY`, a turn by `repeatedCopyTurn` degrees and a scale by
//!   `repeatedCopyScale`, so copy `k` has the step applied `k` times;
//! - each copy's colors are multiplied by a color that starts opaque white and gains the
//!   red, green, blue and opacity steps once per copy, each part kept between 0 and 1
//!   (`instanceRedOffset`, `instanceGreenOffset`, `instanceBlueOffset`,
//!   `instanceAlphaOffset`);
//! - every child of the box is copied; copies are drawn after the content, in order.
//!
//! The copies are new boxes after the box's children, with the same ids and layout. The
//! first box of each copy holds the step in [`BoxNode::placed_transform`], and every box of a
//! copy holds its [`CopyTint`], which the painter applies.

use std::collections::BTreeMap;

use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};

use crate::BoxNode;
use crate::style::{LayoutEnvironment, value_length_px};
use crate::transform::{IDENTITY, Matrix4, around, multiply, scaling, translation, turn};

/// The most copies drawn of one box.
pub(crate) const MAX_COPIES: usize = 256;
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
}

/// What a box asks of its copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Replicator {
    count: usize,
    offset: (f64, f64),
    scale: f64,
    turn: f64,
    /// Red, green, blue and opacity steps.
    steps: [f64; 4],
}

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
        if count < 2.0 {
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
        let part = |step: f64| (1.0 + k as f64 * step).clamp(0.0, 1.0);
        CopyTint {
            red: part(self.steps[0]),
            green: part(self.steps[1]),
            blue: part(self.steps[2]),
            opacity: part(self.steps[3]),
            root: true,
        }
    }
}

fn tint_all(node: &mut BoxNode, tint: CopyTint) {
    node.copy_tint = Some(tint);
    for child in &mut node.children {
        tint_all(
            child,
            CopyTint {
                root: false,
                ..tint
            },
        );
    }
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
    let count = replicator.count.min(MAX_COPIES);
    if replicator.count > MAX_COPIES {
        node.unresolved.push(TOO_MANY.to_owned());
    }
    let step = replicator.step(node);
    let originals = node.children.clone();
    let mut page = IDENTITY;
    for k in 1..count {
        page = multiply(&step, &page);
        for original in &originals {
            let mut copy = original.clone();
            let local = around(&page, -copy.x, -copy.y, 0.0);
            copy.placed_transform = Some(match copy.placed_transform {
                Some(placed) => multiply(&local, &placed),
                None => local,
            });
            tint_all(&mut copy, replicator.tint(k));
            node.children.push(copy);
        }
    }
}

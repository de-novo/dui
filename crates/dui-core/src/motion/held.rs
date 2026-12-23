//! A box that already has its final place or size while the boxes around it still change.

use crate::motion::geometry::{keyword, margins, sized};
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::room::Taken;
use crate::source_model::{LengthExpressionNode, LengthUnit, StyleProperty as P, StyleValue as V};

/// The style of the final size in this moment. The boxes around the node see only as much of
/// it as they have room for: that is the size of `laid`, and the rest reaches over the right
/// and the bottom edge.
pub fn size(
    change: &BoxChange,
    laid: Option<&LaidOutBox>,
    own: &impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let full = (change.to.width, change.to.height);
    let seen = laid.map_or(full, |laid| (laid.width, laid.height));
    let mut styles = margins([0.0, full.0 - seen.0, full.1 - seen.1, 0.0], own)?;
    styles.extend(sized(full, own));
    Ok(styles)
}

/// The style whose layout tells how much of the final size there is room for. `taken` is what
/// the boxes before it in its row or column have of the room.
pub fn draft_size(
    change: &BoxChange,
    taken: Option<&Taken>,
    own: &impl Fn(P) -> Option<V>,
) -> Vec<(P, V)> {
    let [across, down] = [true, false].map(|across| {
        let before = taken.filter(|taken| taken.across == across);
        room_after(before.map_or(0.0, |taken| taken.before))
    });
    let mut styles = sized((change.to.width, change.to.height), own);
    styles.retain(|(property, _)| !matches!(property, P::MaxWidth | P::MaxHeight));
    styles.extend([
        (P::MaxWidth, across),
        (P::MaxHeight, down),
        (P::MinWidth, keyword("auto")),
        (P::MinHeight, keyword("auto")),
    ]);
    styles
}

/// All of the box around it except the first `before` pixels.
fn room_after(before: f64) -> V {
    let dimension = |value, unit| LengthExpressionNode::Dimension { value, unit };
    let terms = vec![
        dimension(100.0, LengthUnit::Percent),
        dimension(-before, LengthUnit::Px),
    ];
    V::LengthExpression {
        expression: LengthExpressionNode::Sum { terms },
    }
}

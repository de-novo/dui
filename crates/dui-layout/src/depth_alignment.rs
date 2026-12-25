//! `depthAlignment`: where a box sits along the depth axis of its container, to the front,
//! the middle or the back (SwiftUI `DepthAlignment`, `Alignment3D`).
//!
//! A box's depth is the span along z of its border box under its own transform; a flat box
//! has none. The container's depth is the span of all its children's depths as laid out,
//! the way a SwiftUI stack is as deep as its deepest child. `front` moves the box toward the
//! viewer until its front meets the container's front, and `back` moves it away until its
//! back meets the container's back. `center`, the initial value, keeps the place its own
//! transform gives it. Flat children of a flat container have no depth to move in, and the
//! move is seen only through the container's perspective or a shared 3D context.

use std::collections::BTreeMap;

use dui_core::source_model as sm;

use crate::BoxNode;
use crate::transform::{Matrix4, multiply, translation};

/// The side of its container's depth a box is aligned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    Front,
    Back,
}

impl Depth {
    pub(crate) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        match values.get(&sm::StyleProperty::DepthAlignment) {
            Some(sm::StyleValue::Keyword { value }) => match value.as_str() {
                "front" => Some(Self::Front),
                "back" => Some(Self::Back),
                _ => None,
            },
            _ => None,
        }
    }
}

/// The span along z, back then front, of a box's corners under `own`.
fn span(node: &BoxNode, own: Option<Matrix4>) -> (f64, f64) {
    let Some(m) = own else {
        return (0.0, 0.0);
    };
    let corners = [
        (0.0, 0.0),
        (node.width, 0.0),
        (0.0, node.height),
        (node.width, node.height),
    ];
    corners
        .iter()
        .map(|&(x, y)| {
            let w = m[3][0] * x + m[3][1] * y + m[3][3];
            (m[2][0] * x + m[2][1] * y + m[2][3]) / w
        })
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(back, front), z| {
            (back.min(z), front.max(z))
        })
}

/// Move the aligned children of `node` along z, before their transforms are composed.
pub(crate) fn align_children(
    node: &mut BoxNode,
    styles: &BTreeMap<String, crate::transform::TransformStyle>,
) {
    let side = |child: &BoxNode| styles.get(&child.id).and_then(|style| style.depth());
    if !node.children.iter().any(|child| side(child).is_some()) {
        return;
    }
    let spans: Vec<(f64, f64)> = node
        .children
        .iter()
        .map(|child| {
            let own = styles
                .get(&child.id)
                .and_then(|style| style.own_matrix(child, None).ok().flatten());
            span(child, own)
        })
        .collect();
    let back = spans
        .iter()
        .map(|span| span.0)
        .fold(f64::INFINITY, f64::min);
    let front = spans
        .iter()
        .map(|span| span.1)
        .fold(f64::NEG_INFINITY, f64::max);
    for (child, (child_back, child_front)) in node.children.iter_mut().zip(spans) {
        let shift = match side(child) {
            Some(Depth::Front) => front - child_front,
            Some(Depth::Back) => back - child_back,
            None => 0.0,
        };
        if shift != 0.0 {
            let moved = translation(0.0, 0.0, shift);
            child.placed_transform = Some(Box::new(match &child.placed_transform {
                Some(placed) => multiply(&moved, placed),
                None => moved,
            }));
        }
    }
}

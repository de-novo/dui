//! Boxes of a 3D rendering context that draw nothing themselves, such as the box that turns the
//! sides of a cube. Chrome gives such a box no surface, so the planes in it are not cut where
//! they cross it (measured in Chrome 161).

use crate::engine::BoxNode;
use dui_core::source_model::{StyleProperty as P, StyleValue};
use std::collections::BTreeMap;

/// Elements without a picture, a control or a marker of their own.
const PLAIN_TAGS: [&str; 12] = [
    "div", "span", "section", "article", "main", "header", "footer", "nav", "aside", "figure", "a",
    "p",
];

/// Whether an element with these values draws nothing around its content. Only values that are
/// known to draw nothing count.
pub(crate) fn draws_nothing(values: &BTreeMap<P, StyleValue>) -> bool {
    values.keys().all(|property| is_quiet(*property))
}

/// Whether a box, whose style draws nothing, holds nothing but boxes.
pub(crate) fn holds_only_boxes(node: &BoxNode) -> bool {
    let plain = (node.tag.as_deref()).is_some_and(|tag| PLAIN_TAGS.contains(&tag));
    let boxes = (node.children.iter()).all(|child| child.kind == "element");
    plain && boxes && node.text_lines.is_empty()
}

/// Sizes, places, transforms and what a text takes over from the box around it.
fn is_quiet(property: P) -> bool {
    let place = matches!(
        property,
        P::Display
            | P::Position
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::ZIndex
            | P::Float
            | P::Clear
            | P::Order
            | P::Width
            | P::Height
            | P::MinWidth
            | P::MaxWidth
            | P::MinHeight
            | P::MaxHeight
            | P::AspectRatio
            | P::BoxSizing
            | P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::PaddingTop
            | P::PaddingBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::Direction
            | P::Wrap
            | P::Grow
            | P::Shrink
            | P::FlexBasis
            | P::Gap
            | P::RowGap
            | P::ColumnGap
            | P::AlignItems
            | P::AlignSelf
            | P::AlignContent
            | P::JustifyContent
            | P::JustifyItems
            | P::JustifySelf
    );
    let transform = matches!(
        property,
        P::Transform
            | P::TransformOriginX
            | P::TransformOriginY
            | P::TransformOriginZ
            | P::TransformReferenceBox
            | P::TransformDepthMode
            | P::PerspectiveDistance
            | P::PerspectiveOriginX
            | P::PerspectiveOriginY
            | P::BackFaceVisibility
    );
    let text = matches!(
        property,
        P::Color
            | P::FontFamily
            | P::FontSize
            | P::FontWeight
            | P::FontStyle
            | P::LineHeight
            | P::LetterSpacing
            | P::WordSpacing
            | P::TextAlign
            | P::WhiteSpace
            | P::WritingDirection
    );
    place || transform || text
}

//! The minimum interactive size of a control (`minInteractiveSize`).
//!
//! The control takes part in its parent's layout with a frame of at least that width and
//! height, and is drawn centered in it at its own size, as Flutter's `_InputPadding` and
//! Compose's `minimumInteractiveComponentSize` lay it out: the child keeps the constraints
//! the parent gives, and the frame is the larger of the child and the minimum. The frame is
//! a solver node of its own that the box tree passes through, so no box is drawn for it.

use super::{builder::Builder, item_context::ItemContext, record::Record};
use crate::{
    engine::{
        reasons::push_unresolved_once, style_values::non_percent_style_length_px,
        text_style::specified_font_size_of,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{
    CompactLength, NodeId,
    prelude::{
        AlignItems, AlignSelf, Dimension, Display, FlexDirection, JustifyContent,
        LengthPercentageAuto, Position, Rect, Size, Style,
    },
};

/// The record kind of the frame. The box tree places its child in its place.
pub(in crate::engine) const KIND: &str = "interactive-area";

pub(super) const OUT_OF_FLOW: &str =
    "minInteractiveSize on an absolutely positioned or fixed box is not laid out";

/// The minimum interactive size of an element in pixels, when it adds anything.
pub(super) fn of(style: &ComputedStyle, env: crate::style::LayoutEnvironment) -> Option<f32> {
    let value = style.values.get(&sm::StyleProperty::MinInteractiveSize)?;
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let px = non_percent_style_length_px(Some(value), env, font_size)?;
    (px > 0.0).then_some(px as f32)
}

fn is_percent(dimension: Dimension) -> bool {
    dimension.into_raw().tag() == CompactLength::PERCENT_TAG
}

/// The frame's style, and the element's style once the frame holds its outer placement.
fn split(mut inner: Style, size: f32, context: ItemContext) -> (Style, Style) {
    let mut frame = Style {
        display: Display::Flex,
        flex_direction: match context {
            ItemContext::FlexRow => FlexDirection::Row,
            ItemContext::Flow | ItemContext::FlexColumn | ItemContext::GridItem => {
                FlexDirection::Column
            }
        },
        justify_content: JustifyContent::CENTER,
        align_items: AlignItems::CENTER,
        min_size: Size {
            width: LengthPercentageAuto::length(size),
            height: LengthPercentageAuto::length(size),
        },
        margin: inner.margin,
        flex_grow: inner.flex_grow,
        flex_shrink: inner.flex_shrink,
        flex_basis: inner.flex_basis,
        align_self: inner.align_self,
        justify_self: inner.justify_self,
        grid_row: inner.grid_row.clone(),
        grid_column: inner.grid_column.clone(),
        ..Style::default()
    };
    inner.margin = Rect::zero();
    inner.flex_basis = Dimension::auto();
    inner.justify_self = None;
    inner.grid_row = Style::default().grid_row;
    inner.grid_column = Style::default().grid_column;
    // A stretched control is stretched in its frame too; otherwise it keeps its own size.
    let block_in_flow = context == ItemContext::Flow;
    inner.align_self = (inner.align_self == Some(AlignSelf::STRETCH) || block_in_flow)
        .then_some(AlignSelf::STRETCH);
    if block_in_flow {
        frame.align_self = None;
    }
    for (outer, own) in [
        (&mut frame.size.width, &mut inner.size.width),
        (&mut frame.size.height, &mut inner.size.height),
    ] {
        if is_percent(*own) {
            *outer = *own;
            *own = Dimension::percent(1.0);
        }
    }
    // A control of a fixed size across the parent's lines is not stretched by the parent, so
    // neither is its frame: the frame is as wide as the larger of the two.
    let (outer, own) = match context {
        ItemContext::FlexRow => (&mut frame.size.height, inner.size.height),
        ItemContext::Flow | ItemContext::FlexColumn | ItemContext::GridItem => {
            (&mut frame.size.width, inner.size.width)
        }
    };
    let raw = own.into_raw();
    if raw.tag() == CompactLength::LENGTH_TAG {
        *outer = Dimension::length(raw.value().max(size));
    }
    (frame, inner)
}

impl Builder<'_> {
    /// Puts the element's box in a frame of at least `size` on each side.
    pub(super) fn wrap_interactive_area(
        &mut self,
        node: NodeId,
        size: f32,
        context: ItemContext,
        parent: Option<NodeId>,
    ) -> NodeId {
        let Some(index) = self.records.iter().position(|record| record.taffy == node) else {
            return node;
        };
        let inner = self.tree.style(node).expect("style of a built box").clone();
        if matches!(inner.position, Position::Absolute | Position::Fixed) {
            push_unresolved_once(&mut self.records[index].unresolved, OUT_OF_FLOW);
            return node;
        }
        let (frame, inner) = split(inner, size, context);
        self.tree
            .set_style(node, inner)
            .expect("restyle the control");
        let wrapper = self
            .tree
            .new_with_children(frame, &[node])
            .expect("allocate the interactive frame");
        let own = &mut self.records[index];
        own.parent = Some(wrapper);
        let record = Record {
            model_id: format!("{}~interactive", own.model_id),
            kind: KIND.to_owned(),
            parent,
            order: own.order,
            ..Record::unstyled(wrapper, self.env, own.font_size)
        };
        self.records.push(record);
        wrapper
    }
}

//! `opticalInset*`: the outer part of a box's drawing, such as a shadow, that alignment
//! ignores (UIKit `alignmentRectInsets`, Android optical bounds). Layout places and aligns
//! the alignment rectangle, the frame less its insets, and the frame stands out past it by
//! the insets.
//!
//! In flex, grid and block layout that is a margin less the inset on each side: the box
//! takes the room and alignment of its alignment rectangle, and its frame reaches past it.
//! A side whose margin is automatic or a percentage cannot take the inset off, keeps the
//! frame there and is reported. A box that `edgeConstraint` places has no margins: its rules
//! place the alignment rectangle itself ([`OpticalInsets`]).

use super::{
    constraint_layout::Constrained, placed_children::Frame, reasons::push_unresolved_once,
    text_style::specified_font_size_of, tree_build::builder::Builder,
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    Direction,
    prelude::{LengthPercentageAuto, Position, Style},
};

/// Why an inset is not applied.
pub(in crate::engine) const UNAPPLIED: &str = "opticalInset: an automatic or percentage margin \
     keeps the box aligned by its frame on that side";

/// The insets of a box in layout units: top, right, bottom and left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) struct OpticalInsets([f64; 4]);

impl OpticalInsets {
    /// What the insets take off the width and the height of a frame.
    pub(super) fn along(self) -> [f64; 2] {
        let [top, right, bottom, left] = self.0;
        [left + right, top + bottom]
    }

    pub(super) fn top(self) -> f64 {
        self.0[0]
    }

    /// The frame around an alignment rectangle.
    pub(super) fn frame(self, inner: Frame) -> Frame {
        let [width, height] = self.along();
        Frame {
            x: inner.x - self.0[3],
            y: inner.y - self.0[0],
            width: inner.width + width,
            height: inner.height + height,
        }
    }
}

/// The inset properties, top, right, bottom and left, in a box of direction `rtl`.
fn sides(rtl: bool) -> [sm::StyleProperty; 4] {
    use sm::StyleProperty as P;
    let (left, right) = if rtl {
        (P::OpticalInsetEnd, P::OpticalInsetStart)
    } else {
        (P::OpticalInsetStart, P::OpticalInsetEnd)
    };
    [P::OpticalInsetTop, right, P::OpticalInsetBottom, left]
}

impl Builder<'_> {
    /// Take the optical insets of element `id` off the margins of its layout style `out`.
    pub(super) fn take_optical_insets(&mut self, id: &str, style: &ComputedStyle, out: &mut Style) {
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let insets = insets(
            &style.values,
            self.env,
            font_size,
            out.direction == Direction::Rtl,
        );
        if insets == OpticalInsets::default() {
            return;
        }
        let ruled = Constrained::of(&style.values).is_some();
        if !ruled && apply(out, insets) {
            self.optical_frames_kept.insert(id.to_owned());
        }
        self.optical_insets.insert(id.to_owned(), insets);
    }
}

/// Report the boxes a margin kept aligned by their frame.
pub(super) fn report(builder: &mut Builder<'_>) {
    for record in &mut builder.records {
        if builder.optical_frames_kept.contains(&record.model_id) {
            push_unresolved_once(&mut record.unresolved, UNAPPLIED);
        }
    }
}

fn insets(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
    rtl: bool,
) -> OpticalInsets {
    OpticalInsets(sides(rtl).map(|property| {
        values
            .get(&property)
            .and_then(|value| value_length_px(value, env, font_size, 0.0))
            .unwrap_or(0.0)
    }))
}

/// Take the insets off the margins of `out`. Returns whether a side kept its frame.
fn apply(out: &mut Style, insets: OpticalInsets) -> bool {
    // An explicit offset of an out-of-flow box locates its frame. Only
    // axes left to alignment use the reduced margins. Constraint rules
    // bypass margin adjustment and expand the solved rectangle instead.
    let positioned = matches!(out.position, Position::Absolute | Position::Fixed);
    let vertical = positioned && !(out.inset.top.is_auto() && out.inset.bottom.is_auto());
    let horizontal = positioned && !(out.inset.left.is_auto() && out.inset.right.is_auto());
    let mut kept = false;
    for (side, inset) in insets.0.into_iter().enumerate() {
        let inset = inset as f32;
        if inset == 0.0 || [vertical, horizontal, vertical, horizontal][side] {
            continue;
        }
        let margin = match side {
            0 => &mut out.margin.top,
            1 => &mut out.margin.right,
            2 => &mut out.margin.bottom,
            _ => &mut out.margin.left,
        };
        match margin.expand() {
            taffy::style::ExpandedLengthPercentageAuto::Length(px) => {
                *margin = LengthPercentageAuto::length(px - inset);
            }
            taffy::style::ExpandedLengthPercentageAuto::Percent(_)
            | taffy::style::ExpandedLengthPercentageAuto::Auto
            | taffy::style::ExpandedLengthPercentageAuto::Calc(_) => kept = true,
        }
    }
    kept
}

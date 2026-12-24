//! `opticalInset*`: the outer part of a box's drawing, such as a shadow, that alignment
//! ignores (UIKit `alignmentRectInsets`, Android optical bounds). Layout places and aligns
//! the alignment rectangle, the frame less its insets, and the frame stands out past it by
//! the insets.
//!
//! In flex, grid and block layout that is a margin less the inset on each side: the box
//! takes the room and alignment of its alignment rectangle, and its frame reaches past it.
//! A side whose margin is automatic or a percentage cannot take the inset off, keeps the
//! frame there and is reported.

use super::{
    reasons::push_unresolved_once, text_style::specified_font_size_of, tree_build::builder::Builder,
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    Direction,
    prelude::{LengthPercentageAuto, Style},
};

/// Why an inset is not applied.
pub(in crate::engine) const UNAPPLIED: &str = "opticalInset: an automatic or percentage margin \
     keeps the box aligned by its frame on that side";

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
        if apply(out, &style.values, self.env, font_size) {
            self.optical_frames_kept.insert(id.to_owned());
        }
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

/// Take the insets off the margins of `out`. Returns whether a side kept its frame.
fn apply(
    out: &mut Style,
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> bool {
    let rtl = out.direction == Direction::Rtl;
    let mut kept = false;
    for (side, property) in sides(rtl).into_iter().enumerate() {
        let inset = values
            .get(&property)
            .and_then(|value| value_length_px(value, env, font_size, 0.0))
            .unwrap_or(0.0) as f32;
        if inset == 0.0 {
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

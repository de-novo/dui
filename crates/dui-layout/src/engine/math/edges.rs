//! The edges and the declared size of a part of a formula.

use super::super::{
    output::EdgeSizes,
    style_values::{keyword, non_percent_style_length_px, signed_non_percent_style_length_px},
    text_style::specified_font_size_of,
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// The style of a part with the values its lengths count from.
#[derive(Clone, Copy)]
pub(super) struct Styled<'a> {
    pub(super) style: &'a ComputedStyle,
    pub(super) env: LayoutEnvironment,
}

/// The space around the content of a part, in px. Percentages count as zero.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Edges {
    pub(super) padding: EdgeSizes,
    pub(super) border: EdgeSizes,
    pub(super) margin: EdgeSizes,
}

impl Edges {
    pub(super) fn before(&self) -> f64 {
        self.margin.left + self.border.left + self.padding.left
    }

    pub(super) fn after(&self) -> f64 {
        self.margin.right + self.border.right + self.padding.right
    }

    pub(super) fn above(&self) -> f64 {
        self.margin.top + self.border.top + self.padding.top
    }

    pub(super) fn below(&self) -> f64 {
        self.margin.bottom + self.border.bottom + self.padding.bottom
    }
}

impl Styled<'_> {
    pub(super) fn font_size(&self) -> f64 {
        specified_font_size_of(self.style, self.env, self.env.root_font_size)
    }

    pub(super) fn word(&self, property: P) -> Option<&str> {
        keyword(&self.style.values, property)
    }

    pub(super) fn rtl(&self) -> bool {
        self.word(P::WritingDirection) == Some("rtl")
    }

    /// Whether the math style is `normal`, the one of a formula on lines of its own.
    pub(super) fn display(&self) -> bool {
        self.word(P::MathStyle) != Some("compact")
    }

    fn signed(&self, property: P) -> Option<f64> {
        let value = self.style.values.get(&property);
        signed_non_percent_style_length_px(value, self.env, self.font_size())
    }

    fn length(&self, property: P) -> Option<f64> {
        let value = self.style.values.get(&property);
        non_percent_style_length_px(value, self.env, self.font_size())
    }

    /// The start and end values of a row direction as left and right.
    fn sides(&self, start: P, end: P) -> (f64, f64) {
        let (start, end) = (
            self.signed(start).unwrap_or(0.0),
            self.signed(end).unwrap_or(0.0),
        );
        if self.rtl() {
            (end, start)
        } else {
            (start, end)
        }
    }

    pub(super) fn edges(&self) -> Edges {
        let side = |property| self.signed(property).unwrap_or(0.0);
        // A side without a width or line of its own has the ones of the whole border, as in
        // block layout (`border: 1px solid` of `merror` in the user agent sheet).
        let border = |width, line| {
            let line = self.word(line).or_else(|| self.word(P::BorderStyle));
            let drawn = !matches!(line, None | Some("none" | "hidden"));
            let width = self.signed(width).or_else(|| self.signed(P::BorderWidth));
            if drawn { width.unwrap_or(0.0) } else { 0.0 }
        };
        let padding = self.sides(P::PaddingStart, P::PaddingEnd);
        let margin = self.sides(P::MarginStart, P::MarginEnd);
        Edges {
            padding: EdgeSizes {
                left: padding.0,
                right: padding.1,
                top: side(P::PaddingTop),
                bottom: side(P::PaddingBottom),
            },
            border: EdgeSizes {
                left: border(P::BorderLeftWidth, P::BorderLeftStyle),
                right: border(P::BorderRightWidth, P::BorderRightStyle),
                top: border(P::BorderTopWidth, P::BorderTopStyle),
                bottom: border(P::BorderBottomWidth, P::BorderBottomStyle),
            },
            margin: EdgeSizes {
                left: margin.0,
                right: margin.1,
                top: side(P::MarginTop),
                bottom: side(P::MarginBottom),
            },
        }
    }

    /// The content size along one axis: the declared one within its limits, or `content`.
    /// `edges` is what `border-box` sizes also hold.
    pub(super) fn size(&self, [size, least, most]: [P; 3], content: f64, edges: f64) -> f64 {
        let border_box = self.word(P::BoxSizing) == Some("border-box");
        let inner = |property| {
            self.length(property).map(|px| {
                if border_box {
                    (px - edges).max(0.0)
                } else {
                    px
                }
            })
        };
        let size = inner(size).unwrap_or(content);
        let size = inner(most).map_or(size, |most| size.min(most));
        inner(least).map_or(size, |least| size.max(least))
    }

    /// How far `position: relative` draws the box from its place, to the right and down.
    pub(super) fn nudge(&self) -> (f64, f64) {
        if self.word(P::Position) != Some("relative") {
            return (0.0, 0.0);
        }
        let axis = |first, second| {
            self.signed(first)
                .or_else(|| self.signed(second).map(|px| -px))
                .unwrap_or(0.0)
        };
        (axis(P::Left, P::Right), axis(P::Top, P::Bottom))
    }

    /// Whether a length of the box is part of a width that is only known later.
    pub(super) fn has_percentage(&self) -> bool {
        [
            P::Width,
            P::Height,
            P::MinWidth,
            P::MinHeight,
            P::MaxWidth,
            P::MaxHeight,
            P::MarginStart,
            P::MarginEnd,
            P::MarginTop,
            P::MarginBottom,
            P::PaddingStart,
            P::PaddingEnd,
            P::PaddingTop,
            P::PaddingBottom,
        ]
        .iter()
        .filter_map(|property| self.style.values.get(property))
        .any(super::super::style_values::length_contains_percentage)
    }
}

/// Whether the box is taken out of the formula.
pub(super) fn out_of_flow(style: &ComputedStyle) -> bool {
    matches!(
        keyword(&style.values, P::Position),
        Some("absolute" | "fixed")
    )
}

/// The `display` of an element, declared or that of its tag.
pub(super) fn display_of(element: &sm::Element, style: &ComputedStyle) -> String {
    keyword(&style.values, P::Display)
        .unwrap_or_else(|| super::super::element_style::default_display(&element.tag))
        .to_owned()
}

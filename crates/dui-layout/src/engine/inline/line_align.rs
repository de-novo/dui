//! Aligns the tokens of a line between its edges.

use super::{
    items::{InlineToken, Marker},
    line_box::InlineLine,
};
use crate::{
    engine::{
        bidi, glyph_space, inline_align::layout_unit, solver::layout_units, style_values::keyword,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// Where a line begins that is wider than its box (`overlongLineAlign`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::engine) enum Overlong {
    /// At the start edge, whatever its alignment, so that it only overflows the end (CSS Text 3
    /// §text-align).
    #[default]
    Start,
    /// At the left edge, in right-to-left text too.
    Left,
    /// Where its alignment puts it: a centered line overflows both edges.
    Aligned,
}

impl Overlong {
    pub(in crate::engine) fn of(style: &ComputedStyle) -> Self {
        match keyword(&style.values, sm::StyleProperty::OverlongLineAlign) {
            Some("left") => Self::Left,
            Some("aligned") => Self::Aligned,
            Some(_) | None => Self::Start,
        }
    }
}

/// Where the line boxes of one block put their content along the inline axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::engine) struct LineAlign {
    pub(in crate::engine) ltr: LineSides,
    rtl: LineSides,
    /// The block's own direction, for lines without text.
    block_rtl: bool,
    justify: glyph_space::Justify,
    overlong: Overlong,
}

/// The alignment of the lines of one direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::engine) struct LineSides {
    /// Lines that end at a soft break. `None` is the physical left edge.
    pub(in crate::engine) all: Option<&'static str>,
    /// The last line and every line that ends at a forced break.
    pub(in crate::engine) last: Option<&'static str>,
    /// The start edge, which a justified line without separators falls back to.
    start: Option<&'static str>,
}

impl LineSides {
    /// CSS Text 3 §text-align-last: `auto` follows `text-align`, except that a justified
    /// block aligns its last lines to the start edge.
    fn resolve(align: Option<&str>, last: Option<&str>, rtl: bool, justifiable: bool) -> Self {
        let physical = |value: Option<&str>| match value {
            Some("justify") if justifiable => Some("justify"),
            Some("justify") => physical_inline_align(None, rtl),
            value => physical_inline_align(value, rtl),
        };
        Self {
            all: physical(align),
            last: match last {
                Some("auto") | None if align == Some("justify") => physical(None),
                Some("auto") | None => physical(align),
                explicit => physical(explicit),
            },
            start: physical(None),
        }
    }
}

impl LineAlign {
    pub(in crate::engine) fn resolve(
        align: Option<&str>,
        last: Option<&str>,
        rtl: bool,
        justify: glyph_space::Justify,
    ) -> Self {
        let justifiable = justify != glyph_space::Justify::None;
        Self {
            justify,
            ltr: LineSides::resolve(align, last, false, justifiable),
            rtl: LineSides::resolve(align, last, true, justifiable),
            block_rtl: rtl,
            overlong: Overlong::Start,
        }
    }

    pub(in crate::engine) fn overlong(self, overlong: Overlong) -> Self {
        Self { overlong, ..self }
    }

    #[cfg(test)]
    pub(in crate::engine) fn same(align: Option<&str>) -> Self {
        Self::resolve(align, None, false, Default::default())
    }

    /// Move each line to its aligned position and widen the justified lines.
    pub(in crate::engine) fn apply(
        self,
        lines: &mut [InlineLine],
        tokens: &[InlineToken],
        width: f64,
    ) {
        for line in lines {
            let available = if line.available_width.is_finite() {
                line.available_width
            } else {
                width.max(0.0)
            };
            let free = available - line.width;
            // Only the aligned line knows how much room remains after rounding each
            // text run to layout units. Grow the advance, leaving the glyph alone.
            // Bidi places this space after the marker in logical order.
            if free > 0.0
                && free.is_finite()
                && let Some(marker) = line.entries.iter_mut().find(|entry| {
                    entry
                        .token
                        .is_some_and(|i| tokens[i].marker == Marker::FlushSuffix)
                })
            {
                marker.width += free;
                line.width = available;
                continue;
            }
            // CSS Writing Modes 4 §2.4.3: with `unicode-bidi: plaintext` every line starts on
            // the side its own paragraph starts.
            let rtl =
                bidi::paragraph_level(line, tokens).map_or(self.block_rtl, |level| level % 2 == 1);
            let sides = if rtl { self.rtl } else { self.ltr };
            let align = if line.last { sides.last } else { sides.all };
            let align = if align == Some("justify") {
                if free > 0.0 && glyph_space::justify(line, tokens, free, self.justify) {
                    continue;
                }
                sides.start
            } else {
                align
            };
            let align = match self.overlong {
                Overlong::Start if free < 0.0 => physical_inline_align(None, rtl),
                Overlong::Left if free < 0.0 => None,
                Overlong::Start | Overlong::Left | Overlong::Aligned => align,
            };
            // Chrome lays out in units of 1/64 px: the line takes a whole number of them, and
            // the half of what is left is rounded down to them.
            let free = available - layout_units(line.width);
            line.x += match align {
                Some("center") => layout_unit(free / 2.0),
                Some("right") => free,
                _ => 0.0,
            };
        }
    }
}

/// Reduce logical and legacy text alignment to the physical inline positions the
/// fragmenter understands. With no explicit alignment, the initial `start` edge follows
/// the bidi paragraph direction (CSS Text 3 §text-align).
fn physical_inline_align(align: Option<&str>, rtl: bool) -> Option<&'static str> {
    match align {
        Some("center" | "-webkit-center") => Some("center"),
        Some("right" | "-webkit-right") => Some("right"),
        Some("left" | "-webkit-left") => None,
        Some("start") => rtl.then_some("right"),
        Some("end") => (!rtl).then_some("right"),
        None => rtl.then_some("right"),
        _ => None,
    }
}

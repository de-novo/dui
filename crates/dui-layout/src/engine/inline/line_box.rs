//! The strut, height and baseline of one line box.

use super::items::{InlineLineEntry, InlineToken};
use crate::{
    engine::{
        inline_align, text_fit,
        text_rules::{self, Share},
        text_style::container_fallback_line_height,
    },
    measure::{TextMeasurer, TextStyle},
};

#[derive(Clone, Copy, Debug)]
pub(in crate::engine) struct InlineStrut {
    pub(in crate::engine) ascent: f64,
    pub(in crate::engine) descent: f64,
    pub(in crate::engine) leading: Option<inline_align::Leading>,
    /// The block's `text-box-trim` edges, in its first available font.
    pub(in crate::engine) trim: text_rules::BoxTrim,
    /// The block's own `lineSpacing` and `paragraphSpacing`.
    pub(in crate::engine) spacing: (f64, f64),
    /// What the padding of the font adds under the first line, when others follow it.
    pub(in crate::engine) under_first: f64,
    /// The free space above the block that a ruby annotation of its first line may use.
    pub(in crate::engine) above: f64,
    /// Every line is exactly as tall as the strut (`lineStrutMode: exact`).
    pub(in crate::engine) exact: bool,
    /// Round each complete line in logical pixels, keeping its descent.
    pub(in crate::engine) round_from_bottom: bool,
}

impl InlineStrut {
    /// The strut on a line whose text has `scale` times its size.
    pub(in crate::engine) fn at(self, scale: f64) -> Self {
        self.leading.map_or(self, |leading| {
            let (ascent, descent) = leading.strut(scale);
            Self {
                ascent,
                descent,
                ..self
            }
        })
    }

    /// The height of a line with nothing taller than the strut.
    pub(in crate::engine) fn line_height(self) -> f64 {
        (self.ascent + self.descent).max(0.0)
    }
}

pub(in crate::engine) fn fallback_inline_strut(line_height: f64) -> InlineStrut {
    InlineStrut {
        ascent: line_height * 0.8,
        descent: line_height * 0.2,
        leading: None,
        trim: text_rules::BoxTrim::default(),
        spacing: (0.0, 0.0),
        under_first: 0.0,
        above: 0.0,
        exact: false,
        round_from_bottom: false,
    }
}

/// Metrics of the zero-width strut every block container line box starts with. CSS
/// distributes leading over the first available font's independently rounded ascent
/// and descent; shaped fallback glyphs of later content never change that strut.
pub(in crate::engine) fn inline_strut_metrics(
    style: &TextStyle,
    normal_line_height: Option<f64>,
    relative: bool,
    leading_share: Share,
    measurer: &mut dyn TextMeasurer,
) -> InlineStrut {
    let leading = inline_align::Leading::of(style, relative, leading_share, measurer)
        .with_reach(style, measurer);
    let (ascent, descent) = leading.strut(1.0);
    if !(ascent + descent).is_finite() {
        return fallback_inline_strut(container_fallback_line_height(style, normal_line_height));
    }
    InlineStrut {
        ascent,
        descent,
        leading: Some(leading),
        trim: text_rules::BoxTrim::default(),
        spacing: (0.0, 0.0),
        under_first: 0.0,
        above: 0.0,
        exact: false,
        round_from_bottom: false,
    }
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineLine {
    /// The line ends the block or ends at a forced break.
    pub(in crate::engine) last: bool,
    pub(in crate::engine) entries: Vec<InlineLineEntry>,
    pub(in crate::engine) indent: f64,
    pub(in crate::engine) x: f64,
    pub(in crate::engine) y: f64,
    pub(in crate::engine) available_width: f64,
    pub(in crate::engine) width: f64,
    pub(in crate::engine) line_height: f64,
    pub(in crate::engine) baseline: f64,
    /// Distance from the line metric to the origin used for drawing glyphs.
    pub(super) ink_offset: f64,
    /// The baseline of each box on a line edge (`vertical-align: top` and `bottom`), from
    /// the top of the line.
    pub(in crate::engine) groups: Vec<(usize, f64)>,
    /// The line only keeps the places of out-of-flow boxes. It has no height, and nothing
    /// that counts or trims line boxes sees it (CSS 2.1 §9.4.2).
    pub(in crate::engine) phantom: bool,
    /// The width of the preserved spaces that hang after the line. It is not in `width`.
    pub(in crate::engine) hang: f64,
    /// The space `textBoxTrim` removes below this line: it shortens the block, while the
    /// line box keeps its height for placing its contents.
    pub(in crate::engine) trim_end: f64,
    pub(in crate::engine) fitted: Option<text_fit::Fitted>,
}

impl InlineLine {
    pub(super) fn ink_baseline(&self) -> f64 {
        self.baseline + self.ink_offset
    }

    /// Size the line box by its contents.
    pub(in crate::engine) fn measure(
        &mut self,
        tokens: &[InlineToken],
        floor: f64,
        strut: Option<InlineStrut>,
    ) {
        if self.phantom {
            return;
        }
        if let Some(strut) = strut.filter(|strut| strut.exact) {
            self.line_height = strut.line_height();
            self.baseline = strut.ascent;
            self.groups = Vec::new();
        } else if let Some(strut) = strut {
            let line = inline_align::line_box(&self.entries, tokens, strut);
            self.line_height = (line.ascent + line.descent).max(0.0);
            self.baseline = line.ascent;
            self.groups = line.groups;
        } else {
            (self.line_height, self.baseline) =
                strutless_line_metrics(&self.entries, tokens, floor);
        }
        // A line may get its ascent and descent from different runs. Round their
        // sum once before advancing to the next line, never the running total.
        self.ink_offset = 0.0;
        if strut.is_some_and(|s| s.round_from_bottom) {
            // The alphabetic origin is the original ascent rounded in logical
            // pixels. The baseline reported for alignment keeps the descent.
            let ink = self.baseline.round();
            let height = self.line_height.round();
            self.baseline += height - self.line_height;
            self.line_height = height;
            self.ink_offset = ink - self.baseline;
        }
    }
}

/// The height and baseline of a line whose block has no known strut.
fn strutless_line_metrics(
    entries: &[InlineLineEntry],
    tokens: &[InlineToken],
    floor: f64,
) -> (f64, f64) {
    let on_line = || {
        entries
            .iter()
            .filter_map(|entry| entry.token)
            .map(|index| &tokens[index])
    };
    let (ascent, descent) = on_line()
        .flat_map(|token| &token.segments)
        .map(|segment| (segment.layout_ascent, segment.layout_descent))
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
        .unwrap_or_default();
    let height = on_line()
        .filter(|token| !token.collapsible_space())
        .map(|token| token.line_height)
        .fold(floor.max(ascent + descent), f64::max);
    let above = ((height - ascent - descent).max(0.0) / 2.0).floor();
    (height, above + ascent)
}

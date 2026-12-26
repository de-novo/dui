//! The items, characters, segments and tokens of inline content.

use crate::{
    containing_block::PositionedContainer,
    engine::{
        atomic_baseline,
        atomic_inline::contribution::Contribution,
        bidi, glyph_space, inline_align,
        output::{BoxNode, EdgeSizes, LayoutFacts},
        ruby,
        shared_style::SharedStyle,
        static_position, tab_stops,
        table::BoxArea,
        text_fit, text_rules,
        text_style::specified_font_size_of,
    },
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineSubtree {
    pub(in crate::engine) element: sm::Element,
    pub(in crate::engine) inherited: ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    pub(in crate::engine) inherited_zoom: f64,
    pub(in crate::engine) content_box: bool,
    pub(in crate::engine) out_of_flow: Vec<sm::Node>,
    pub(in crate::engine) root: Option<Box<BoxNode>>,
    pub(in crate::engine) facts: LayoutFacts,
    /// The transform inputs of the boxes in `root`, which the outermost layout applies.
    pub(in crate::engine) transforms: TransformStyles,
    pub(in crate::engine) width_basis: f64,
    /// Which laid-out line gives this box its baseline; `None` keeps the measured one.
    pub(in crate::engine) baseline: Option<atomic_baseline::Rule>,
}

pub(in crate::engine) type TransformStyles = BTreeMap<String, crate::transform::TransformStyle>;

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineItem {
    pub(in crate::engine) id: String,
    pub(in crate::engine) tag: Option<String>,
    pub(in crate::engine) unresolved: Vec<String>,
    /// See [`BoxNode::image_view_box`].
    pub(in crate::engine) image_view_box: Option<BoxArea>,
    pub(in crate::engine) atomic: bool,
    /// Atomic inline ancestor whose line box contains this item. Nested replaced elements are
    /// laid out inside that ancestor rather than becoming separately breakable parent-line objects.
    pub(in crate::engine) container: Option<usize>,
    /// Inline box this item is directly inside, atomic or not. A non-atomic parent's box
    /// covers its nested boxes along the line (CSS 2.1 §9.4.2).
    pub(in crate::engine) parent: Option<usize>,
    /// Used border and padding of a non-atomic inline box.
    pub(in crate::engine) edges: InlineEdges,
    /// `boxDecorationBreak: clone` on a non-atomic inline box ([`clone_edges`]).
    pub(in crate::engine) clone_edges: bool,
    /// Out-of-flow children whose containing block is this non-atomic inline box.
    pub(in crate::engine) positioned: Option<Box<InlinePositioned>>,
    /// The positioned descendants this box holds (see [`crate::containing_block`]).
    pub(in crate::engine) contains: PositionedContainer,
    /// Its `anchorName` names; an inline-level box has no record to keep them.
    pub(in crate::engine) anchor_names: Vec<String>,
    pub(in crate::engine) display: String,
    pub(in crate::engine) position: Option<String>,
    /// How far `position: relative` moves the box from its place on the line.
    pub(in crate::engine) relative: (f64, f64),
    pub(in crate::engine) horizontal_start: f64,
    pub(in crate::engine) horizontal_end: f64,
    pub(in crate::engine) vertical_start: f64,
    pub(in crate::engine) vertical_end: f64,
    pub(in crate::engine) vertical_extras: f64,
    pub(in crate::engine) content_box: bool,
    pub(in crate::engine) margin_left: f64,
    pub(in crate::engine) margin_right: f64,
    pub(in crate::engine) margin_top: f64,
    pub(in crate::engine) margin_bottom: f64,
    pub(in crate::engine) vertical_align: Option<String>,
    pub(in crate::engine) effective_zoom: f64,
    pub(in crate::engine) intrinsic: Option<(f64, f64)>,
    pub(in crate::engine) replaced: Option<ReplacedInline>,
    pub(in crate::engine) border_box_width: Option<f64>,
    pub(in crate::engine) border_box_height: Option<f64>,
    /// Definite content-box height an in-flow direct child resolves a percentage height
    /// against (CSS2 §10.5), when this atomic box's own height is proven before layout.
    pub(in crate::engine) percent_height_basis: Option<f64>,
    /// Rounded (ascent, descent) of the first available font at this box's used size
    /// (CSS2 §10.6.1): the vertical metrics a non-replaced inline box's content area is
    /// built from. `None` when the measurer cannot prove them; the rectangle then stays
    /// unproven through the item's unresolved evidence.
    pub(in crate::engine) content_area: Option<(f64, f64)>,
    /// The transform inputs of an atomic or replaced box.
    pub(in crate::engine) paint_transform: Option<crate::transform::TransformStyle>,
    /// Whether this box is a single-line horizontal flex container whose items sit at the
    /// cross-start edge (`align-items` normal, stretch or start; CSS Flexbox 1 §8.3).
    pub(in crate::engine) cross_start_items: bool,
    /// Border-box height resolved from a percentage `calc()` against the containing atomic
    /// box, and whether the box sits at that container's cross-start edge. Item bounds use
    /// it instead of the item's text line height.
    pub(in crate::engine) resolved_percent_height: Option<(f64, bool)>,
    pub(in crate::engine) inline_content_ascent: f64,
    pub(in crate::engine) inline_content_descent: f64,
    pub(in crate::engine) inline_content_line_height: f64,
    pub(in crate::engine) subtree: Option<InlineSubtree>,
    pub(in crate::engine) style: SharedStyle,
    /// How the box is aligned with the inline box around it.
    pub(in crate::engine) align: inline_align::Align,
    /// The font metrics and line height of a non-atomic box, for its strut.
    pub(in crate::engine) leading: inline_align::Leading,
    /// How far the box's baseline is above the baseline of `group`, and the struts of the
    /// inline boxes around its contents. `inline_align::resolve` sets them.
    pub(in crate::engine) rise: f64,
    pub(in crate::engine) group: inline_align::Group,
    pub(in crate::engine) around: Option<std::sync::Arc<[inline_align::Extent]>>,
    /// The box is a ruby annotation or inside one.
    pub(in crate::engine) annotation: Option<ruby::Placed>,
    pub(in crate::engine) ruby: bool,
    /// How far the box's own text is above the baseline the box is aligned by.
    pub(in crate::engine) text_lift: f64,
    /// The bidi controls this box's `unicode-bidi` and `direction` open and close.
    pub(in crate::engine) bidi: bidi::Controls,
}

impl InlineItem {
    pub(in crate::engine) fn holds_positioned_children(&self) -> bool {
        self.positioned
            .as_ref()
            .is_some_and(|positioned| !positioned.element.children.is_empty())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::engine) struct InlineEdges {
    pub(in crate::engine) border: EdgeSizes,
    pub(in crate::engine) padding: EdgeSizes,
    /// The box runs from right to left, so it starts with its right edge.
    pub(in crate::engine) rtl: bool,
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlinePositioned {
    pub(in crate::engine) element: sm::Element,
    pub(in crate::engine) inherited: ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    pub(in crate::engine) inherited_zoom: f64,
    /// The box the children were laid out against, and the children themselves.
    pub(in crate::engine) laid_out: Option<(f64, f64, Vec<BoxNode>)>,
    /// The transform inputs of those children and their contents.
    pub(in crate::engine) transforms: TransformStyles,
}

/// The limits of a content box that need no containing block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) struct PixelLimits {
    /// The smallest and the largest width.
    pub(in crate::engine) width: (Option<f64>, Option<f64>),
    pub(in crate::engine) height: (Option<f64>, Option<f64>),
}

/// The size inside its limits. The smallest one wins (CSS 2.1 §10.4).
fn within(size: f64, (min, max): (Option<f64>, Option<f64>)) -> f64 {
    size.min(max.unwrap_or(f64::INFINITY))
        .max(min.unwrap_or(0.0))
}

/// Used size of an inline-level replaced element (CSS 2.1 §10.3.2, §10.6.2). Percentages of
/// the containing block width stay symbolic until line layout knows that width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::engine) struct ReplacedInline {
    pub(in crate::engine) width: f64,
    pub(in crate::engine) height: f64,
    pub(in crate::engine) ratio: Option<f64>,
    pub(in crate::engine) height_auto: bool,
    pub(in crate::engine) percent_width: Option<f64>,
    pub(in crate::engine) percent_max_width: Option<f64>,
    /// The smallest and the largest content size in pixels.
    pub(in crate::engine) limits: PixelLimits,
    pub(in crate::engine) border_box: bool,
    pub(in crate::engine) horizontal_extras: f64,
    pub(in crate::engine) vertical_extras: f64,
    /// An axis can carry the measure fallback while still being unproven. These
    /// flags distinguish that fallback evidence from a concrete intrinsic size.
    pub(in crate::engine) width_axis_unproven: bool,
    /// Top and bottom margin.
    pub(in crate::engine) margins: (f64, f64),
    pub(in crate::engine) baseline: atomic_baseline::Replaced,
    /// The box's alignment and how far the inline box around it is raised, to place the box
    /// again when its height follows the width of the line.
    pub(in crate::engine) align: inline_align::Align,
    pub(in crate::engine) parent_rise: f64,
}

impl ReplacedInline {
    /// The content size once the width of the containing block is known.
    pub(in crate::engine) fn size_in(&self, containing: f64) -> (f64, f64) {
        let content = |fraction: f64| {
            let px = fraction * containing;
            if self.border_box {
                (px - self.horizontal_extras).max(0.0)
            } else {
                px
            }
        };
        let mut width = self.percent_width.map_or(self.width, content);
        if let Some(fraction) = self.percent_max_width {
            width = width.min(content(fraction));
        }
        let width = within(width, self.limits.width);
        let height = match self.ratio {
            Some(ratio) if self.height_auto => width / ratio,
            _ => self.height,
        };
        // An automatic width would follow the height back by the ratio.
        let height = if self.percent_width.is_some() {
            within(height, self.limits.height)
        } else {
            height
        };
        (width, height)
    }
}

// CSS Text 3 §4.1.2. Keep the interval separate from the advance:
// the latter depends on the line origin, even across styled spans.
#[derive(Clone, Debug)]
pub(in crate::engine) struct TabStop {
    interval: f64,
    /// Half the advance of `0`. A stop closer than this is skipped.
    half_ch: f64,
    /// Explicit stops before the interval takes over (`tabStops`).
    explicit: Vec<sm::TabStopSpec>,
    /// The text up to the next tab, which a stop of another alignment than `start` places.
    column: tab_stops::Column,
}

impl TabStop {
    pub(in crate::engine) fn resolve(
        computed: &ComputedStyle,
        env: LayoutEnvironment,
        style: &TextStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Option<Self> {
        let property = sm::StyleProperty::TabSize;
        if computed.unresolved_values.contains_key(&property) {
            return None;
        }
        let interval = match computed.values.get(&property) {
            Some(sm::StyleValue::Number { value }) => {
                *value * measurer.measure(" ", style, None).width
            }
            Some(length @ (sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. })) => {
                let specified = specified_font_size_of(computed, env, env.root_font_size);
                value_length_px(length, env, specified, 0.0)?
            }
            None => 8.0 * measurer.measure(" ", style, None).width,
            Some(_) => return None,
        };
        if !interval.is_finite() || interval < 0.0 {
            return None;
        }
        let mut digit = style.clone();
        digit.font.letter_spacing = 0.0;
        let half_ch = measurer.measure("0", &digit, None).width * 0.5;
        Some(Self {
            interval,
            half_ch,
            explicit: tab_stops::stops(computed),
            column: tab_stops::Column::default(),
        })
    }

    pub(in crate::engine) fn is_aligned(&self) -> bool {
        self.explicit
            .iter()
            .any(|stop| stop.alignment != sm::TabAlignment::Start)
    }

    pub(in crate::engine) fn set_column(&mut self, column: tab_stops::Column) {
        self.column = column;
    }

    pub(in crate::engine) fn advance(&self, x: f64) -> f64 {
        if let Some(advance) = tab_stops::advance_to_next(&self.explicit, x, self.column) {
            return advance;
        }
        if self.interval == 0.0 {
            return 0.0;
        }
        let next = self.interval - x.rem_euclid(self.interval);
        if next < self.half_ch {
            next + self.interval
        } else {
            next
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineChar {
    /// Advance of an inline box edge (margin, or border and padding). It has no text.
    pub(in crate::engine) edge: Option<f64>,
    /// Which edge of which inline box `edge` is.
    pub(in crate::engine) side: Option<bidi::Side>,
    pub(in crate::engine) tab: Option<std::sync::Arc<TabStop>>,
    pub(in crate::engine) rules: text_rules::TextRules,
    /// A soft hyphen follows this character; a break there shows this text.
    pub(in crate::engine) hyphen_after: Option<std::sync::Arc<str>>,
    pub(in crate::engine) ch: char,
    pub(in crate::engine) break_all: bool,
    pub(in crate::engine) item: Option<usize>,
    pub(in crate::engine) node_id: Option<std::sync::Arc<str>>,
    pub(in crate::engine) list_marker: bool,
    pub(in crate::engine) style: SharedStyle,
    /// The resolved bidi embedding level (UAX #9).
    pub(in crate::engine) bidi: bidi::Levels,
    pub(in crate::engine) glyph: glyph_space::Glyph,
}

impl InlineChar {
    /// A character without rules of its own.
    pub(in crate::engine) fn mark(
        ch: char,
        item: Option<usize>,
        style: impl Into<SharedStyle>,
    ) -> Self {
        Self {
            side: None,
            bidi: Default::default(),
            edge: None,
            rules: Default::default(),
            glyph: Default::default(),
            hyphen_after: None,
            tab: None,
            break_all: false,
            ch,
            item,
            node_id: None,
            list_marker: false,
            style: style.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineSegment {
    pub(in crate::engine) item: Option<usize>,
    pub(in crate::engine) node_id: Option<std::sync::Arc<str>>,
    pub(in crate::engine) list_marker: bool,
    pub(in crate::engine) text: String,
    pub(in crate::engine) width: f64,
    pub(in crate::engine) height: f64,
    pub(in crate::engine) ascent: f64,
    pub(in crate::engine) layout_ascent: f64,
    pub(in crate::engine) layout_descent: f64,
    pub(in crate::engine) style: SharedStyle,
    pub(in crate::engine) break_widths: Vec<f64>,
    pub(in crate::engine) bidi: bidi::Levels,
    pub(in crate::engine) place: inline_align::Placement,
    pub(in crate::engine) glyph: glyph_space::Glyph,
}

/// How a generated ellipsis shares a line with the retained text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::engine) enum Marker {
    #[default]
    Normal,
    /// The marker takes the free space before the retained suffix.
    FlushSuffix,
    /// Both ends and the marker keep the measured advances used for the cut.
    Balanced,
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineToken {
    /// No line may end before this token.
    pub(in crate::engine) joined: bool,
    /// The same on a line that is too narrow for the phrase it starts with. The two only
    /// differ in text with `word-break: auto-phrase`.
    pub(in crate::engine) joined_in_parts: bool,
    /// The end edges of inline boxes after a space. A line that ends at the space keeps them.
    pub(in crate::engine) tail: bool,
    /// The item of the atomic inline box this token is.
    pub(in crate::engine) atomic: Option<usize>,
    /// What the atomic box asks of the width of its block, when that is not `width`.
    pub(in crate::engine) contribution: Option<Contribution>,
    pub(in crate::engine) tab: Option<std::sync::Arc<TabStop>>,
    pub(in crate::engine) segments: Vec<InlineSegment>,
    pub(in crate::engine) width: f64,
    pub(in crate::engine) line_height: f64,
    pub(in crate::engine) space: bool,
    pub(in crate::engine) preserved_space: bool,
    pub(in crate::engine) marker: Marker,
    pub(in crate::engine) pretty: bool,
    /// What another line costs when the lines of the block are balanced; see `balance`.
    pub(in crate::engine) balance: Option<f64>,
    /// How the text of the block is fitted to its lines. Only the first token has it.
    pub(in crate::engine) fit: Option<std::sync::Arc<text_fit::Plan>>,
    /// The ink outside the word that counts for the width of its line.
    pub(in crate::engine) overhang: crate::engine::ink_width::Overhang,
    /// The area that the text of the block flows around. Only the first token has it.
    pub(in crate::engine) exclusion: Option<std::sync::Arc<super::exclusion::Exclusion>>,
    pub(in crate::engine) unsupported_word_break: bool,
    pub(in crate::engine) unknown_mark: bool,
    /// Automatic hyphenation has no rules for the language of a word here.
    pub(in crate::engine) unhyphenated: bool,
    /// More width that must fit for the token to stay on a line that began before it.
    pub(in crate::engine) keeps: f64,
    pub(in crate::engine) hard_break: bool,
    pub(in crate::engine) replaced: Option<ReplacedInline>,
    /// The token ends at a soft hyphen: the text and width a break after it adds.
    pub(in crate::engine) hyphen: Option<(std::sync::Arc<str>, f64)>,
}

impl InlineToken {
    pub(in crate::engine) fn width_at(&self, x: f64) -> f64 {
        self.tab.as_ref().map_or(self.width, |tab| tab.advance(x))
    }

    pub(in crate::engine) fn has_text(&self) -> bool {
        self.segments.iter().any(|part| !part.text.is_empty())
    }

    /// A space that is removed at the start and the end of a line.
    pub(in crate::engine) fn collapsible_space(&self) -> bool {
        self.space && !self.preserved_space && !self.hard_break
    }

    /// The token only keeps the place of an out-of-flow box.
    pub(in crate::engine) fn is_place(&self) -> bool {
        !self.segments.is_empty() && self.segments.iter().all(static_position::is_place)
    }

    /// The token stays at the end of the line when the line ends at the space before it.
    pub(in crate::engine) fn stays(&self) -> bool {
        self.tail || self.is_place()
    }

    pub(in crate::engine) fn pre_wrap_space(&self) -> bool {
        self.preserved_space
            && self.space
            && self
                .segments
                .first()
                .is_some_and(|s| s.style.white_space == "pre-wrap")
    }

    pub(in crate::engine) fn segment_width(
        &self,
        segment: &InlineSegment,
        entry: &InlineLineEntry,
    ) -> f64 {
        // A line that ends at a soft hyphen shows the hyphen after the token's last text,
        // inside that text's box.
        let hyphen = if entry.hyphen > 0.0
            && self
                .segments
                .iter()
                .rev()
                .find(|part| !part.text.is_empty())
                .is_some_and(|last| std::ptr::eq(last, segment))
        {
            entry.hyphen
        } else {
            0.0
        };
        hyphen + self.text_segment_width(segment, entry)
    }

    fn text_segment_width(&self, segment: &InlineSegment, entry: &InlineLineEntry) -> f64 {
        if self.tab.is_some() {
            entry.width
        } else {
            segment.width + glyph_space::segment_change(self, segment, entry)
        }
    }
}

/// Stand-ins for the start and end edges of an inline box in the character stream. They
/// carry an advance and no text, so they take no part in white space or line breaking.
pub(in crate::engine) const INLINE_EDGE_OPEN: char = '\u{2068}';
pub(in crate::engine) const INLINE_EDGE_CLOSE: char = '\u{2069}';

#[derive(Clone, Debug)]
pub(in crate::engine) struct InlineLineEntry {
    pub(in crate::engine) token: Option<usize>,
    /// The forced break that ends the line, when the break alone holds the line open or an
    /// inline box around it adds to the line's height.
    pub(in crate::engine) end: Option<usize>,
    pub(in crate::engine) width: f64,
    /// What the token gains at the start and at the end of the line. It is already part of
    /// `width`, like the space that justification adds to each segment.
    pub(in crate::engine) start_change: f64,
    pub(in crate::engine) end_change: f64,
    pub(in crate::engine) spread: Vec<glyph_space::Spread>,
    /// The width of the hyphen shown where the line ends at a soft hyphen. It is already
    /// part of `width`.
    pub(in crate::engine) hyphen: f64,
}

impl InlineLineEntry {
    pub(in crate::engine) fn new(token: Option<usize>, width: f64) -> Self {
        Self {
            token,
            end: None,
            width,
            start_change: 0.0,
            end_change: 0.0,
            spread: Vec::new(),
            hyphen: 0.0,
        }
    }
}

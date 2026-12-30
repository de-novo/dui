//! The input, result and error types of the layout.

use super::{
    orthogonal::{GlyphTurn, Upright},
    scroll::{EdgeFade, ScrollIndicators, ScrollPosition},
    table::{BoxArea, CollapsedBorder},
};
use crate::{
    containing_block::PositionedContainer,
    math_sign::PlacedGlyph,
    measure::{TextMeasurer, TextStyle},
    pixel_snapping::PixelSnapping,
    style::QueryContainers,
};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutInput {
    pub component: String,
    pub width: f64,
    pub height: f64,
    pub root_font_size: Option<f64>,
    pub font_scale: Option<f64>,
    /// Effective zoom of the flat-tree ancestors above the input component root.
    /// Internal independent-formatting-context probes use this so the root's own
    /// zoom factor is still applied exactly once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    pub color_scheme: Option<String>,
}

/// Vector geometry of a predefined symbolic counter inside its marker box. The
/// counter characters remain in `text` as evidence and alternative text, but a renderer
/// must paint this shape instead of exposing those characters as element-font glyphs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMarkerSymbol {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The image a marker of kind `image` draws in its rectangle: the paint of the
    /// list item's `list-style-image`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<sm::FillPaint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLineFragment {
    pub line: usize,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    /// Generated list-marker text. The fragment is layout evidence for the marker box,
    /// never source text or a DOM child.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub list_marker: bool,
    /// The text runs right to left. A bracket alone in its fragment has no letter that says so,
    /// and is drawn mirrored (UAX 9, rule L4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub right_to_left: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_symbol: Option<Box<ListMarkerSymbol>>,
    /// The quarter turn of text in a vertical line ([`GlyphTurn`]). The rectangle is the
    /// turned one, and `baseline` is then the x of the baseline relative to the box, the
    /// distance across the line from its edge the glyph tops face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<GlyphTurn>,
    /// The horizontal scale the glyphs are drawn at about the left edge, for text squeezed
    /// into a cell narrower than it (`combinedUprightText`) or stretched (`glyphScaleX`). The
    /// rectangle is the scaled one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub squeeze: Option<f64>,
    /// The glyphs drawn in place of those of the text, from its left edge and its baseline: a
    /// form of a sign that a formula has at another size.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glyphs: Vec<PlacedGlyph>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub baseline: f64,
    pub style: TextStyle,
}

impl TextLineFragment {
    /// The metric of the line before the glyph origin was put on a whole row.
    pub(super) fn metric_baseline(&self) -> f64 {
        self.baseline
            - self
                .style
                .font
                .glyphs
                .map_or(0.0, |glyphs| glyphs.ink_offset)
    }

    /// Whether this is no text but the place of inline boxes, each of which stands in a line as
    /// an object character. Boxes at one place, one in the other, share a fragment.
    pub fn holds_boxes(&self) -> bool {
        self.node_id.is_none()
            && !self.text.is_empty()
            && self.text.chars().all(|ch| ch == '\u{fffc}')
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSizes {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// One line's part of an inline box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InlineBoxFragment {
    pub line: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The box goes on past the left end of this part, which has no edge of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_left: bool,
    /// The same for the right end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_right: bool,
    /// In a vertical line the box goes on past the top of this part instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_top: bool,
    /// The same for the bottom.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_bottom: bool,
    /// How far the line box reaches above and below this part.
    #[serde(default, skip_serializing_if = "crate::measure::is_zero")]
    pub line_above: f64,
    #[serde(default, skip_serializing_if = "crate::measure::is_zero")]
    pub line_below: f64,
    /// How much of this part is preserved spaces that hang after the text of the line.
    #[serde(default, skip_serializing_if = "crate::measure::is_zero")]
    pub hang: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxNode {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub border: EdgeSizes,
    #[serde(default)]
    pub padding: EdgeSizes,
    /// Physical space reserved for classic scroll indicators inside the border box.
    /// This is separate from author padding even though CSS paints the gutter as an
    /// extension of the padding area.
    #[serde(default)]
    pub scrollbar: EdgeSizes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_lines: Vec<TextLineFragment>,
    /// Where the block overflow ellipsis of a clamped line-clamp container is
    /// (CSS Overflow 4 §block-ellipsis): after the content of the last line box before the
    /// clamp point. Like an inline ellipsis it is one of the fragments in `textLines`, and
    /// the line is already cut to hold it. Absent when nothing was clamped or the box has
    /// `blockEllipsis: no-ellipsis`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_ellipsis: Option<Box<BlockEllipsisAnchor>>,
    /// Inline overflow ellipses placed by layout, one per overflowing line box. Their
    /// coordinates use the same box coordinate space as text fragments (CSS Overflow 3
    /// §text-overflow). The fragments in `textLines` have already been clipped around them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline_ellipses: Vec<BlockEllipsisAnchor>,
    /// The part of a non-atomic inline box on each line it is on, in line order and relative
    /// to the box. Only such a box has them: its text is in its block container's `textLines`,
    /// so its background and borders are drawn, per line, before that text (CSS 2.1 §E.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline_fragments: Vec<InlineBoxFragment>,
    /// The borders of a table with `borderCollapse: collapse`, relative to the box and
    /// weakest first. They are drawn over the backgrounds of the cells. The table and its
    /// cells have this field and draw no borders of their own; a cell's list is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsed_borders: Option<Vec<CollapsedBorder>>,
    /// The part of the box that its background, borders and shadow cover, when that is not
    /// the whole box: a table without its captions, or a `decorationArea`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoration_area: Option<BoxArea>,
    /// The view box of a replaced image (`imageCrop`) as fractions of its natural size:
    /// only this part of the image is drawn, scaled to where the box places the image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_view_box: Option<BoxArea>,
    /// The positioned descendants this box is the containing block of. Paint order clips and
    /// stacks them by the same answer.
    #[serde(default, skip_serializing_if = "PositionedContainer::is_none")]
    pub contains_positioned: PositionedContainer,
    /// How far a scroll container's content is scrolled in the frame a still capture shows.
    /// Positions here stay unscrolled; [`scrolled`] applies the offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_offset: Option<ScrollPosition>,
    /// How far the content of a scroll container can be scrolled to its right and bottom end.
    /// Known only to the program that made this layout, not part of its written form.
    #[serde(skip)]
    pub scroll_range: Option<ScrollPosition>,
    /// How far the scroll offsets of its scroll containers and sticky positioning move this
    /// box from its layout position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_shift: Option<ScrollPosition>,
    /// How far the content of this scroll container fades toward its edges
    /// (`scrollEdgeEffect`), at its initial scroll position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_fade: Option<Box<EdgeFade>>,
    /// The notch cut into one of the box's edges (`edgeCutout`), which its background,
    /// border, shadow and clip follow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_cutout: Option<crate::edge_cutout::EdgeCutout>,
    /// `placementVisibility` hides this anchored box and everything in it (CSS Anchor
    /// Positioning 1 §5.1, strongly hidden), or its `fittingAlternative` container shows
    /// another child.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub placement_hidden: bool,
    /// The arrow of a popover, pointing at its source ([`crate::PopoverArrow`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popover_arrow: Option<crate::PopoverArrow>,
    /// How the painter puts the edges of this box on device pixels.
    #[serde(default, skip_serializing_if = "PixelSnapping::is_auto")]
    pub pixel_snapping: PixelSnapping,
    /// The classic scroll indicators of a scroll container in the frame a still capture
    /// shows ([`scroll::ScrollIndicators`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_indicators: Option<Box<ScrollIndicators>>,
    /// The lines on the edges its content can still scroll past, in its border box
    /// (`scrollEdgeLine`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scroll_edge_lines: Vec<crate::IndicatorRect>,
    /// A transform layout itself gives the box, in its border-box coordinates and under its
    /// own `transform`: the projection of a wheel's row, the enlargement under its lens, a
    /// depth alignment or the step of a repeated copy. [`crate::transform`] composes it into
    /// [`BoxNode::transform`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_transform: Option<Box<crate::transform::Matrix4>>,
    /// On a box whose particles have depth: the map from its `x`, `y` and distance in front of
    /// its plane to the painted page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particle_view: Option<Box<crate::transform::Matrix4>>,
    /// On a copy that `repeatedCopies` adds: the factors its colors and opacity are
    /// multiplied by ([`crate::repeated_copies`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_tint: Option<crate::repeated_copies::CopyTint>,
    /// The gaps of a grid container, and of a multi-column container between columns
    /// that both have content, for gap decorations and column rules ([`crate::gaps`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<crate::GapSegment>,
    /// The part of a block box in each column it is split over, in flow order and relative
    /// to the box, whose rectangle is their union (CSS Fragmentation 3 §2). Its background
    /// and borders are drawn per fragment, sliced or cloned by `boxDecorationBreak`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_fragments: Vec<BoxArea>,
    /// The lines that belong to a formula, relative to the box and drawn in its text color:
    /// the bar of a fraction (MathML Core §3.3.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formula_lines: Vec<BoxArea>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<BoxNode>,
    /// The paint transform of a transformed box. Its layout position above stays the
    /// untransformed one (CSS Transforms 1 §2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<Box<crate::transform::BoxTransform>>,
}

impl BoxNode {
    /// Gives back the memory that the lists of the finished tree do not use.
    pub(crate) fn drop_spare_room(&mut self) {
        self.text_lines.shrink_to_fit();
        self.children.shrink_to_fit();
        for child in &mut self.children {
            child.drop_spare_room();
        }
    }

    /// A box of this size at this place, with nothing else known about it.
    pub(crate) fn at((x, y): (f64, f64), (width, height): (f64, f64)) -> Self {
        Self {
            id: String::new(),
            kind: String::new(),
            tag: None,
            x,
            y,
            width,
            height,
            border: EdgeSizes::default(),
            padding: EdgeSizes::default(),
            scrollbar: EdgeSizes::default(),
            unresolved: Vec::new(),
            text_lines: Vec::new(),
            block_ellipsis: None,
            inline_ellipses: Vec::new(),
            inline_fragments: Vec::new(),
            collapsed_borders: None,
            decoration_area: None,
            image_view_box: None,
            block_fragments: Vec::new(),
            formula_lines: Vec::new(),
            edge_fade: None,
            edge_cutout: None,
            contains_positioned: PositionedContainer::default(),
            scroll_offset: None,
            scroll_range: None,
            scroll_shift: None,
            placement_hidden: false,
            popover_arrow: None,
            pixel_snapping: PixelSnapping::Auto,
            scroll_indicators: None,
            scroll_edge_lines: Vec::new(),
            placed_transform: None,
            particle_view: None,
            copy_tint: None,
            gaps: Vec::new(),
            children: Vec::new(),
            transform: None,
        }
    }
}

/// The position of an overflow ellipsis, in the same coordinates as text fragments.
/// `available` is the inline space left between the anchor and the applicable line-box
/// end edge. Layout has already measured and placed the ellipsis and cut the line for it
/// (CSS Overflow 3 §text-overflow, CSS Overflow 4 §block-ellipsis).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockEllipsisAnchor {
    /// Zero-based index of the line box that carries the ellipsis.
    pub line: usize,
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub baseline: f64,
    pub available: f64,
    pub style: TextStyle,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxTree {
    pub component: String,
    pub viewport: Size2,
    pub root: BoxNode,
}

/// Layout facts of one laid-out node that the box tree does not carry, keyed by the model
/// node id (`BoxNode::id`). Callers that answer DOM measurement reads use them to decide
/// which reads a box can prove (offset parents, scroll extents, inline boxes).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeLayoutFacts {
    /// Only the expressions resolved against a proven basis in this layout.
    /// Deserialized facts have no such evidence.
    #[serde(skip)]
    pub resolved_insets: Option<std::sync::Arc<InsetExpressions>>,
    /// Computed `display` keyword, or the element's default display when no declaration
    /// set one. `None` for nodes without an element (text, anonymous table boxes).
    pub display: Option<String>,
    /// Computed `position` keyword; `None` when no declaration set it.
    pub position: Option<String>,
    /// Nothing of the box comes from its containing block: an absolutely positioned box with a
    /// proven size of its own, at its place in the flow.
    #[serde(skip)]
    pub stands_in_flow: bool,
    /// Computed physical float side (`left` or `right`); `None` when the box does not float.
    pub float: Option<String>,
    /// Computed `overflow-x` keyword; `None` when no declaration set it.
    pub overflow_x: Option<String>,
    /// Computed `overflow-y` keyword; `None` when no declaration set it.
    pub overflow_y: Option<String>,
    /// A transform or translate moved the box away from its layout position.
    pub moved: bool,
    /// How far relative positioning moved the box from its place in the flow, `(x, y)`.
    #[serde(skip)]
    pub relative_offset: (f64, f64),
    /// Resolved margins.
    pub margin: EdgeSizes,
    /// Effective zoom applied to this box's used lengths. The box tree is in the
    /// zoomed coordinate space; DOM offset/client metrics divide by this factor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_zoom: Option<f64>,
    /// `Some(atomic)` when the box is an item of an inline formatting context; `false`
    /// marks a non-atomic inline box, which has no padding or border in the box tree.
    pub inline_item: Option<bool>,
    /// The inline contribution was isolated and the final grid contents were laid out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline_size_contained: bool,
    /// Layout containment hides the baselines of the box from the box around it.
    #[serde(skip)]
    pub layout_contained: bool,
    /// Set for a table cell.
    #[serde(skip)]
    pub cell_end: Option<CellEnd>,
    /// A full-height flex item reached its definite automatic minimum.
    #[serde(skip)]
    pub capped_column_minimum: bool,
    /// The node's inline-axis input is independent of its own contents in the layout
    /// engine's proven subset. This is not a whole-box proof: callers still have to
    /// rule out unresolved external boxes that participated in the allocation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline_size_input_proven: bool,
    /// The leaf used the measured pretty wrapping pass without external exclusions.
    #[serde(skip)]
    pub pretty_wrapped: bool,
    /// `maxLines` of a laid-out line-clamp container (CSS Overflow 4 §max-lines). Such a
    /// box establishes an independent block formatting context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<usize>,
    /// Resolved metrics of a textarea leaf, before native control sizing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textarea_style: Option<TextStyle>,
    /// Whether the box has a vertical scrollbar is one of `scrollbar_inline_unknowns` and
    /// waits for its contents.
    #[serde(skip)]
    pub vertical_bar_open: bool,
    /// Axis-specific reasons the inline-axis content box of this scroll container is
    /// not proven: an unproven classic vertical scroll indicator or gutter would consume
    /// inline content-box space. The outer border box does not depend on them; readers
    /// of the content-box inline size (`clientWidth`, query-container inline sizes) and
    /// geometry derived from it treat them as the blocking evidence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scrollbar_inline_unknowns: Vec<String>,
    /// The block-axis counterpart of `scrollbar_inline_unknowns` (`clientHeight`,
    /// query-container block sizes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scrollbar_block_unknowns: Vec<String>,
    /// The container-query units the content box of this element gives its descendants, when
    /// it is a query container whose size is proven.
    #[serde(skip)]
    pub query_container: Option<QueryContainers>,
    /// What the engine keeps for turning a vertical subtree; it says nothing to callers.
    #[serde(skip)]
    pub turning: TurningFacts,
}

/// What a table cell gives the baseline of its row (CSS 2.2 §17.5.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellEnd {
    /// The cell takes part in the baseline alignment of its row.
    pub(crate) on_baseline: bool,
    /// From the bottom of its content box to the bottom of the cell.
    pub(crate) below: f64,
}

/// What the engine notes on a node of a vertical subtree until the subtree is turned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurningFacts {
    /// The margins across the line of an atomic box in it, top and bottom, which
    /// [`NodeLayoutFacts::margin`] leaves out.
    pub(crate) line_margins: (f64, f64),
    /// The boxes of a horizontal box in a vertical subtree.
    pub(crate) upright: Option<Box<Upright>>,
}

/// Facts for every laid-out node of one layout, keyed by model node id.
pub type InsetExpressions = BTreeMap<sm::StyleProperty, sm::LengthExpressionNode>;
pub type ResolvedInsets = BTreeMap<String, std::sync::Arc<InsetExpressions>>;

pub type LayoutFacts = BTreeMap<String, NodeLayoutFacts>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Size2 {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutError(pub String);

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LayoutError {}

pub trait LayoutMeasurer: TextMeasurer {}
impl<T: TextMeasurer> LayoutMeasurer for T {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A viewer keeps the box tree of each screen it shows, a thousand boxes and more. What
    /// few boxes have lies beside the box.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_box_and_a_line_are_small() {
        assert!(size_of::<BoxNode>() <= 820, "{}", size_of::<BoxNode>());
        let line = size_of::<TextLineFragment>();
        assert!(line <= 540, "{line}");
    }
}

mod balance;
mod containment;
mod fixed_table;
mod pretty;

use crate::measure::{TextFont, TextMeasure, TextMeasurer, TextStyle, inline_leading_metrics};
use crate::style::{
    ComputedStyle, FontUnitMetrics, LayoutEnvironment, compute_style, font_relative_unit,
    value_length_px,
};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use taffy::prelude::*;
use taffy::style_helpers::{flex, line, minmax, repeat, span};
use taffy::{
    AvailableSpace, Direction, GridPlacement, LayoutInput as TaffyInput, MaxTrackSizingFunction,
    MinTrackSizingFunction, NodeId, Overflow, RepetitionCount, TrackSizingFunction,
    compute_leaf_layout,
};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_symbol: Option<ListMarkerSymbol>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub baseline: f64,
    pub style: TextStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSizes {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_lines: Vec<TextLineFragment>,
    /// Where the block overflow ellipsis of a clamped line-clamp container starts
    /// (CSS Overflow 4 §block-ellipsis): the inline end of the content of the last line
    /// box before the clamp point. Absent when nothing was clamped or the box has
    /// `blockEllipsis: no-ellipsis`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_ellipsis: Option<BlockEllipsisAnchor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<BoxNode>,
}

/// The position of a block overflow ellipsis, in the same coordinates as text fragments.
/// `available` is the inline space left between the anchor and the line box end; an
/// ellipsis wider than that displaces content at the end of the line (CSS Overflow 4
/// §block-ellipsis), which a renderer must do with its own font metrics.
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
    /// Computed `display` keyword, or the element's default display when no declaration
    /// set one. `None` for nodes without an element (text, anonymous table boxes).
    pub display: Option<String>,
    /// Computed `position` keyword; `None` when no declaration set it.
    pub position: Option<String>,
    /// Computed physical float side (`left` or `right`); `None` when the box does not float.
    pub float: Option<String>,
    /// Computed `overflow-x` keyword; `None` when no declaration set it.
    pub overflow_x: Option<String>,
    /// Computed `overflow-y` keyword; `None` when no declaration set it.
    pub overflow_y: Option<String>,
    /// A transform or translate moved the box away from its layout position.
    pub moved: bool,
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
}

/// Facts for every laid-out node of one layout, keyed by model node id.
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct FloatRect {
    top: f64,
    bottom: f64,
    left: f64,
    right: f64,
    left_float: bool,
}

#[derive(Clone, Debug)]
struct TextIndent {
    value: sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
}

impl TextIndent {
    fn length_px(
        length: &sm::Length,
        env: LayoutEnvironment,
        font_size: f64,
        base: f64,
        intrinsic: bool,
    ) -> Option<f64> {
        if intrinsic && length.unit == sm::LengthUnit::Percent {
            return Some(0.0);
        }
        crate::style::length_px(length, env, font_size, base)
    }

    fn value_px(
        value: &sm::StyleValue,
        env: LayoutEnvironment,
        font_size: f64,
        base: f64,
        intrinsic: bool,
        depth: usize,
    ) -> Option<f64> {
        if depth > 8 {
            return None;
        }
        match value {
            sm::StyleValue::Length { value, unit } => Self::length_px(
                &sm::Length {
                    value: *value,
                    unit: *unit,
                },
                env,
                font_size,
                base,
                intrinsic,
            ),
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => Some(
                Self::length_px(preferred, env, font_size, base, intrinsic)?.clamp(
                    Self::length_px(min, env, font_size, base, intrinsic)?,
                    Self::length_px(max, env, font_size, base, intrinsic)?,
                ),
            ),
            sm::StyleValue::Token { resolved, .. } => resolved.as_deref().and_then(|value| {
                Self::value_px(value, env, font_size, base, intrinsic, depth + 1)
            }),
            sm::StyleValue::Unresolved { refinement, .. } => {
                refinement.as_deref().and_then(|value| {
                    Self::value_px(value, env, font_size, base, intrinsic, depth + 1)
                })
            }
            sm::StyleValue::Color { .. }
            | sm::StyleValue::Number { .. }
            | sm::StyleValue::Keyword { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::Position { .. } => None,
        }
    }

    fn nonzero_value(value: &sm::StyleValue, depth: usize) -> bool {
        if depth > 8 {
            return true;
        }
        match value {
            sm::StyleValue::Length { value, .. } => *value != 0.0,
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => min.value != 0.0 || preferred.value != 0.0 || max.value != 0.0,
            sm::StyleValue::Token { resolved, .. } => resolved
                .as_deref()
                .is_some_and(|value| Self::nonzero_value(value, depth + 1)),
            sm::StyleValue::Unresolved { refinement, .. } => refinement
                .as_deref()
                .map_or(true, |value| Self::nonzero_value(value, depth + 1)),
            sm::StyleValue::Color { .. }
            | sm::StyleValue::Number { .. }
            | sm::StyleValue::Keyword { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::Position { .. } => false,
        }
    }

    fn nonzero(&self) -> bool {
        Self::nonzero_value(&self.value, 0)
    }

    /// Used indent for one layout pass. CSS Text 3 §8.1 resolves percentages against
    /// the block container's own inline-axis inner size and treats them as zero while
    /// that size is being determined intrinsically.
    fn px(&self, inner_width: Option<f64>, intrinsic: bool) -> Option<f64> {
        let base = inner_width.unwrap_or(0.0);
        Self::value_px(&self.value, self.env, self.font_size, base, intrinsic, 0)
            .filter(|px| px.is_finite())
    }
}

/// Natural content-box dimensions of a replaced leaf, one axis at a time.
/// A missing axis is unknown evidence, not a zero size: measure-time fallbacks
/// stay in the measure path and the unresolved reason stays on the box.
#[derive(Clone, Copy, Debug)]
struct IntrinsicSize {
    width: Option<f64>,
    height: Option<f64>,
}

impl IntrinsicSize {
    fn full(width: f64, height: f64) -> Self {
        Self {
            width: Some(width),
            height: Some(height),
        }
    }

    fn pair(self) -> Option<(f64, f64)> {
        self.width.zip(self.height)
    }
}

#[derive(Clone, Debug)]
struct LeafContext {
    text: String,
    style: TextStyle,
    container_normal_line_height: Option<f64>,
    container_strut: InlineStrut,
    intrinsic: Option<IntrinsicSize>,
    float_rects: Vec<FloatRect>,
    replaced_shrink_to_available: bool,
    no_wrap: bool,
    measure_insets: Size<f64>,
    inline_tokens: Vec<InlineToken>,
    text_indent: Option<TextIndent>,
    /// The element has no content at all and lays out no line box: its content size is
    /// zero rather than one empty line.
    no_content: bool,
    /// Line clamp of a line-clamp container: content after this many line boxes does
    /// not count toward the automatic block size (CSS Overflow 4 §line-clamp-containers).
    max_lines: Option<usize>,
}

#[derive(Clone, Debug)]
struct InlineSubtree {
    element: sm::Element,
    inherited: ComputedStyle,
    env: LayoutEnvironment,
    inherited_zoom: f64,
    content_box: bool,
    out_of_flow: Vec<sm::Node>,
    root: Option<Box<BoxNode>>,
    facts: LayoutFacts,
    width_basis: f64,
}

/// How the block containing block outside an atomic inline box treats a
/// percentage height on that atomic box's root. `Auto` is a proven CSS outcome,
/// not a missing proof: CSS2 §10.5 computes the percentage to `auto` when the
/// containing block's height depends on content.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AtomicOuterHeightBasis {
    Auto,
    Definite(f64),
    Unproven,
}

#[derive(Clone, Debug)]
struct InlineItem {
    id: String,
    tag: Option<String>,
    unresolved: Vec<String>,
    atomic: bool,
    /// Atomic inline ancestor whose line box contains this item. Nested replaced elements are
    /// laid out inside that ancestor rather than becoming separately breakable parent-line objects.
    container: Option<usize>,
    display: String,
    position: Option<String>,
    horizontal_start: f64,
    horizontal_end: f64,
    vertical_start: f64,
    vertical_end: f64,
    vertical_extras: f64,
    content_box: bool,
    margin_left: f64,
    margin_right: f64,
    margin_top: f64,
    margin_bottom: f64,
    vertical_align: Option<String>,
    effective_zoom: f64,
    intrinsic: Option<(f64, f64)>,
    replaced: Option<ReplacedInline>,
    border_box_width: Option<f64>,
    border_box_height: Option<f64>,
    /// Definite content-box height an in-flow direct child resolves a percentage height
    /// against (CSS2 §10.5), when this atomic box's own height is proven before layout.
    percent_height_basis: Option<f64>,
    /// Rounded (ascent, descent) of the first available font at this box's used size
    /// (CSS2 §10.6.1): the vertical metrics a non-replaced inline box's content area is
    /// built from. `None` when the measurer cannot prove them; the rectangle then stays
    /// unproven through the item's unresolved evidence.
    content_area: Option<(f64, f64)>,
    /// Whether this box is a single-line horizontal flex container whose items sit at the
    /// cross-start edge (`align-items` normal, stretch or start; CSS Flexbox 1 §8.3).
    cross_start_items: bool,
    /// Border-box height resolved from a percentage `calc()` against the containing atomic
    /// box, and whether the box sits at that container's cross-start edge. Item bounds use
    /// it instead of the item's text line height.
    resolved_percent_height: Option<(f64, bool)>,
    inline_content_ascent: f64,
    inline_content_descent: f64,
    inline_content_line_height: f64,
    subtree: Option<InlineSubtree>,
    style: TextStyle,
}

/// Used size of an inline-level replaced element (CSS 2.1 §10.3.2, §10.6.2). Percentages of
/// the containing block width stay symbolic until line layout knows that width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ReplacedInline {
    width: f64,
    height: f64,
    ratio: Option<f64>,
    height_auto: bool,
    percent_width: Option<f64>,
    percent_max_width: Option<f64>,
    border_box: bool,
    horizontal_extras: f64,
    vertical_extras: f64,
    vertical_offset: f64,
    /// An axis can carry the measure fallback while still being unproven. These
    /// flags distinguish that fallback evidence from a concrete intrinsic size.
    width_axis_unproven: bool,
    /// `vertical-align: baseline`: the bottom margin edge sits on the baseline, and the
    /// parent's strut (ascent, descent) stays in the line box.
    strut: Option<(f64, f64)>,
}

// CSS Text 3 §4.1.2. Keep the interval separate from the advance:
// the latter depends on the line origin, even across styled spans.
#[derive(Clone, Copy, Debug)]
struct TabStop {
    interval: f64,
    half_ch: f64,
}

impl TabStop {
    fn resolve(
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
            Some(length @ sm::StyleValue::Length { .. }) => {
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
        Some(Self { interval, half_ch })
    }

    fn advance(self, x: f64) -> f64 {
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
struct InlineChar {
    tab: Option<std::sync::Arc<TabStop>>,
    ch: char,
    break_all: bool,
    item: Option<usize>,
    node_id: Option<String>,
    list_marker: bool,
    style: TextStyle,
}

#[derive(Clone, Debug)]
struct InlineSegment {
    item: Option<usize>,
    node_id: Option<String>,
    list_marker: bool,
    text: String,
    width: f64,
    height: f64,
    ascent: f64,
    layout_ascent: f64,
    layout_descent: f64,
    style: TextStyle,
    break_widths: Vec<f64>,
}

#[derive(Clone, Debug)]
struct InlineToken {
    tab: Option<std::sync::Arc<TabStop>>,
    segments: Vec<InlineSegment>,
    width: f64,
    line_height: f64,
    space: bool,
    preserved_space: bool,
    pretty: bool,
    balance: bool,
    unsupported_word_break: bool,
    hard_break: bool,
    replaced: Option<ReplacedInline>,
}

impl InlineToken {
    fn width_at(&self, x: f64) -> f64 {
        self.tab.as_ref().map_or(self.width, |tab| tab.advance(x))
    }

    fn pre_wrap_space(&self) -> bool {
        self.preserved_space
            && self.space
            && self
                .segments
                .first()
                .is_some_and(|s| s.style.white_space == "pre-wrap")
    }

    fn segment_width(&self, segment: &InlineSegment, entry: &InlineLineEntry) -> f64 {
        if self.tab.is_some() {
            entry.width
        } else {
            segment.width
        }
    }
}

#[derive(Clone)]
struct FlowInlineNode<'n> {
    node: &'n sm::Node,
    inherited: ComputedStyle,
}

enum FlowChild<'n> {
    Inline(FlowInlineNode<'n>),
    Block {
        node: &'n sm::Node,
        inherited: ComputedStyle,
    },
}

#[derive(Clone, Copy, Debug, Default)]
struct StyleOverrideFacts {
    row_gap: bool,
    column_gap: bool,
    border_top_width: bool,
    border_right_width: bool,
    border_bottom_width: bool,
    border_left_width: bool,
}

fn style_override_facts(style: &ComputedStyle) -> StyleOverrideFacts {
    let present = |property| {
        style.values.contains_key(&property) || style.unresolved_values.contains_key(&property)
    };
    StyleOverrideFacts {
        row_gap: present(sm::StyleProperty::RowGap),
        column_gap: present(sm::StyleProperty::ColumnGap),
        border_top_width: present(sm::StyleProperty::BorderTopWidth),
        border_right_width: present(sm::StyleProperty::BorderRightWidth),
        border_bottom_width: present(sm::StyleProperty::BorderBottomWidth),
        border_left_width: present(sm::StyleProperty::BorderLeftWidth),
    }
}

#[derive(Clone, Debug)]
struct Record {
    model_id: String,
    kind: String,
    tag: Option<String>,
    taffy: NodeId,
    parent: Option<NodeId>,
    unresolved: Vec<String>,
    inline_items: Vec<InlineItem>,
    inline_tokens: Vec<InlineToken>,
    list_marker: Option<PreparedListMarker>,
    inline_align: Option<String>,
    inline_vertical_align: Option<String>,
    inline_no_wrap: bool,
    translate_x: Option<sm::Length>,
    translate_y: Option<sm::Length>,
    order: i64,
    unresolved_values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    font_size: f64,
    font: FontUnitMetrics,
    container_strut: InlineStrut,
    effective_zoom: f64,
    positioned: bool,
    position: Option<String>,
    float: Option<String>,
    transformed: bool,
    display: Option<String>,
    break_inside: Option<String>,
    column_span: Option<String>,
    column_count: Option<f64>,
    column_width: Option<f64>,
    column_fill: Option<String>,
    column_gap: Option<f64>,
    width_auto: Option<bool>,
    height_auto: Option<bool>,
    percentage_height_basis: bool,
    border_box: bool,
    overflow_x: Option<String>,
    overflow_y: Option<String>,
    container_type: Option<String>,
    container_type_unknown: bool,
    overrides: StyleOverrideFacts,
    max_lines: Option<usize>,
    block_ellipsis: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ItemContext {
    Flow,
    FlexRow,
    OtherItem,
}

impl ItemContext {
    fn children_of(parent: &Style) -> Self {
        match (parent.display, parent.flex_direction) {
            (Display::Flex, FlexDirection::Row | FlexDirection::RowReverse) => Self::FlexRow,
            (Display::Flex | Display::Grid, _) => Self::OtherItem,
            (Display::Block | Display::FlowRoot | Display::None, _) => Self::Flow,
        }
    }

    // CSS Sizing 3 and Flexbox 1 §4.5. For plain nowrap text the
    // min-content and max-content widths coincide. A non-scrolling row
    // item's automatic minimum is that same width when there is no
    // preferred size, ratio transfer or maximum to clamp it.
    fn resolve_fit_minimum(self, element: &sm::Element, style: &mut ComputedStyle) {
        use sm::StyleProperty as P;
        if self != Self::FlexRow || keyword(&style.values, P::MinWidth) != Some("fit") {
            return;
        }
        let [sm::Node::Text(text)] = element.visual_children() else {
            return;
        };
        if !matches!(
            element.tag.as_str(),
            "button" | "span" | "div" | "p" | "label"
        ) || !matches!(
            keyword(&style.values, P::Display),
            Some("block" | "inline" | "inline-block" | "flex" | "inline-flex")
        ) || keyword(&style.values, P::WhiteSpace) != Some("nowrap")
            || !matches!(
                keyword(&style.values, P::Position),
                None | Some("static" | "relative")
            )
            || style.values.contains_key(&P::AspectRatio)
            || !text.parts.iter().all(|part| {
                matches!(
                    part,
                    sm::Expr::Literal {
                        value: serde_json::Value::String(_)
                    }
                )
            })
            || style
                .unresolved_values
                .keys()
                .copied()
                .any(crate::style::property_affects_geometry)
        {
            return;
        }
        for (property, allowed) in [
            (P::Width, "auto"),
            (P::MaxWidth, "none"),
            (P::OverflowX, "visible"),
            (P::OverflowY, "visible"),
        ] {
            if style.values.contains_key(&property)
                && keyword(&style.values, property) != Some(allowed)
            {
                return;
            }
        }
        style
            .unresolved
            .retain(|entry| entry != crate::style::FIT_MINIMUM);
    }

    // In normal block flow the automatic minimum inline size is zero.
    // Otherwise a solver can transfer min-height through the preferred ratio
    // and widen an explicitly sized block. Keep the ratio for auto heights.
    fn resolve_block_minimum(self, item: &mut Style, display: &str, tag: &str) {
        if self == Self::Flow
            && matches!(display, "block" | "flow-root" | "flex" | "grid")
            && item.aspect_ratio.is_some()
            && !item.size.width.is_auto()
            && item.min_size.width.is_auto()
            && !item.min_size.height.is_auto()
            && !matches!(item.position, Position::Absolute | Position::Fixed)
            && !item.item_is_compressible_replaced
            && !item.item_is_table
            && !replaced_element_tag(tag)
        {
            item.min_size.width = LengthPercentageAuto::length(0.0);
        }
    }

    fn resolve_row_basis(self, item: &mut Style) {
        // During intrinsic sizing, an indefinite row makes a percentage basis
        // fall back to content. For an explicit zero width the preferred
        // contribution is already zero, as is the basis once the row is sized.
        // Keep percentage widths indefinite and let min/max and padding apply.
        if self == Self::FlexRow
            && item.size.width == Dimension::length(0.0)
            && item.flex_basis == Dimension::percent(0.0)
            && !matches!(item.position, Position::Absolute | Position::Fixed)
            && !item.item_is_compressible_replaced
            && item.aspect_ratio.is_none()
        {
            item.flex_basis = Dimension::length(0.0);
        }
    }
}

struct Builder<'a> {
    env: LayoutEnvironment,
    tree: TaffyTree<LeafContext>,
    records: Vec<Record>,
    measurer: &'a mut dyn TextMeasurer,
    table_columns: Option<TableBuildContext>,
    tables: Vec<TableLayoutPlan>,
    table_roles: BTreeMap<u64, TableRole>,
    table_caption_bottom: BTreeSet<u64>,
    child_item_context: ItemContext,
    root_line_height: Option<f64>,
    root_element_seen: bool,
    inline_facts: LayoutFacts,
    boundaries: Vec<containment::Boundary>,
    contained: BTreeSet<String>,
    writing_mode_evidence: BTreeMap<String, WritingModeOrientation>,
    scrollbar_gutter_risks: BTreeMap<String, ScrollbarGutterRisk>,
}

fn keyword(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<&str> {
    match values.get(&property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
        _ => None,
    }
}

fn number(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<f64> {
    match values.get(&property) {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        _ => None,
    }
}

fn positive_zoom(zoom: f64) -> f64 {
    if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    }
}

/// The element's own zoom factor, without any ancestor factor. `zoom` is not
/// inherited; the multiplicative chain is a used-value relation, not inheritance.
fn local_zoom_factor(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> (f64, Option<&'static str>) {
    match values.get(&sm::StyleProperty::Zoom) {
        None => (1.0, None),
        Some(sm::StyleValue::Number { value }) if value.is_finite() && *value >= 0.0 => {
            // CSS Viewport 1 §zoom: zero is not negative, but it has no meaningful
            // magnifier interpretation and is treated as `1` when converted.
            (if *value == 0.0 { 1.0 } else { *value }, None)
        }
        Some(sm::StyleValue::Keyword { value }) if value == "initial" || value == "unset" => {
            (1.0, None)
        }
        Some(sm::StyleValue::Number { .. }) => {
            (1.0, Some("zoom: negative zoom factors are illegal"))
        }
        Some(_) => (1.0, Some("zoom: computed factor is not proven")),
    }
}

/// CSS Viewport 1 §zoom: each element's used zoom is the product of its own
/// factor and every flat-tree ancestor factor. Invalid or unresolved factors keep
/// the initial factor for the approximate box while their evidence stays unproven.
fn apply_element_zoom(style: &mut ComputedStyle, env: LayoutEnvironment) -> LayoutEnvironment {
    let (local, reason) = local_zoom_factor(&style.values);
    if let Some(reason) = reason {
        push_unresolved_once(&mut style.unresolved, reason);
    }
    let mut out = env;
    out.zoom *= local;
    if !out.zoom.is_finite() || out.zoom <= 0.0 {
        push_unresolved_once(
            &mut style.unresolved,
            "zoom: effective factor is not finite",
        );
        out.zoom = 1.0;
    }
    out
}

/// Convert a used length in the element's zoomed coordinate space back to the
/// computed pixel value that produces the same used length when zoom is applied.
fn unzoomed_used_length(px: f64, zoom: f64) -> f64 {
    px / positive_zoom(zoom)
}

#[derive(Clone, Debug)]
enum CalcExpr {
    Value(CalcNumeric),
    Add(Box<CalcExpr>, Box<CalcExpr>),
    Sub(Box<CalcExpr>, Box<CalcExpr>),
    Mul(Box<CalcExpr>, Box<CalcExpr>),
    Div(Box<CalcExpr>, Box<CalcExpr>),
    Min(Vec<CalcExpr>),
    Max(Vec<CalcExpr>),
    Clamp(Box<CalcExpr>, Box<CalcExpr>, Box<CalcExpr>),
}

fn container_query_unit(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
    )
}

/// Pixel length of one unit on the element's inline and block axes. `None` means the
/// nearest-container evidence is uncertain; the small-viewport fallback is already resolved.
#[derive(Clone, Copy, Debug)]
struct ContainerUnitBases {
    inline: Option<f64>,
    block: Option<f64>,
}

impl ContainerUnitBases {
    fn unit(self, unit: sm::LengthUnit) -> Option<f64> {
        match unit {
            // The source model's writing-mode vocabulary is horizontal in both directions.
            // Width is therefore the inline axis and height the block axis for every mode it
            // can represent; vertical writing modes stay outside the proven subset.
            sm::LengthUnit::Cqw | sm::LengthUnit::Cqi => self.inline,
            sm::LengthUnit::Cqh | sm::LengthUnit::Cqb => self.block,
            sm::LengthUnit::Cqmin => Some(self.inline?.min(self.block?)),
            sm::LengthUnit::Cqmax => Some(self.inline?.max(self.block?)),
            _ => None,
        }
    }
}

/// Linear length terms in a CSS calculation. Viewport, font and absolute lengths are folded
/// into `px`; percentages and each container-query unit stay symbolic until their bases are known.
#[derive(Clone, Copy, Debug, Default)]
struct CalcLengthParts {
    px: f64,
    percent: f64,
    cqw: f64,
    cqh: f64,
    cqi: f64,
    cqb: f64,
    cqmin: f64,
    cqmax: f64,
}

impl CalcLengthParts {
    fn add(self, right: Self, sign: f64) -> Self {
        Self {
            px: self.px + sign * right.px,
            percent: self.percent + sign * right.percent,
            cqw: self.cqw + sign * right.cqw,
            cqh: self.cqh + sign * right.cqh,
            cqi: self.cqi + sign * right.cqi,
            cqb: self.cqb + sign * right.cqb,
            cqmin: self.cqmin + sign * right.cqmin,
            cqmax: self.cqmax + sign * right.cqmax,
        }
    }

    fn scale(self, factor: f64) -> Self {
        Self {
            px: self.px * factor,
            percent: self.percent * factor,
            cqw: self.cqw * factor,
            cqh: self.cqh * factor,
            cqi: self.cqi * factor,
            cqb: self.cqb * factor,
            cqmin: self.cqmin * factor,
            cqmax: self.cqmax * factor,
        }
    }

    fn containerless(self) -> bool {
        self.cqw == 0.0
            && self.cqh == 0.0
            && self.cqi == 0.0
            && self.cqb == 0.0
            && self.cqmin == 0.0
            && self.cqmax == 0.0
    }

    fn finite(self) -> bool {
        self.px.is_finite()
            && self.percent.is_finite()
            && self.cqw.is_finite()
            && self.cqh.is_finite()
            && self.cqi.is_finite()
            && self.cqb.is_finite()
            && self.cqmin.is_finite()
            && self.cqmax.is_finite()
    }

    fn container_coefficient(self, unit: sm::LengthUnit) -> f64 {
        match unit {
            sm::LengthUnit::Cqw => self.cqw,
            sm::LengthUnit::Cqh => self.cqh,
            sm::LengthUnit::Cqi => self.cqi,
            sm::LengthUnit::Cqb => self.cqb,
            sm::LengthUnit::Cqmin => self.cqmin,
            sm::LengthUnit::Cqmax => self.cqmax,
            _ => 0.0,
        }
    }

    fn container_px(self, bases: ContainerUnitBases) -> Option<f64> {
        let mut out = 0.0;
        for unit in [
            sm::LengthUnit::Cqw,
            sm::LengthUnit::Cqh,
            sm::LengthUnit::Cqi,
            sm::LengthUnit::Cqb,
            sm::LengthUnit::Cqmin,
            sm::LengthUnit::Cqmax,
        ] {
            let coefficient = self.container_coefficient(unit);
            if coefficient != 0.0 {
                out += coefficient * bases.unit(unit)?;
            }
        }
        out.is_finite().then_some(out)
    }

    fn total_px(self, percent_basis: f64, bases: Option<ContainerUnitBases>) -> Option<f64> {
        let container = if self.containerless() {
            0.0
        } else {
            self.container_px(bases?)?
        };
        let total = self.px + self.percent * percent_basis / 100.0 + container;
        total.is_finite().then_some(total)
    }
}

#[derive(Clone, Copy, Debug)]
enum CalcNumeric {
    Length(CalcLengthParts),
    Number(f64),
}

impl CalcNumeric {
    fn length(self) -> Option<CalcLengthParts> {
        match self {
            Self::Length(parts) => Some(parts),
            Self::Number(_) => None,
        }
    }
}

struct CalcParser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    env: LayoutEnvironment,
    font_size: f64,
}

impl<'a> CalcParser<'a> {
    fn new(text: &'a str, env: LayoutEnvironment, font_size: f64) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            env,
            font_size,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_sum(&mut self) -> Option<CalcExpr> {
        let mut left = self.parse_product()?;
        loop {
            let save = self.pos;
            let Some(op) = self.peek() else { break };
            if op != b'+' && op != b'-' {
                break;
            }
            self.pos += 1;
            let Some(right) = self.parse_product() else {
                self.pos = save;
                break;
            };
            left = if op == b'+' {
                CalcExpr::Add(Box::new(left), Box::new(right))
            } else {
                CalcExpr::Sub(Box::new(left), Box::new(right))
            };
        }
        Some(left)
    }

    fn parse_product(&mut self) -> Option<CalcExpr> {
        let mut left = self.parse_primary()?;
        loop {
            let save = self.pos;
            let Some(op) = self.peek() else { break };
            if op != b'*' && op != b'/' {
                break;
            }
            self.pos += 1;
            let Some(right) = self.parse_primary() else {
                self.pos = save;
                break;
            };
            left = if op == b'*' {
                CalcExpr::Mul(Box::new(left), Box::new(right))
            } else {
                CalcExpr::Div(Box::new(left), Box::new(right))
            };
        }
        Some(left)
    }

    fn parse_primary(&mut self) -> Option<CalcExpr> {
        self.skip_ws();
        if self.take(b'(') {
            let inner = self.parse_sum()?;
            if !self.take(b')') {
                return None;
            }
            return Some(inner);
        }
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            let negative = self.peek() == Some(b'-');
            self.pos += 1;
            let inner = self.parse_primary()?;
            return Some(if negative {
                CalcExpr::Mul(
                    Box::new(CalcExpr::Value(CalcNumeric::Number(-1.0))),
                    Box::new(inner),
                )
            } else {
                inner
            });
        }
        if self
            .bytes
            .get(self.pos)
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        {
            let start = self.pos;
            while self
                .bytes
                .get(self.pos)
                .is_some_and(|byte| byte.is_ascii_alphabetic())
            {
                self.pos += 1;
            }
            let name = self.text[start..self.pos].to_ascii_lowercase();
            if !self.take(b'(') {
                return None;
            }
            let mut args = Vec::new();
            loop {
                args.push(self.parse_sum()?);
                self.skip_ws();
                if self.take(b')') {
                    break;
                }
                if !self.take(b',') {
                    return None;
                }
            }
            return match name.as_str() {
                "calc" if args.len() == 1 => args.into_iter().next(),
                "min" if !args.is_empty() => Some(CalcExpr::Min(args)),
                "max" if !args.is_empty() => Some(CalcExpr::Max(args)),
                "clamp" if args.len() == 3 => {
                    let mut args = args.into_iter();
                    Some(CalcExpr::Clamp(
                        Box::new(args.next()?),
                        Box::new(args.next()?),
                        Box::new(args.next()?),
                    ))
                }
                _ => None,
            };
        }
        self.parse_number()
    }

    fn parse_number(&mut self) -> Option<CalcExpr> {
        self.skip_ws();
        let start = self.pos;
        if matches!(self.bytes.get(self.pos), Some(b'+') | Some(b'-')) {
            self.pos += 1;
        }
        let mut digits = false;
        while self
            .bytes
            .get(self.pos)
            .is_some_and(|byte| byte.is_ascii_digit())
        {
            digits = true;
            self.pos += 1;
        }
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            while self
                .bytes
                .get(self.pos)
                .is_some_and(|byte| byte.is_ascii_digit())
            {
                digits = true;
                self.pos += 1;
            }
        }
        if !digits {
            self.pos = start;
            return None;
        }
        if matches!(self.bytes.get(self.pos), Some(b'e') | Some(b'E')) {
            let exponent = self.pos;
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let exponent_digits = self.pos;
            while self
                .bytes
                .get(self.pos)
                .is_some_and(|byte| byte.is_ascii_digit())
            {
                self.pos += 1;
            }
            if self.pos == exponent_digits {
                self.pos = exponent;
            }
        }
        let number: f64 = self.text[start..self.pos].parse().ok()?;
        let unit_start = self.pos;
        while self
            .bytes
            .get(self.pos)
            .is_some_and(|byte| byte.is_ascii_alphabetic())
        {
            self.pos += 1;
        }
        let mut unit = self.text[unit_start..self.pos].to_ascii_lowercase();
        if self.bytes.get(self.pos) == Some(&b'%') {
            self.pos += 1;
            unit.push('%');
        }
        let numeric = if unit.is_empty() {
            CalcNumeric::Number(number)
        } else if unit == "%" {
            CalcNumeric::Length(CalcLengthParts {
                percent: number,
                ..Default::default()
            })
        } else {
            let length_unit = match unit.as_str() {
                "px" => Some(sm::LengthUnit::Px),
                "dp" => Some(sm::LengthUnit::Dp),
                "sp" => Some(sm::LengthUnit::Sp),
                "rem" => Some(sm::LengthUnit::Rem),
                "em" => Some(sm::LengthUnit::Em),
                "rlh" => Some(sm::LengthUnit::Rlh),
                "cap" => Some(sm::LengthUnit::Cap),
                "ch" => Some(sm::LengthUnit::Ch),
                "ex" => Some(sm::LengthUnit::Ex),
                "ic" => Some(sm::LengthUnit::Ic),
                "lh" => Some(sm::LengthUnit::Lh),
                "pt" => Some(sm::LengthUnit::Pt),
                "vw" => Some(sm::LengthUnit::Vw),
                "svw" => Some(sm::LengthUnit::Svw),
                "lvw" => Some(sm::LengthUnit::Lvw),
                "dvw" => Some(sm::LengthUnit::Dvw),
                "vh" => Some(sm::LengthUnit::Vh),
                "svh" => Some(sm::LengthUnit::Svh),
                "lvh" => Some(sm::LengthUnit::Lvh),
                "dvh" => Some(sm::LengthUnit::Dvh),
                "vmin" => Some(sm::LengthUnit::Vmin),
                "vmax" => Some(sm::LengthUnit::Vmax),
                "cqw" => Some(sm::LengthUnit::Cqw),
                "cqh" => Some(sm::LengthUnit::Cqh),
                "cqi" => Some(sm::LengthUnit::Cqi),
                "cqb" => Some(sm::LengthUnit::Cqb),
                "cqmin" => Some(sm::LengthUnit::Cqmin),
                "cqmax" => Some(sm::LengthUnit::Cqmax),
                _ => None,
            }?;
            let length = sm::Length {
                value: number,
                unit: length_unit,
            };
            if container_query_unit(length.unit) {
                let mut parts = CalcLengthParts::default();
                match length.unit {
                    sm::LengthUnit::Cqw => parts.cqw = number,
                    sm::LengthUnit::Cqh => parts.cqh = number,
                    sm::LengthUnit::Cqi => parts.cqi = number,
                    sm::LengthUnit::Cqb => parts.cqb = number,
                    sm::LengthUnit::Cqmin => parts.cqmin = number,
                    sm::LengthUnit::Cqmax => parts.cqmax = number,
                    _ => {}
                }
                CalcNumeric::Length(parts)
            } else {
                CalcNumeric::Length(CalcLengthParts {
                    px: value_length_px(
                        &sm::StyleValue::Length {
                            value: length.value,
                            unit: length.unit,
                        },
                        self.env,
                        self.font_size,
                        0.0,
                    )?,
                    ..Default::default()
                })
            }
        };
        Some(CalcExpr::Value(numeric))
    }

    fn finish(mut self) -> Option<CalcExpr> {
        let expr = self.parse_sum()?;
        self.skip_ws();
        (self.pos == self.bytes.len()).then_some(expr)
    }
}

fn eval_calc(
    expr: &CalcExpr,
    percent_basis: f64,
    container_bases: Option<ContainerUnitBases>,
) -> Option<CalcNumeric> {
    match expr {
        CalcExpr::Value(value) => Some(*value),
        CalcExpr::Add(left, right) | CalcExpr::Sub(left, right) => {
            let left = eval_calc(left, percent_basis, container_bases)?;
            let right = eval_calc(right, percent_basis, container_bases)?;
            let sign = if matches!(expr, CalcExpr::Add(..)) {
                1.0
            } else {
                -1.0
            };
            match (left, right) {
                (CalcNumeric::Length(left), CalcNumeric::Length(right)) => {
                    Some(CalcNumeric::Length(left.add(right, sign)))
                }
                (CalcNumeric::Number(left), CalcNumeric::Number(right)) => {
                    Some(CalcNumeric::Number(left + sign * right))
                }
                _ => None,
            }
        }
        CalcExpr::Mul(left, right) => {
            let left = eval_calc(left, percent_basis, container_bases)?;
            let right = eval_calc(right, percent_basis, container_bases)?;
            match (left, right) {
                (CalcNumeric::Length(parts), CalcNumeric::Number(factor))
                | (CalcNumeric::Number(factor), CalcNumeric::Length(parts)) => {
                    Some(CalcNumeric::Length(parts.scale(factor)))
                }
                (CalcNumeric::Number(left), CalcNumeric::Number(right)) => {
                    Some(CalcNumeric::Number(left * right))
                }
                _ => None,
            }
        }
        CalcExpr::Div(left, right) => {
            let left = eval_calc(left, percent_basis, container_bases)?;
            let CalcNumeric::Number(divisor) = eval_calc(right, percent_basis, container_bases)?
            else {
                return None;
            };
            if divisor == 0.0 {
                return None;
            }
            match left {
                CalcNumeric::Length(parts) => Some(CalcNumeric::Length(parts.scale(1.0 / divisor))),
                CalcNumeric::Number(value) => Some(CalcNumeric::Number(value / divisor)),
            }
        }
        CalcExpr::Min(args) | CalcExpr::Max(args) => {
            let mut best: Option<(CalcNumeric, f64)> = None;
            for arg in args {
                let value = eval_calc(arg, percent_basis, container_bases)?;
                let parts = value.length()?;
                let total = parts.total_px(percent_basis, container_bases)?;
                best = Some(match best {
                    None => (value, total),
                    Some((best_value, best_total)) => {
                        let replace = if matches!(expr, CalcExpr::Min(_)) {
                            total < best_total
                        } else {
                            total > best_total
                        };
                        if replace {
                            (value, total)
                        } else {
                            (best_value, best_total)
                        }
                    }
                });
            }
            best.map(|(value, _)| value)
        }
        CalcExpr::Clamp(min, preferred, max) => {
            let min = eval_calc(min, percent_basis, container_bases)?;
            let preferred = eval_calc(preferred, percent_basis, container_bases)?;
            let max = eval_calc(max, percent_basis, container_bases)?;
            let min_total = min.length()?.total_px(percent_basis, container_bases)?;
            let preferred_total = preferred
                .length()?
                .total_px(percent_basis, container_bases)?;
            let max_total = max.length()?.total_px(percent_basis, container_bases)?;
            if preferred_total <= min_total {
                Some(min)
            } else if preferred_total >= max_total {
                Some(max)
            } else {
                Some(preferred)
            }
        }
    }
}

fn calc_operators_have_required_whitespace(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'+' && *byte != b'-' {
            continue;
        }
        let previous = bytes[..index]
            .iter()
            .rev()
            .copied()
            .find(|byte| !byte.is_ascii_whitespace());
        let next = bytes[index + 1..]
            .iter()
            .copied()
            .find(|byte| !byte.is_ascii_whitespace());
        let exponent_sign = index > 0 && matches!(bytes[index - 1], b'e' | b'E');
        let unary = exponent_sign
            || matches!(
                previous,
                None | Some(b'(') | Some(b',') | Some(b'+') | Some(b'-') | Some(b'*') | Some(b'/')
            );
        if !unary
            && previous
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'%' || byte == b')')
            && !(index > 0 && bytes[index - 1].is_ascii_whitespace())
        {
            return false;
        }
        if !unary
            && previous
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'%' || byte == b')')
            && !next
                .is_some_and(|_| index + 1 < bytes.len() && bytes[index + 1].is_ascii_whitespace())
        {
            return false;
        }
    }
    true
}

fn parse_calc_length_calc(
    text: &str,
    env: LayoutEnvironment,
    font_size: f64,
    percent_basis: f64,
    container_bases: Option<ContainerUnitBases>,
) -> Option<CalcLengthParts> {
    let trimmed = text.trim();
    if !calc_operators_have_required_whitespace(trimmed) {
        return None;
    }
    if trimmed.len() < 6
        || !trimmed
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("calc("))
    {
        return None;
    }
    if !trimmed.ends_with(')') {
        return None;
    }
    let inner = &trimmed[5..trimmed.len() - 1];
    let expr = CalcParser::new(inner, env, font_size).finish()?;
    let value = eval_calc(&expr, percent_basis, container_bases)?;
    let parts = value.length()?;
    parts.finite().then_some(parts)
}

fn parse_calc_length_parts(
    text: &str,
    env: LayoutEnvironment,
    font_size: f64,
    percent_basis: f64,
) -> Option<(f64, f64)> {
    let parts = parse_calc_length_calc(text, env, font_size, percent_basis, None)?;
    if !parts.containerless() {
        return None;
    }
    Some((parts.px, parts.percent))
}

fn parse_calc_length(
    text: &str,
    env: LayoutEnvironment,
    font_size: f64,
    percent_basis: f64,
) -> Option<f64> {
    let (px, percent) = parse_calc_length_parts(text, env, font_size, percent_basis)?;
    let resolved = px + percent * percent_basis / 100.0;
    resolved.is_finite().then_some(resolved)
}

fn calc_declaration_value_text(text: &str) -> &str {
    let mut value = text.trim().trim_end_matches(';').trim();
    if let Some((property, rest)) = value.split_once(':')
        && !property.trim().is_empty()
        && property
            .trim()
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        value = rest.trim();
    }
    value
        .strip_suffix("!important")
        .map(str::trim)
        .unwrap_or(value)
}

fn unresolved_calc_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Unresolved { text, .. } => {
            let text = calc_declaration_value_text(text);
            (text.len() >= 6
                && text
                    .get(..5)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("calc(")))
            .then_some(text)
        }
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().and_then(unresolved_calc_text)
        }
        _ => None,
    }
}

fn length(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentage> {
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentage::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentage::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentage::length(px as f32)),
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length(env, font_size, Some(v))),
        _ => None,
    }
}

fn length_auto(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentageAuto> {
    if matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "auto") {
        return Some(LengthPercentageAuto::auto());
    }
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentageAuto::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentageAuto::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentageAuto::length(px as f32)),
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length_auto(env, font_size, Some(v))),
        _ => None,
    }
}

fn dimension(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<Dimension> {
    match value {
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(Dimension::auto()),
        Some(sm::StyleValue::Keyword { value }) if value == "fill" => Some(Dimension::percent(1.0)),
        Some(sm::StyleValue::Keyword { value }) if value == "fit" => Some(Dimension::fit_content()),
        // CSS Sizing 3 §4.1: intrinsic size constraints map onto the layout
        // engine's min/max-content dimensions (taffy measures content natively).
        Some(sm::StyleValue::Keyword { value }) if value == "max-content" => {
            Some(Dimension::max_content())
        }
        Some(sm::StyleValue::Keyword { value }) if value == "min-content" => {
            Some(Dimension::min_content())
        }
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(Dimension::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(Dimension::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => {
            value_length_px(value?, env, font_size, 0.0).map(|px| Dimension::length(px as f32))
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| dimension(env, font_size, Some(v))),
        _ => None,
    }
}

fn align_items(value: Option<&str>) -> Option<AlignItems> {
    Some(match value? {
        "start" => AlignItems::START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::END,
        "stretch" => AlignItems::STRETCH,
        "baseline" => AlignItems::BASELINE,
        _ => return None,
    })
}
fn align_self_value(value: Option<&str>) -> Option<AlignSelf> {
    align_items(value)
}
fn align_content_value(value: Option<&str>) -> Option<AlignContent> {
    Some(match value? {
        "start" => AlignContent::START,
        "center" => AlignContent::CENTER,
        "end" => AlignContent::END,
        "stretch" => AlignContent::STRETCH,
        "baseline" => AlignContent::START,
        "spaceBetween" => AlignContent::SPACE_BETWEEN,
        "spaceAround" => AlignContent::SPACE_AROUND,
        "spaceEvenly" => AlignContent::SPACE_EVENLY,
        _ => return None,
    })
}
fn justify_content_value(value: Option<&str>) -> Option<JustifyContent> {
    align_content_value(value)
}

fn font_size_state_of(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    inherited_size: f64,
) -> (f64, f64) {
    if let Some(evidence) = style.font_size_evidence {
        return (evidence.specified_px, evidence.computed_px);
    }
    let px = style
        .values
        .get(&sm::StyleProperty::FontSize)
        .and_then(|value| value_length_px(value, env.without_zoom(), inherited_size, 0.0))
        .unwrap_or(inherited_size)
        .max(0.1);
    (px, px)
}

fn specified_font_size_of(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    inherited_size: f64,
) -> f64 {
    font_size_state_of(style, env, inherited_size).0
}

// A non-breaking space is a glyph within a word, including at a run
// boundary. It cannot be collapsed or turned into a soft wrap opportunity.
fn wrapping_space(ch: char) -> bool {
    ch.is_whitespace() && !matches!(ch, '\u{00a0}' | '\u{202f}' | '\u{2007}')
}

fn collapse_white_space(text: &str, white_space: &str) -> String {
    match white_space {
        "pre" | "pre-wrap" => text.to_owned(),
        "pre-line" => {
            let mut out = String::new();
            let mut pending_space = false;
            for ch in text.chars() {
                if ch == '\n' || ch == '\r' {
                    out.push(ch);
                    pending_space = false;
                } else if wrapping_space(ch) {
                    pending_space = !out.is_empty();
                } else {
                    if pending_space {
                        out.push(' ');
                        pending_space = false;
                    }
                    out.push(ch);
                }
            }
            out
        }
        _ => text
            .split(wrapping_space)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn collapse_leaf_white_space(text: &str, white_space: &str, preserve_boundary: bool) -> String {
    let collapsed = collapse_white_space(text, white_space);
    if !preserve_boundary || matches!(white_space, "pre" | "pre-wrap" | "pre-line") {
        return collapsed;
    }
    let mut out = collapsed;
    let literal_space_boundaries = !text.chars().any(|ch| matches!(ch, '\n' | '\r' | '\t'));
    if literal_space_boundaries && text.starts_with(' ') && !out.starts_with(' ') {
        out.insert(0, ' ');
    }
    if literal_space_boundaries && text.ends_with(' ') && !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn text_style(style: &ComputedStyle, env: LayoutEnvironment) -> TextStyle {
    let inherited = env.root_font_size;
    let (specified_size, computed_size) = font_size_state_of(style, env, inherited);
    let zoom = if env.zoom.is_finite() && env.zoom > 0.0 {
        env.zoom
    } else {
        1.0
    };
    let size = computed_size * zoom;
    let line_height = match style.values.get(&sm::StyleProperty::LineHeight) {
        Some(sm::StyleValue::Number { value }) => Some(value * size),
        other => other.and_then(|value| value_length_px(value, env, specified_size, size)),
    };
    let family = match style.values.get(&sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) => value.clone(),
        _ => "sans-serif".to_owned(),
    };
    let weight = number(&style.values, sm::StyleProperty::FontWeight).unwrap_or(400.0);
    let italic = keyword(&style.values, sm::StyleProperty::FontStyle) == Some("italic");
    let letter_spacing = style
        .values
        .get(&sm::StyleProperty::LetterSpacing)
        .and_then(|value| value_length_px(value, env, specified_size, 0.0))
        .unwrap_or(0.0);
    let white_space = keyword(&style.values, sm::StyleProperty::WhiteSpace)
        .unwrap_or("normal")
        .to_owned();
    // CSS Text 3 §5.2: the deprecated `word-break: break-word` has the same effect as
    // `word-break: normal` with `overflow-wrap: anywhere`, whatever overflow-wrap says.
    let overflow_wrap =
        if keyword(&style.values, sm::StyleProperty::WordBreak) == Some("break-word") {
            "anywhere"
        } else {
            keyword(&style.values, sm::StyleProperty::OverflowWrap).unwrap_or("normal")
        }
        .to_owned();
    TextStyle {
        font: TextFont {
            family,
            size,
            weight,
            italic,
            letter_spacing,
            variant_numeric: None,
        },
        line_height,
        white_space,
        overflow_wrap,
    }
}

/// Resolve a single text run from an already cascaded element ancestry.
/// This uses the same inherited font metrics as ordinary box layout.
pub fn resolved_text_style(
    ancestors: &[&sm::Element],
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> TextStyle {
    let mut env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        root_font_size: input.root_font_size.unwrap_or(16.0),
        font_scale: input.font_scale.unwrap_or(1.0),
        zoom: input.zoom.unwrap_or(1.0),
        dark: input.color_scheme.as_deref() == Some("dark"),
        font: FontUnitMetrics::default(),
    };
    let mut parent = ComputedStyle::default();
    let mut root_line_height = None;
    for (index, element) in ancestors.iter().enumerate() {
        let mut style = compute_style(&element.style, &parent, env);
        let element_env = apply_element_zoom(&mut style, env);
        let (next, line_height) = font_environment(
            &mut style,
            &parent,
            element_env,
            measurer,
            root_line_height,
            index == 0,
        );
        if index == 0 {
            root_line_height = line_height;
        }
        env = next;
        parent = style;
    }
    text_style(&parent, env)
}

fn font_environment(
    style: &mut ComputedStyle,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
    root_line_height: Option<f64>,
    is_root: bool,
) -> (LayoutEnvironment, Option<f64>) {
    // Font-relative units in `font-size` are relative to the parent's unzoomed
    // computed font. Zoom is applied once when a used text style or used length is
    // produced, never baked into the inherited computed size.
    let unit_env = env.without_zoom();
    let parent_text = text_style(inherited, unit_env);
    let parent_metrics = measurer.font_metrics(&parent_text);
    let parent_line_height = parent_text
        .line_height
        .or(parent_metrics.normal_line_height);
    let mut parent_env = unit_env;
    parent_env.font =
        FontUnitMetrics::from_font_metrics(parent_metrics, parent_line_height, root_line_height);

    let parent_specified_size = specified_font_size_of(inherited, env, env.root_font_size);
    let own_font_state = if let Some(evidence) = style.font_size_evidence {
        Some((evidence.specified_px, evidence.computed_px))
    } else {
        style
            .values
            .get(&sm::StyleProperty::FontSize)
            .cloned()
            .and_then(|value| {
                value_length_px(
                    &value,
                    parent_env,
                    parent_specified_size,
                    parent_specified_size,
                )
            })
            .map(|px| (px, px))
    };
    if let Some((specified, computed)) = own_font_state {
        // Computed font sizes are absolute lengths. Freezing the winning value here both
        // prevents font-relative units from being reinterpreted against the element's own
        // metrics later and keeps inheritance from applying `em` a second time. The dual
        // state remains beside the value: descendants use `specified` for font-relative
        // resolution even when the environment raises `computed`.
        style.values.insert(
            sm::StyleProperty::FontSize,
            sm::StyleValue::Length {
                value: computed,
                unit: sm::LengthUnit::Px,
            },
        );
        if style.font_size_evidence.is_none() {
            style.font_size_evidence = Some(sm::FontSizeEvidence {
                specified_px: specified,
                computed_px: computed,
                absolutely_sized: false,
            });
        }
    }
    let size_probe = text_style(style, parent_env);
    let mut metrics_style = size_probe.clone();
    metrics_style.line_height = None;
    let own_metrics = measurer.font_metrics(&metrics_style);

    // Resolve line-height against the element's own font. `lh` itself is circular in
    // the line-height property, so it stays unknown in this probe.
    let mut line_env = unit_env;
    line_env.font = FontUnitMetrics::from_font_metrics(own_metrics, None, root_line_height);
    if let Some(value) = style.values.get(&sm::StyleProperty::LineHeight).cloned()
        && !matches!(value, sm::StyleValue::Number { .. })
        && !matches!(value, sm::StyleValue::Keyword { .. })
        && let Some(px) = value_length_px(
            &value,
            line_env,
            specified_font_size_of(style, line_env, size_probe.font.size),
            size_probe.font.size,
        )
    {
        // Length line-heights compute to absolute lengths; number line-heights stay
        // numbers so descendants inherit the factor rather than the parent's pixels.
        style.values.insert(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Length {
                value: px,
                unit: sm::LengthUnit::Px,
            },
        );
    }
    let line_probe = text_style(style, line_env);
    let line_height = line_probe.line_height.or(own_metrics.normal_line_height);
    if line_probe.line_height.is_none()
        && own_metrics.normal_line_height.is_none()
        && let Some(reason) = measurer.normal_line_height_unknown_reason(&metrics_style)
    {
        let message = format!("lineHeight: {reason}");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
    let resolved_root_line_height = if is_root {
        line_height.or(root_line_height)
    } else {
        root_line_height
    };

    let mut out = env;
    out.font =
        FontUnitMetrics::from_font_metrics(own_metrics, line_height, resolved_root_line_height);
    (out, line_height)
}

fn length_metric_unknown(length: &sm::Length, font: FontUnitMetrics) -> bool {
    if !font_relative_unit(length.unit) {
        return false;
    }
    match length.unit {
        sm::LengthUnit::Ch => font.ch.is_none(),
        sm::LengthUnit::Ex => font.ex.is_none(),
        sm::LengthUnit::Cap => font.cap.is_none(),
        sm::LengthUnit::Ic => font.ic.is_none(),
        sm::LengthUnit::Lh => font.lh.is_none(),
        sm::LengthUnit::Rlh => font.rlh.is_none(),
        sm::LengthUnit::Vw
        | sm::LengthUnit::Vh
        | sm::LengthUnit::Svw
        | sm::LengthUnit::Svh
        | sm::LengthUnit::Lvw
        | sm::LengthUnit::Lvh
        | sm::LengthUnit::Dvw
        | sm::LengthUnit::Dvh
        | sm::LengthUnit::Vmin
        | sm::LengthUnit::Vmax
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Px
        | sm::LengthUnit::Rem
        | sm::LengthUnit::Em
        | sm::LengthUnit::Percent
        | sm::LengthUnit::Pt
        | sm::LengthUnit::Dp
        | sm::LengthUnit::Sp => false,
    }
}

fn track_has_unknown_font_metric(track: &sm::GridTrack, font: FontUnitMetrics) -> bool {
    match track {
        sm::GridTrack::Length(length) => length_metric_unknown(length, font),
        sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => false,
        sm::GridTrack::MinMax(track) => {
            track_has_unknown_font_metric(&track.min, font)
                || track_has_unknown_font_metric(&track.max, font)
        }
    }
}

fn value_has_unknown_font_metric(value: &sm::StyleValue, font: FontUnitMetrics) -> bool {
    match value {
        sm::StyleValue::Length { value, unit } => length_metric_unknown(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            font,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length_metric_unknown(min, font)
                || length_metric_unknown(preferred, font)
                || length_metric_unknown(max, font)
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(|value| value_has_unknown_font_metric(value, font)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .is_some_and(|value| value_has_unknown_font_metric(value, font)),
        sm::StyleValue::Tracks { tracks } => tracks
            .iter()
            .any(|track| track_has_unknown_font_metric(track, font)),
        sm::StyleValue::Transforms { operations } => {
            operations.iter().any(|operation| match operation {
                sm::TransformOperation::Translate(translate) => {
                    length_metric_unknown(&translate.translate.x, font)
                        || length_metric_unknown(&translate.translate.y, font)
                }
                sm::TransformOperation::Scale(_) | sm::TransformOperation::Rotate(_) => false,
            })
        }
        sm::StyleValue::ClipShape { clips } => clips
            .iter()
            .any(|clip| clip_has_unknown_font_metric(clip, font)),
        sm::StyleValue::Position { x, y } => [x, y].into_iter().any(|axis| {
            axis.offset
                .as_ref()
                .is_some_and(|offset| length_metric_unknown(offset, font))
        }),
        sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Number { .. } => false,
    }
}

fn clip_length_metric_unknown(length: &sm::Length, font: FontUnitMetrics) -> bool {
    length_metric_unknown(length, font)
}

fn clip_center_has_unknown_font_metric(
    center: &sm::ClipShapeCenter,
    font: FontUnitMetrics,
) -> bool {
    [&center.x, &center.y].into_iter().any(|axis| {
        axis.offset
            .as_ref()
            .is_some_and(|offset| clip_length_metric_unknown(offset, font))
    })
}

fn clip_corners_has_unknown_font_metric(
    corners: &sm::ClipShapeCorners,
    font: FontUnitMetrics,
) -> bool {
    [
        &corners.top_left,
        &corners.top_right,
        &corners.bottom_right,
        &corners.bottom_left,
    ]
    .into_iter()
    .any(|corner| {
        clip_length_metric_unknown(&corner.x, font) || clip_length_metric_unknown(&corner.y, font)
    })
}

fn clip_radius_has_unknown_font_metric(
    radius: &sm::ClipShapeRadius,
    font: FontUnitMetrics,
) -> bool {
    match radius {
        sm::ClipShapeRadius::Length(length) => clip_length_metric_unknown(length, font),
        sm::ClipShapeRadius::Extent(_) => false,
    }
}

fn clip_has_unknown_font_metric(clip: &sm::ClipShapeClip, font: FontUnitMetrics) -> bool {
    match &clip.shape {
        sm::ClipShape::Inset(inset) => {
            [
                &inset.inset.top,
                &inset.inset.right,
                &inset.inset.bottom,
                &inset.inset.left,
            ]
            .into_iter()
            .any(|length| clip_length_metric_unknown(length, font))
                || inset.inset.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Xywh(xywh) => {
            [
                &xywh.xywh.x,
                &xywh.xywh.y,
                &xywh.xywh.width,
                &xywh.xywh.height,
            ]
            .into_iter()
            .any(|length| clip_length_metric_unknown(length, font))
                || xywh.xywh.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Rect(rect) => {
            [
                &rect.rect.top,
                &rect.rect.right,
                &rect.rect.bottom,
                &rect.rect.left,
            ]
            .into_iter()
            .any(|edge| {
                matches!(edge, sm::ClipShapeRectEdge::Length(length) if clip_length_metric_unknown(length, font))
            })
                || rect.rect.round.as_ref().is_some_and(|round| {
                    clip_corners_has_unknown_font_metric(round, font)
                })
        }
        sm::ClipShape::Circle(circle) => {
            circle
                .circle
                .radius
                .as_ref()
                .is_some_and(|radius| clip_radius_has_unknown_font_metric(radius, font))
                || circle.circle.center.as_ref().is_some_and(|center| {
                    clip_center_has_unknown_font_metric(center, font)
                })
        }
        sm::ClipShape::Ellipse(ellipse) => {
            [&ellipse.ellipse.radius_x, &ellipse.ellipse.radius_y]
                .into_iter()
                .flatten()
                .any(|radius| clip_radius_has_unknown_font_metric(radius, font))
                || ellipse.ellipse.center.as_ref().is_some_and(|center| {
                    clip_center_has_unknown_font_metric(center, font)
                })
        }
        sm::ClipShape::Polygon(polygon) => {
            polygon
                .polygon
                .points
                .iter()
                .any(|point| {
                    clip_length_metric_unknown(&point.x, font)
                        || clip_length_metric_unknown(&point.y, font)
                })
                || polygon
                    .polygon
                    .round
                    .as_ref()
                    .is_some_and(|round| clip_length_metric_unknown(round, font))
        }
        sm::ClipShape::Box(_) => false,
    }
}

fn unknown_unit_name(value: &sm::StyleValue, font: FontUnitMetrics) -> Option<&'static str> {
    fn length_unit(length: &sm::Length, font: FontUnitMetrics) -> Option<&'static str> {
        if !length_metric_unknown(length, font) {
            return None;
        }
        Some(match length.unit {
            sm::LengthUnit::Ch => "ch",
            sm::LengthUnit::Ex => "ex",
            sm::LengthUnit::Cap => "cap",
            sm::LengthUnit::Ic => "ic",
            sm::LengthUnit::Lh => "lh",
            sm::LengthUnit::Rlh => "rlh",
            sm::LengthUnit::Vw
            | sm::LengthUnit::Vh
            | sm::LengthUnit::Svw
            | sm::LengthUnit::Svh
            | sm::LengthUnit::Lvw
            | sm::LengthUnit::Lvh
            | sm::LengthUnit::Dvw
            | sm::LengthUnit::Dvh
            | sm::LengthUnit::Vmin
            | sm::LengthUnit::Vmax
            | sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
            | sm::LengthUnit::Px
            | sm::LengthUnit::Rem
            | sm::LengthUnit::Em
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Pt
            | sm::LengthUnit::Dp
            | sm::LengthUnit::Sp => return None,
        })
    }
    match value {
        sm::StyleValue::Length { value, unit } => length_unit(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            font,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => length_unit(min, font)
            .or_else(|| length_unit(preferred, font))
            .or_else(|| length_unit(max, font)),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| unknown_unit_name(value, font)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(|value| unknown_unit_name(value, font)),
        sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::Position { .. } => {
            // Compound values are rejected as a whole; the exact unit is useful but not
            // essential evidence, so use the generic font-relative label here.
            value_has_unknown_font_metric(value, font).then_some("font-relative")
        }
        sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Number { .. } => None,
    }
}

fn mark_unknown_font_metrics(style: &mut ComputedStyle, font: FontUnitMetrics) {
    let unknown = style
        .values
        .iter()
        .filter(|(_, value)| value_has_unknown_font_metric(value, font))
        .map(|(property, _)| *property)
        .collect::<Vec<_>>();
    for property in unknown {
        let Some(value) = style.values.remove(&property) else {
            continue;
        };
        let name = serde_json::to_string(&property)
            .unwrap_or_else(|_| "style".to_owned())
            .trim_matches('"')
            .to_owned();
        let unit = unknown_unit_name(&value, font).unwrap_or("font-relative");
        style.unresolved_values.insert(property, value);
        let message = format!("{name}: font metric {unit} is unknown");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
}

const CONTAINER_QUERY_LENGTH_REASON: &str =
    "container query length requires query-container layout";

fn container_layout_property(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MinWidth
            | P::MaxWidth
            | P::MinHeight
            | P::MaxHeight
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::PaddingTop
            | P::PaddingBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Gap
            | P::RowGap
            | P::ColumnGap
            | P::FlexBasis
            | P::ColumnWidth
            | P::TextIndent
            | P::BorderWidth
            | P::BorderTopWidth
            | P::BorderRightWidth
            | P::BorderBottomWidth
            | P::BorderLeftWidth
            | P::GridTemplateColumns
            | P::GridTemplateRows
            | P::GridAutoColumns
            | P::GridAutoRows
    )
}

fn length_has_container_query(length: &sm::Length) -> bool {
    container_query_unit(length.unit)
}

fn grid_track_container_property(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows
    )
}

fn track_has_container_query(track: &sm::GridTrack) -> bool {
    match track {
        sm::GridTrack::Length(length) => length_has_container_query(length),
        sm::GridTrack::MinMax(track) => {
            track_has_container_query(&track.min) || track_has_container_query(&track.max)
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::Keyword(_) => false,
    }
}

fn value_has_container_query(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { value, unit } => length_has_container_query(&sm::Length {
            value: *value,
            unit: *unit,
        }),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length_has_container_query(min)
                || length_has_container_query(preferred)
                || length_has_container_query(max)
        }
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().is_some_and(value_has_container_query)
        }
        sm::StyleValue::Unresolved {
            text, refinement, ..
        } => {
            text_contains_container_unit(text)
                || refinement.as_deref().is_some_and(value_has_container_query)
        }
        sm::StyleValue::Tracks { tracks } => tracks.iter().any(track_has_container_query),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::Position { .. } => false,
    }
}

/// Container-query lengths are layout-dependent even when their cascade winner is exact.
/// Remove them from the first solver pass just like unknown font metrics, keeping the typed
/// value as evidence for the container resolution pass below.
fn mark_container_query_lengths(style: &mut ComputedStyle) {
    let pending = style
        .values
        .iter()
        .filter(|(property, value)| {
            container_layout_property(**property) && value_has_container_query(value)
        })
        .map(|(property, _)| *property)
        .collect::<Vec<_>>();
    for property in pending {
        let Some(value) = style.values.remove(&property) else {
            continue;
        };
        let name = serde_json::to_string(&property)
            .unwrap_or_else(|_| "style".to_owned())
            .trim_matches('"')
            .to_owned();
        style.unresolved_values.insert(property, value);
        let message = format!("{name}: {CONTAINER_QUERY_LENGTH_REASON}");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
}

#[derive(Clone, Debug)]
struct PreparedListMarker {
    owner_id: String,
    outside: bool,
    text: String,
    style: TextStyle,
    width: f64,
    margin_start: f64,
    margin_end: f64,
    line_height: f64,
    line_ascent: f64,
    line_descent: f64,
    content_ascent: f64,
    content_descent: f64,
    symbol: Option<ListMarkerSymbol>,
}

fn marker_style_keyword(value: &sm::StyleValue, property: &str) -> Result<String, String> {
    match value {
        sm::StyleValue::Keyword { value } => Ok(value.clone()),
        sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
        _ => Err(format!("marker {property} is not a proven keyword")),
    }
}

fn marker_style_px(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    property: &str,
) -> Result<f64, String> {
    match value {
        sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
        value => value_length_px(value, env, font_size, 0.0)
            .filter(|px| px.is_finite())
            .ok_or_else(|| format!("marker {property} is not a proven absolute length")),
    }
}

fn list_marker_text_style(
    font: &sm::ListMarkerFontResolved,
    env: LayoutEnvironment,
) -> Result<TextStyle, String> {
    let size = marker_style_px(&font.size, env, env.root_font_size, "font-size")?.max(0.1);
    let weight = match &font.weight {
        sm::StyleValue::Number { value } if value.is_finite() => *value,
        sm::StyleValue::Keyword { value } if value == "normal" => 400.0,
        sm::StyleValue::Keyword { value } if value == "bold" => 700.0,
        sm::StyleValue::Unresolved { reason, .. } => return Err(reason.clone()),
        _ => return Err("marker font-weight is not a proven numeric weight".to_owned()),
    };
    let letter_spacing = match &font.letter_spacing {
        sm::StyleValue::Keyword { value } if value == "normal" => 0.0,
        value => marker_style_px(value, env, size, "letter-spacing")?,
    };
    let line_height = match &font.line_height {
        sm::StyleValue::Keyword { value } if value == "normal" => None,
        sm::StyleValue::Number { value } if value.is_finite() => Some(value * size),
        value => Some(marker_style_px(value, env, size, "line-height")?),
    };
    let variant_numeric = marker_style_keyword(&font.variant_numeric, "font-variant-numeric")?;
    if !matches!(variant_numeric.as_str(), "normal" | "tabular-nums") {
        return Err(format!(
            "marker font-variant-numeric {variant_numeric:?} is unsupported"
        ));
    }
    Ok(TextStyle {
        font: TextFont {
            family: marker_style_keyword(&font.family, "font-family")?,
            size,
            weight,
            italic: marker_style_keyword(&font.style, "font-style")? == "italic",
            letter_spacing,
            // Absent means the platform default. The UA ::marker value is explicit so
            // a measurer can distinguish proven tabular figures from an assumption.
            variant_numeric: (variant_numeric == "tabular-nums").then_some(variant_numeric.clone()),
        },
        line_height,
        white_space: marker_style_keyword(&font.white_space, "white-space")?,
        overflow_wrap: "normal".to_owned(),
    })
}

fn transformed_marker_text(text: &str, transform: &str) -> Result<String, String> {
    Ok(match transform {
        "none" => text.to_owned(),
        "uppercase" => text.chars().flat_map(char::to_uppercase).collect(),
        "lowercase" => text.chars().flat_map(char::to_lowercase).collect(),
        other => {
            return Err(format!(
                "marker text-transform {other:?} is not modeled for marker layout"
            ));
        }
    })
}

/// Vertical metrics of the first available font as line layout consumes them. Platform
/// font metrics are independently rounded like the reference engine's integer metrics;
/// shaped-run fallback values are already layout contributions and are not rounded a
/// second time.
fn first_font_layout_metrics(
    measurer: &mut dyn TextMeasurer,
    style: &TextStyle,
    fallback: (f64, f64),
) -> (f64, f64) {
    measurer
        .first_available_font_metrics(style)
        .map(|(ascent, descent)| (ascent.round(), descent.round()))
        .unwrap_or(fallback)
}

fn list_marker_geometry_entry(element: &sm::Element, reason: &str) -> String {
    let property =
        element
            .marker
            .as_deref()
            .map_or("listStyleType", |marker| match marker.content {
                sm::ListMarkerContent::Image { .. } => "listStyleImage",
                _ => "listStyleType",
            });
    format!("{property}: list marker geometry: {reason}")
}

/// Resolve a modeled marker into a measured atomic text run. Layout uses this run as
/// first-line input, then moves its fragments into a generated `list-marker` box.
fn prepare_list_marker(
    element: &sm::Element,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Result<Option<PreparedListMarker>, String> {
    let Some(marker) = element.marker.as_deref() else {
        return Ok(None);
    };
    let outside = match &marker.position {
        sm::ListMarkerPosition::Outside => true,
        sm::ListMarkerPosition::Inside => false,
        sm::ListMarkerPosition::Unresolved { reason } => return Err(reason.clone()),
    };
    let (text, counter_style) = match &marker.content {
        sm::ListMarkerContent::None => return Ok(None),
        sm::ListMarkerContent::Text {
            text,
            counter_style,
        } => (text.clone(), counter_style.clone()),
        sm::ListMarkerContent::Image { .. } => {
            return Err("list marker image geometry is not modeled".to_owned());
        }
        sm::ListMarkerContent::Unresolved { reason } => return Err(reason.clone()),
    };
    let sm::ListMarkerFont::Resolved(font) = &marker.font else {
        let sm::ListMarkerFont::Unresolved { reason } = &marker.font else {
            unreachable!()
        };
        return Err(reason.clone());
    };
    let transform = marker_style_keyword(&font.text_transform, "text-transform")?;
    let text = transformed_marker_text(&text, &transform)?;
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().any(|ch| matches!(ch, '\n' | '\r')) {
        return Err("list marker forced line breaks are not modeled".to_owned());
    }
    let text_style = list_marker_text_style(font, env)?;
    if !matches!(text_style.white_space.as_str(), "pre" | "nowrap") {
        return Err(format!(
            "list marker white-space {:?} fragmentation is not modeled",
            text_style.white_space
        ));
    }
    let natural_style = TextStyle {
        line_height: None,
        ..text_style.clone()
    };
    let measured = measurer.measure(&text, &natural_style, None);
    let mut width = measured.width;
    let (shaped_ascent, shaped_descent) = measurer
        .shaped_font_metrics(&text, &natural_style)
        .unwrap_or((
            measured.ascent,
            (measured.height - measured.ascent).max(0.0),
        ));
    let (content_ascent, content_descent) =
        first_font_layout_metrics(measurer, &natural_style, (shaped_ascent, shaped_descent));
    let normal_line_height = measurer
        .font_metrics(&natural_style)
        .normal_line_height
        .unwrap_or(measured.height);
    let line_height = text_style
        .line_height
        .unwrap_or(normal_line_height)
        .max(text_style.font.size);
    let (line_ascent, line_descent) =
        inline_leading_metrics(content_ascent, content_descent, line_height);

    // Counter Styles 3 lets the UA render the three symbolic predefined styles with a
    // UA-chosen image or font. The modeled symbolic shape advances in thirds of the
    // first-font ascent with a small padding, rather than exposing the counter character
    // and suffix as ordinary element-font text advances. The integer progression is the
    // same fixed-point progression used by the reference engine: the shape itself is
    // half of two-thirds of the ascent (rounded up), with one pixel of padding on each
    // inline side.
    let mut symbol = None;
    let mut symbolic_offset = 0.0;
    let zoom = positive_zoom(env.zoom);
    if let Some(kind) = counter_style
        .as_deref()
        .filter(|kind| matches!(*kind, "disc" | "circle" | "square"))
    {
        let ascent = content_ascent.max(0.0) as i64;
        let offset = ascent * 2 / 3;
        let shape_size = (offset + 1) / 2;
        symbolic_offset = offset as f64;
        width = shape_size as f64 + 2.0 * zoom;
        symbol = Some(ListMarkerSymbol {
            kind: kind.to_owned(),
            x: zoom,
            y: (3 * (ascent - offset) / 2) as f64,
            width: shape_size as f64,
            height: shape_size as f64,
        });
    }
    let (margin_start, margin_end) = if symbol.is_some() {
        if outside {
            (
                -symbolic_offset - 8.0 * zoom,
                symbolic_offset + 8.0 * zoom - width,
            )
        } else {
            (-zoom, text_style.font.size)
        }
    } else if outside {
        (-width, 0.0)
    } else {
        (0.0, 0.0)
    };
    if !width.is_finite() || width < 0.0 {
        return Err("list marker width is not finite".to_owned());
    }
    if !content_ascent.is_finite()
        || !content_descent.is_finite()
        || !line_ascent.is_finite()
        || !line_descent.is_finite()
        || content_ascent < 0.0
        || content_descent < 0.0
        || line_ascent < 0.0
        || line_descent < 0.0
    {
        return Err("list marker font metrics are not finite".to_owned());
    }
    Ok(Some(PreparedListMarker {
        owner_id: element.id.clone(),
        outside,
        text,
        style: text_style,
        width,
        margin_start,
        margin_end,
        line_height,
        line_ascent,
        line_descent,
        content_ascent,
        content_descent,
        symbol,
    }))
}

/// One atomic line contribution for a marker. The UA rule's default `pre` white-space
/// makes the short generated run unbreakable, so a single token is the same inline
/// content the marker box would contribute; outside positioning then zeroes only its
/// horizontal advance while keeping its font metrics in the first line.
fn list_marker_token(marker: &PreparedListMarker, measurer: &mut dyn TextMeasurer) -> InlineToken {
    let chars: Vec<InlineChar> = marker
        .text
        .chars()
        .map(|ch| InlineChar {
            tab: None,
            ch,
            break_all: false,
            item: None,
            node_id: Some(marker.owner_id.clone()),
            list_marker: true,
            style: marker.style.clone(),
        })
        .collect();
    let mut token = measured_token(&[], &chars, measurer, false);
    for segment in &mut token.segments {
        segment.width = if marker.outside { 0.0 } else { marker.width };
        segment.height = marker.line_height;
        segment.ascent = marker.content_ascent;
        segment.layout_ascent = marker.line_ascent;
        segment.layout_descent = marker.line_descent;
        segment.break_widths.clear();
    }
    token.width = if marker.outside {
        0.0
    } else {
        (marker.margin_start + marker.width + marker.margin_end).max(0.0)
    };
    token.line_height = marker.line_height;
    token
}

fn effective_line_height(style: &TextStyle) -> f64 {
    style
        .line_height
        .unwrap_or(style.font.size * 1.2)
        .max(style.font.size)
}

fn container_fallback_line_height(style: &TextStyle, normal_line_height: Option<f64>) -> f64 {
    if let Some(explicit) = style.line_height {
        return explicit.max(style.font.size);
    }
    normal_line_height.unwrap_or_else(|| effective_line_height(style))
}

fn inherited_only(style: &ComputedStyle) -> ComputedStyle {
    ComputedStyle {
        values: style
            .values
            .iter()
            .filter(|(property, _)| {
                crate::style::inherited(**property) || **property == sm::StyleProperty::Display
            })
            .map(|(property, value)| (*property, value.clone()))
            .collect(),
        font_size_evidence: style.font_size_evidence,
        unresolved: style.unresolved.clone(),
        unresolved_values: BTreeMap::new(),
    }
}

fn literal_expr(expr: &sm::Expr) -> Option<String> {
    if let sm::Expr::Literal { value } = expr {
        match value {
            serde_json::Value::String(text) => Some(text.clone()),
            serde_json::Value::Number(number) => Some(number.to_string()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    } else {
        None
    }
}

fn node_text(node: &sm::Node) -> String {
    let mut out = String::new();
    if let sm::Node::Text(text) = node {
        for part in &text.parts {
            if let Some(part) = literal_expr(part) {
                out.push_str(&part);
            }
        }
    }
    out
}

fn subtree_text(nodes: &[sm::Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            sm::Node::Text(_) => out.push_str(&node_text(node)),
            sm::Node::Element(element) => out.push_str(&subtree_text(element.visual_children())),
            sm::Node::Fragment(fragment) => out.push_str(&subtree_text(&fragment.children)),
            _ => {}
        }
    }
    out
}

fn select_options<'n>(nodes: &'n [sm::Node], out: &mut Vec<&'n sm::Element>) {
    for node in nodes {
        match node {
            sm::Node::Element(element) if element.tag.eq_ignore_ascii_case("option") => {
                out.push(element);
            }
            sm::Node::Element(element) if element.tag.eq_ignore_ascii_case("optgroup") => {
                select_options(element.visual_children(), out);
            }
            sm::Node::Fragment(fragment) => select_options(&fragment.children, out),
            _ => {}
        }
    }
}

fn select_measure_text(
    element: &sm::Element,
    style: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> String {
    let mut options = Vec::new();
    select_options(element.visual_children(), &mut options);
    let mut widest = String::new();
    let mut widest_width = 0.0;
    for option in options {
        let text = subtree_text(&option.children);
        let width = measurer.measure(&text, style, None).width;
        if width >= widest_width {
            widest_width = width;
            widest = text;
        }
    }
    widest
}

fn is_inline_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "br"
            | "cite"
            | "code"
            | "data"
            | "dfn"
            | "em"
            | "i"
            | "kbd"
            | "mark"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "u"
            | "var"
            | "wbr"
    )
}

/// Default display used when no declaration supplies it.
pub fn default_display(tag: &str) -> &'static str {
    if is_inline_tag(tag) || matches!(tag, "circle" | "path" | "text") {
        "inline"
    } else if matches!(
        tag,
        "input" | "select" | "textarea" | "button" | "img" | "svg"
    ) {
        "inline-block"
    } else {
        "block"
    }
}

fn number_prop(element: &sm::Element, name: &str) -> Option<f64> {
    element
        .props
        .get(name)
        .and_then(literal_expr)
        .and_then(|value| value.parse::<f64>().ok())
}

fn replaced_intrinsic(element: &sm::Element) -> Option<(f64, f64)> {
    match element.tag.as_str() {
        "input" | "select" | "textarea" => Some((0.0, 0.0)),
        "video" => Some((0.0, 0.0)),
        "canvas" => {
            let dimension = |name: &str, fallback: f64| match element.props.get(name) {
                None => Some(fallback),
                Some(expr) => {
                    let raw = literal_expr(expr)?;
                    match html_non_negative_integer(&raw) {
                        HtmlNonNegativeInteger::Value(value)
                            if value <= MAX_PROVEN_CANVAS_DIMENSION =>
                        {
                            Some(value)
                        }
                        HtmlNonNegativeInteger::Value(_) | HtmlNonNegativeInteger::TooLarge => None,
                        HtmlNonNegativeInteger::Invalid => Some(fallback),
                    }
                }
            };
            Some((dimension("width", 300.0)?, dimension("height", 150.0)?))
        }
        "img" => {
            let width =
                number_prop(element, "width").or_else(|| number_prop(element, "intrinsicWidth"));
            let height =
                number_prop(element, "height").or_else(|| number_prop(element, "intrinsicHeight"));
            match (width, height) {
                (Some(width), Some(height)) if width > 0.0 && height > 0.0 => Some((width, height)),
                _ => None,
            }
        }
        "svg" => svg_default_object_size(element),
        _ => None,
    }
}

/// HTML reflects canvas dimensions as `unsigned long`; reflection uses the inclusive
/// range 0..=2^31-1. Larger attribute integers are syntactically valid, but finite
/// canvas implementations do not prove that they use the mathematical value as the
/// bitmap dimension, so layout keeps that natural dimension unknown.
const MAX_PROVEN_CANVAS_DIMENSION: f64 = 2_147_483_647.0;

/// The result of the HTML non-negative-integer microsyntax parser. `TooLarge` is a
/// syntactically valid integer outside the range this finite layout representation
/// can hold exactly; it must not fall back to an element-specific default because
/// the attribute was not a parse error.
#[derive(Debug, PartialEq)]
enum HtmlNonNegativeInteger {
    Value(f64),
    Invalid,
    TooLarge,
}

/// Rules for parsing non-negative integers
/// (<https://html.spec.whatwg.org/multipage/common-microsyntaxes.html#rules-for-parsing-non-negative-integers>).
fn html_non_negative_integer(text: &str) -> HtmlNonNegativeInteger {
    let text = text.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let (negative, text) = if let Some(rest) = text.strip_prefix('-') {
        (true, rest)
    } else {
        (false, text.strip_prefix('+').unwrap_or(text))
    };
    let digits = text.len()
        - text
            .trim_start_matches(|ch: char| ch.is_ascii_digit())
            .len();
    if digits == 0 {
        return HtmlNonNegativeInteger::Invalid;
    }
    // Stop before the integer leaves the exactly representable positive integer
    // range of f64. Do not keep multiplying into a rounded or infinite value.
    const MAX_EXACT_INTEGER: f64 = 9_007_199_254_740_991.0;
    let mut value = 0.0f64;
    let mut too_large = false;
    for byte in text.bytes().take(digits) {
        if too_large {
            continue;
        }
        let next = value * 10.0 + f64::from(byte - b'0');
        if next > MAX_EXACT_INTEGER {
            too_large = true;
        } else {
            value = next;
        }
    }
    if negative {
        return if value == 0.0 && !too_large {
            HtmlNonNegativeInteger::Value(0.0)
        } else {
            HtmlNonNegativeInteger::Invalid
        };
    }
    if too_large {
        HtmlNonNegativeInteger::TooLarge
    } else {
        HtmlNonNegativeInteger::Value(value)
    }
}

/// HTML input element types whose rendering is the text entry widget of
/// HTML Standard 15.5.6. The missing/invalid type default is the Text state.
fn text_entry_input(element: &sm::Element) -> bool {
    let Some(type_expr) = element.props.get("type") else {
        return true;
    };
    let Some(raw) = literal_expr(type_expr) else {
        return false;
    };
    !matches!(
        raw.to_ascii_lowercase().as_str(),
        "hidden"
            | "date"
            | "month"
            | "week"
            | "time"
            | "datetime-local"
            | "number"
            | "range"
            | "color"
            | "checkbox"
            | "radio"
            | "file"
            | "submit"
            | "image"
            | "reset"
            | "button"
    )
}

fn text_entry_control(element: &sm::Element) -> bool {
    match element.tag.as_str() {
        "input" => text_entry_input(element),
        "textarea" => true,
        _ => false,
    }
}

fn native_text_control_appearance(style: &ComputedStyle) -> bool {
    matches!(
        keyword(&style.values, sm::StyleProperty::Appearance),
        Some("auto" | "textfield")
    )
}

fn simple_unmodeled_keyword(text: &str) -> Option<String> {
    let value = text
        .split_once(':')
        .map(|(_, value)| value)
        .unwrap_or(text)
        .trim()
        .trim_end_matches(';')
        .trim();
    let mut value = value.to_ascii_lowercase();
    if value.ends_with("!important") {
        value.truncate(value.len() - "!important".len());
        value = value.trim_end().to_owned();
    }
    (!value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    .then_some(value)
}

fn field_sizing_content(element: &sm::Element, style: &ComputedStyle) -> bool {
    if keyword(&style.values, sm::StyleProperty::FieldSizing) == Some("content") {
        return true;
    }
    let mut legacy = element
        .unmodeled_style
        .iter()
        .filter(|style| style.css_property == "field-sizing");
    let Some(first) = legacy.next() else {
        return false;
    };
    legacy.next().is_none() && simple_unmodeled_keyword(&first.text).as_deref() == Some("content")
}

fn control_fixed_size_applies(element: &sm::Element, style: &ComputedStyle) -> bool {
    (native_text_control_appearance(style)
        || style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Appearance))
        && !field_sizing_content(element, style)
}

/// Reason a native text control's intrinsic inline size is not proven.
pub const CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN: &str = "control-average-char-width-unproven";

/// Per-axis intrinsic content-box size evidence of a native text entry control.
/// The width rule needs an average character width whose browser behavior is
/// not explained by the archived font data, so that axis is always unproven.
/// The height axis uses the measurer's normal line height as it is; archived
/// font correctness for that metric is tracked separately.
#[derive(Clone, Debug, PartialEq)]
struct ControlIntrinsic {
    width: Result<f64, String>,
    height: Result<f64, String>,
}

impl ControlIntrinsic {
    fn unproven(reason: &str) -> Self {
        Self {
            width: Err(reason.to_owned()),
            height: Err(reason.to_owned()),
        }
    }
}

/// HTML Standard 15.5.6 and 15.5.17 control sizing, split by axis. Only the
/// block axis is proven here: inputs are one line at a line-height no smaller
/// than normal, and textareas are their rows count times their line height.
/// Overlay scrollbars in the reference environment are zero-width and zero-height.
fn form_control_intrinsic_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> ControlIntrinsic {
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::Appearance)
    {
        return ControlIntrinsic::unproven("appearance is not proven");
    }
    // CSS UI 4 initializes appearance to none; only the native text-field
    // appearance uses the host control's intrinsic size rule.
    if !matches!(
        keyword(&style.values, sm::StyleProperty::Appearance),
        Some("auto" | "textfield")
    ) {
        return ControlIntrinsic::unproven("control does not use its native appearance");
    }
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::FieldSizing)
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.css_property == "field-sizing")
    {
        return ControlIntrinsic::unproven("field-sizing is not proven");
    }
    match keyword(&style.values, sm::StyleProperty::FieldSizing) {
        None | Some("fixed") => {}
        Some("content") => {
            return ControlIntrinsic::unproven(
                "field-sizing: content sizes the control from its text",
            );
        }
        Some(_) => return ControlIntrinsic::unproven("field-sizing is not proven"),
    }
    let line_height_unproven = style
        .unresolved_values
        .contains_key(&sm::StyleProperty::LineHeight);
    let text = text_style(style, env);
    let metrics = measurer.font_metrics(&text);
    let specified_line_height = text.line_height.filter(|height| height.is_finite());
    let normal_line_height = metrics
        .normal_line_height
        .filter(|height| height.is_finite() && *height > 0.0);
    let height = if element.tag == "input" {
        if line_height_unproven {
            Err("line-height is not a proven length".to_owned())
        } else {
            match normal_line_height {
                Some(normal) => Ok(specified_line_height.map_or(normal, |line| line.max(normal))),
                None => Err("normal line height of the control text is unknown".to_owned()),
            }
        }
    } else {
        let rows = match element.props.get("rows") {
            None => Some(2.0),
            Some(expr) => {
                literal_expr(expr).and_then(|raw| match html_non_negative_integer(&raw) {
                    HtmlNonNegativeInteger::Value(rows) if rows > 0.0 => Some(rows),
                    HtmlNonNegativeInteger::Value(_) | HtmlNonNegativeInteger::Invalid => Some(2.0),
                    HtmlNonNegativeInteger::TooLarge => None,
                })
            }
        };
        match rows {
            None => Err("textarea rows count is not proven".to_owned()),
            Some(_) if line_height_unproven => Err("line-height is not a proven length".to_owned()),
            Some(rows) => match specified_line_height.or(normal_line_height) {
                Some(line) => {
                    let height = rows * line;
                    if height.is_finite() {
                        Ok(height.max(0.0))
                    } else {
                        Err("textarea rows height is not finite".to_owned())
                    }
                }
                None => Err("normal line height of the control text is unknown".to_owned()),
            },
        }
    };
    ControlIntrinsic {
        width: Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned()),
        height,
    }
}

fn grid_track_length(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<LengthPercentage> {
    if length.unit == sm::LengthUnit::Percent {
        Some(LengthPercentage::percent((length.value / 100.0) as f32))
    } else {
        value_length_px(
            &sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            },
            env,
            font_size,
            0.0,
        )
        .map(|px| LengthPercentage::length(px as f32))
    }
}

fn min_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MinTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MinTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MinTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MinTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::MinMax(_) => return None,
    })
}

fn max_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MaxTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Fraction(fraction) => MaxTrackSizingFunction::from_fr(fraction.fr),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MaxTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MaxTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MaxTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::MinMax(_) => return None,
    })
}

fn grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<TrackSizingFunction> {
    Some(match track {
        sm::GridTrack::MinMax(minmax_track) => minmax(
            min_grid_track(&minmax_track.min, env, font_size)?,
            max_grid_track(&minmax_track.max, env, font_size)?,
        ),
        sm::GridTrack::Fraction(fraction) => flex(fraction.fr),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => TrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            TrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            TrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
    })
}

fn grid_tracks<T: From<TrackSizingFunction>>(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<T>> {
    let sm::StyleValue::Tracks { tracks } = value? else {
        return None;
    };
    tracks
        .iter()
        .map(|track| grid_track(track, env, font_size).map(T::from))
        .collect()
}

fn auto_fit_grid_tracks(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<taffy::GridTemplateComponent<String>>> {
    match value? {
        sm::StyleValue::Keyword { value } if value == "single" => Some(vec![flex(1.0)]),
        sm::StyleValue::Length { value, unit } => {
            let minimum = if *unit == sm::LengthUnit::Percent {
                LengthPercentage::percent((*value / 100.0) as f32)
            } else {
                LengthPercentage::length(value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )? as f32)
            };
            Some(vec![repeat(
                RepetitionCount::AutoFit,
                vec![minmax(minimum.into(), MaxTrackSizingFunction::from_fr(1.0))],
            )])
        }
        sm::StyleValue::Token { resolved, .. } => {
            auto_fit_grid_tracks(resolved.as_deref(), env, font_size)
        }
        _ => None,
    }
}

fn grid_placement_value(value: Option<f64>) -> GridPlacement {
    value
        .filter(|line_number| *line_number != 0.0 && line_number.is_finite())
        .map(|line_number| line(line_number.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16))
        .unwrap_or(GridPlacement::Auto)
}

fn grid_item_placement(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    start: sm::StyleProperty,
    end: sm::StyleProperty,
    span_property: sm::StyleProperty,
) -> Line<GridPlacement> {
    let span_value = number(values, span_property)
        .filter(|span| *span > 0.0 && span.is_finite())
        .map(|span| span.round().clamp(1.0, u16::MAX as f64) as u16);
    let start_line = number(values, start);
    let end_line = number(values, end);
    let start_side_span = span_value.is_some() && end_line.is_some() && start_line.is_none();
    let end_side_span =
        span_value.is_some() && !start_side_span && !(start_line.is_some() && end_line.is_some());
    Line {
        start: if start_side_span {
            span(span_value.unwrap_or(1))
        } else {
            grid_placement_value(start_line)
        },
        end: if start_side_span {
            grid_placement_value(end_line)
        } else if end_side_span {
            span(span_value.unwrap_or(1))
        } else {
            grid_placement_value(end_line)
        },
    }
}

fn physical_float_side(style: &ComputedStyle) -> Option<String> {
    let value = keyword(&style.values, sm::StyleProperty::Float)?;
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    match value {
        "left" => Some("left".to_owned()),
        "right" => Some("right".to_owned()),
        "inline-start" => Some(if rtl { "right" } else { "left" }.to_owned()),
        "inline-end" => Some(if rtl { "left" } else { "right" }.to_owned()),
        _ => None,
    }
}

fn taffy_style(style: &ComputedStyle, env: LayoutEnvironment, tag: &str, leaf: bool) -> Style {
    let mut out = Style {
        box_sizing: if keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box") {
            BoxSizing::BorderBox
        } else {
            BoxSizing::ContentBox
        },
        direction: if keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl") {
            Direction::Rtl
        } else {
            Direction::Ltr
        },
        ..Default::default()
    };
    out.text_align = match keyword(&style.values, sm::StyleProperty::TextAlign) {
        Some("-webkit-left") => taffy::TextAlign::LegacyLeft,
        Some("-webkit-center") => taffy::TextAlign::LegacyCenter,
        Some("-webkit-right") => taffy::TextAlign::LegacyRight,
        _ => taffy::TextAlign::Auto,
    };
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let explicit_display = keyword(&style.values, sm::StyleProperty::Display);
    let display = explicit_display.unwrap_or_else(|| default_display(tag));
    let direction = keyword(&style.values, sm::StyleProperty::Direction);
    if direction == Some("overlay") {
        out.display = Display::Grid;
    } else if let Some(flex_direction) = direction.and_then(|value| match value {
        "row" => Some(FlexDirection::Row),
        "column" => Some(FlexDirection::Column),
        "row-reverse" => Some(FlexDirection::RowReverse),
        "column-reverse" => Some(FlexDirection::ColumnReverse),
        _ => None,
    }) {
        out.display = match explicit_display {
            None => Display::Flex,
            Some("none" | "contents" | "table-column" | "table-column-group") => Display::None,
            Some("flex" | "inline-flex") => Display::Flex,
            Some("grid" | "inline-grid" | "table-row") => Display::Grid,
            Some(_) => Display::Block,
        };
        if out.display == Display::Flex {
            out.flex_direction = flex_direction;
        }
    } else {
        out.display = match display {
            "none" | "contents" | "table-column" | "table-column-group" => Display::None,
            "flex" | "inline-flex" => Display::Flex,
            "grid" | "inline-grid" | "table-row" => Display::Grid,
            _ => Display::Block,
        };
    }
    if out.display == Display::Flex
        && keyword(&style.values, sm::StyleProperty::Direction).is_none()
    {
        out.flex_direction = FlexDirection::Row;
    }
    if out.display == Display::Grid {
        let implicit_grid = matches!(display, "grid" | "inline-grid")
            && [
                sm::StyleProperty::GridAutoFlow,
                sm::StyleProperty::GridAutoColumns,
                sm::StyleProperty::GridAutoRows,
            ]
            .iter()
            .any(|property| {
                style.values.contains_key(property)
                    || style.unresolved_values.contains_key(property)
            });
        if implicit_grid {
            if keyword(&style.values, sm::StyleProperty::GridAutoFlow) == Some("column") {
                out.grid_auto_flow = GridAutoFlow::Column;
            }
            if let Some(columns) = grid_tracks(
                style.values.get(&sm::StyleProperty::GridAutoColumns),
                env,
                font_size,
            ) {
                out.grid_auto_columns = columns;
            }
            if let Some(rows) = grid_tracks(
                style.values.get(&sm::StyleProperty::GridAutoRows),
                env,
                font_size,
            ) {
                out.grid_auto_rows = rows;
            }
        }
        if let Some(columns) = grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateColumns),
            env,
            font_size,
        )
        .or_else(|| {
            auto_fit_grid_tracks(
                style.values.get(&sm::StyleProperty::GridColumnMinimum),
                env,
                font_size,
            )
        }) {
            out.grid_template_columns = columns;
        } else if !implicit_grid && out.grid_template_columns.is_empty() {
            // Keep the legacy single-column approximation only when no auto properties
            // were supplied. A synthetic explicit column would skip the first auto size.
            out.grid_template_columns = vec![flex(1.0)];
        }
        if let Some(rows) = grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateRows),
            env,
            font_size,
        ) {
            out.grid_template_rows = rows;
        }
    }
    out.flex_wrap = match keyword(&style.values, sm::StyleProperty::Wrap) {
        Some("wrap") => FlexWrap::Wrap,
        Some("wrap-reverse") => FlexWrap::WrapReverse,
        _ => FlexWrap::NoWrap,
    };
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::AlignItems)) {
        out.align_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::AlignSelf)) {
        out.align_self = Some(value);
    }
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::JustifyItems)) {
        out.justify_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::JustifySelf)) {
        out.justify_self = Some(value);
    }
    if let Some(value) =
        align_content_value(keyword(&style.values, sm::StyleProperty::AlignContent))
    {
        out.align_content = value;
    }
    if let Some(value) =
        justify_content_value(keyword(&style.values, sm::StyleProperty::JustifyContent))
    {
        out.justify_content = value;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Grow) {
        out.flex_grow = value as f32;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Shrink) {
        out.flex_shrink = value as f32;
    }
    if let Some(value) = dimension(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::FlexBasis),
    ) {
        out.flex_basis = value;
    }
    out.grid_column = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridColumnStart,
        sm::StyleProperty::GridColumnEnd,
        sm::StyleProperty::GridColumnSpan,
    );
    out.grid_row = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridRowStart,
        sm::StyleProperty::GridRowEnd,
        sm::StyleProperty::GridRowSpan,
    );

    let gap = length(env, font_size, style.values.get(&sm::StyleProperty::Gap));
    let row_gap = length(env, font_size, style.values.get(&sm::StyleProperty::RowGap)).or(gap);
    let column_gap = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::ColumnGap),
    )
    .or(gap);
    if let Some(value) = row_gap {
        out.gap.height = value;
    }
    if let Some(value) = column_gap {
        out.gap.width = value;
    }

    let padding_start = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingStart),
    );
    let padding_end = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingEnd),
    );
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingTop),
    ) {
        out.padding.top = value;
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingBottom),
    ) {
        out.padding.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_end
    } else {
        padding_start
    } {
        out.padding.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_start
    } else {
        padding_end
    } {
        out.padding.right = value;
    }

    let margin_start = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginStart),
    );
    let margin_end = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginEnd),
    );
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginTop),
    ) {
        out.margin.top = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginBottom),
    ) {
        out.margin.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_end
    } else {
        margin_start
    } {
        out.margin.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_start
    } else {
        margin_end
    } {
        out.margin.right = value;
    }

    if matches!(
        table_role_from_display(keyword(&style.values, sm::StyleProperty::Display), tag),
        Some(
            TableRole::HeaderGroup
                | TableRole::RowGroup
                | TableRole::FooterGroup
                | TableRole::Row
                | TableRole::Cell
        )
    ) {
        out.margin = Rect::zero();
    }

    for (property, apply) in [
        (sm::StyleProperty::BorderTopWidth, 0usize),
        (sm::StyleProperty::BorderRightWidth, 1usize),
        (sm::StyleProperty::BorderBottomWidth, 2usize),
        (sm::StyleProperty::BorderLeftWidth, 3usize),
    ] {
        if let Some(value) = length(env, font_size, style.values.get(&property)) {
            match apply {
                0 => out.border.top = value,
                1 => out.border.right = value,
                2 => out.border.bottom = value,
                _ => out.border.left = value,
            }
        }
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::BorderWidth),
    ) {
        out.border = Rect {
            left: value,
            right: value,
            top: value,
            bottom: value,
        };
        for property in [
            sm::StyleProperty::BorderTopWidth,
            sm::StyleProperty::BorderRightWidth,
            sm::StyleProperty::BorderBottomWidth,
            sm::StyleProperty::BorderLeftWidth,
        ] {
            if let Some(specific) = length(env, font_size, style.values.get(&property)) {
                if property == sm::StyleProperty::BorderTopWidth {
                    out.border.top = specific;
                }
                if property == sm::StyleProperty::BorderRightWidth {
                    out.border.right = specific;
                }
                if property == sm::StyleProperty::BorderBottomWidth {
                    out.border.bottom = specific;
                }
                if property == sm::StyleProperty::BorderLeftWidth {
                    out.border.left = specific;
                }
            }
        }
    }

    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Width)) {
        out.size.width = value;
    }
    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Height)) {
        out.size.height = value;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::AspectRatio)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
    {
        out.aspect_ratio = Some(value as f32);
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinWidth),
    ) {
        out.min_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinHeight),
    ) {
        out.min_size.height = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxWidth),
    ) {
        out.max_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxHeight),
    ) {
        out.max_size.height = value;
    }

    out.position = match keyword(&style.values, sm::StyleProperty::Position) {
        Some("relative") => Position::Relative,
        Some("absolute") => Position::Absolute,
        Some("fixed") => Position::Fixed,
        Some("sticky") => Position::Sticky,
        _ => Position::Static,
    };
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Top)) {
        out.inset.top = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Right)) {
        out.inset.right = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Bottom)) {
        out.inset.bottom = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Left)) {
        out.inset.left = value;
    }

    let rtl = out.direction == Direction::Rtl;
    out.float = match keyword(&style.values, sm::StyleProperty::Float) {
        Some("left") => taffy::Float::Left,
        Some("right") => taffy::Float::Right,
        Some("inline-start") if rtl => taffy::Float::Right,
        Some("inline-start") => taffy::Float::Left,
        Some("inline-end") if rtl => taffy::Float::Left,
        Some("inline-end") => taffy::Float::Right,
        _ => taffy::Float::None,
    };
    out.clear = match keyword(&style.values, sm::StyleProperty::Clear) {
        Some("left") => taffy::Clear::Left,
        Some("right") => taffy::Clear::Right,
        Some("both") => taffy::Clear::Both,
        Some("inline-start") if rtl => taffy::Clear::Right,
        Some("inline-start") => taffy::Clear::Left,
        Some("inline-end") if rtl => taffy::Clear::Left,
        Some("inline-end") => taffy::Clear::Right,
        _ => taffy::Clear::None,
    };

    out.overflow.x = match keyword(&style.values, sm::StyleProperty::OverflowX) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    out.overflow.y = match keyword(&style.values, sm::StyleProperty::OverflowY) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    if matches!(
        tag,
        "input" | "select" | "textarea" | "img" | "video" | "canvas"
    ) {
        out.item_is_compressible_replaced = true;
        out.item_is_replaced = matches!(tag, "img" | "video" | "canvas");
    }
    if tag == "table" || matches!(display, "table" | "inline-table") {
        out.item_is_table = true;
    }
    if leaf
        && matches!(
            display,
            "inline" | "inline-block" | "inline-flex" | "inline-grid"
        )
    {
        out.item_is_table = true;
    }
    out
}

fn css_size_auto_with_pending(style: &ComputedStyle, property: sm::StyleProperty) -> Option<bool> {
    if let Some(value) = style.unresolved_values.get(&property)
        && value_has_container_query(value)
    {
        return Some(false);
    }
    css_size_auto(&style.values, property)
}

fn inline_display(display: &str) -> bool {
    matches!(
        display,
        "inline" | "inline-block" | "inline-flex" | "inline-grid"
    )
}

fn atomic_inline_display(display: &str) -> bool {
    matches!(display, "inline-block" | "inline-flex" | "inline-grid")
}

/// Whether `display: contents` strips only the element's principal box. CSS Display 3
/// Appendix B makes replaced elements, most form controls and outer SVG elements compute it
/// to `none` instead; those stay on the existing hidden path.
fn display_contents_flattens_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    !matches!(
        tag.as_str(),
        "br" | "wbr"
            | "meter"
            | "progress"
            | "canvas"
            | "embed"
            | "object"
            | "audio"
            | "iframe"
            | "img"
            | "video"
            | "frame"
            | "frameset"
            | "input"
            | "textarea"
            | "select"
            | "svg"
    )
}

/// Whether a child of a display-contents element can be hoisted without joining the
/// surrounding inline formatting context. Block-level and out-of-flow boxes keep the same
/// ordering and containing-block behavior when they become siblings of the contents element.
/// Inline content needs inline-run splicing and is handled separately/conservatively.
fn contents_child_hoists_as_independent_box(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Text(_) => whitespace_only_text(node),
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .all(|child| contents_child_hoists_as_independent_box(child, inherited, env)),
        sm::Node::Element(element) => {
            let (style, display) = element_inline_display(element, inherited, env);
            if display == "none" {
                return true;
            }
            if display == "contents" {
                return !display_contents_flattens_tag(&element.tag)
                    || element
                        .visual_children()
                        .iter()
                        .all(|child| contents_child_hoists_as_independent_box(child, &style, env));
            }
            matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                Some("absolute" | "fixed")
            ) || !inline_display(&display)
        }
        _ => true,
    }
}

fn flow_break(element: &sm::Element, style: &ComputedStyle, display: &str) -> bool {
    element.tag.eq_ignore_ascii_case("br")
        && element.visual_children().is_empty()
        && matches!(display, "inline" | "block" | "none")
        && physical_float_side(style).is_none()
        && !matches!(
            keyword(&style.values, sm::StyleProperty::Position),
            Some("absolute" | "fixed")
        )
}

fn element_inline_display(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> (ComputedStyle, String) {
    let style = compute_style(&element.style, inherited, env);
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag))
        .to_owned();
    // Keep both sides in the same inline context. The line builder
    // emits a hard break for a visible br and nothing for a hidden one.
    if flow_break(element, &style, &display) {
        return (style, "inline".to_owned());
    }
    let blockified = !matches!(display.as_str(), "none" | "contents")
        && physical_float_side(&style).is_some()
        && !matches!(
            keyword(&style.values, sm::StyleProperty::Position),
            Some("absolute" | "fixed")
        );
    (
        style,
        if blockified {
            "block".to_owned()
        } else {
            display
        },
    )
}

/// Whether an inline box's subtree holds an in-flow block-level box. Atomic inline
/// boxes establish their own formatting context, so their children do not split the
/// outer inline box (CSS 2.1 §9.2.1.1).
fn inline_subtree_node_has_block(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Element(child) => {
            if matches!(
                child.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                return true;
            }
            let (child_style, display) = element_inline_display(child, inherited, env);
            if display == "none" {
                return false;
            }
            if inline_display(&display) {
                !atomic_inline_display(&display)
                    && !inline_replaced_element(child)
                    && inline_subtree_has_block(child, &child_style, env)
            } else {
                !matches!(
                    keyword(&child_style.values, sm::StyleProperty::Position),
                    Some("absolute" | "fixed")
                )
            }
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .any(|child| inline_subtree_node_has_block(child, inherited, env)),
        _ => false,
    }
}

fn inline_subtree_has_block(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    element
        .visual_children()
        .iter()
        .any(|child| inline_subtree_node_has_block(child, inherited, env))
}

// CSS 2.1 §9.4.2, §10.3.9. A sole full-line inline block is atomic to
// its parent, but its own text still wraps in the allocated content box.
// Give it a layout node so the intrinsic pass and final pass use the same
// child tree. Keep mixed lines and baseline-dependent items in the line
// formatter. The middle-aligned box must cover the parent's line strut.
fn fills_inline_line(
    children: &[sm::Node],
    parent: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    use sm::StyleProperty as P;
    let [sm::Node::Element(item)] = children else {
        return false;
    };
    if replaced_element_tag(&item.tag)
        || !item.style.iter().any(|d| d.property == P::Width)
        || !item
            .children
            .iter()
            .any(|node| !node_text(node).trim().is_empty())
    {
        return false;
    }
    let (style, display) = element_inline_display(item, parent, env);
    let values = &style.values;
    if display != "inline-block"
        || keyword(values, P::BoxSizing) != Some("border-box")
        || keyword(values, P::VerticalAlign) != Some("middle")
        || !matches!(
            keyword(values, P::Position),
            None | Some("static" | "relative")
        )
        || !matches!(
            values.get(&P::Width),
            Some(sm::StyleValue::Length {
                value: 100.0,
                unit: sm::LengthUnit::Percent
            })
        )
        || [
            P::MaxWidth,
            P::MinWidth,
            P::Height,
            P::MaxHeight,
            P::AspectRatio,
        ]
        .iter()
        .any(|p| values.contains_key(p))
        || [P::MarginStart, P::MarginEnd, P::MarginTop, P::MarginBottom]
            .iter()
            .any(|p| {
                !matches!(
                    values.get(p),
                    None | Some(sm::StyleValue::Length { value: 0.0, .. })
                )
            })
        || !item.children.iter().all(|n| inline_level(n, &style, env))
    {
        return false;
    }
    let outer = text_style(parent, env);
    let inner = text_style(&style, env);
    // Match inline_entries_line_height: a single middle-aligned item
    // fills the line if its extent already covers the line-height floor.
    outer.line_height.is_some()
        && inner.line_height.is_some()
        && effective_line_height(&inner)
            + [P::PaddingTop, P::PaddingBottom]
                .into_iter()
                .filter_map(|p| non_percent_style_length_px(values.get(&p), env, inner.font.size))
                .sum::<f64>()
            >= effective_line_height(&outer)
}

fn inline_level(node: &sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) -> bool {
    match node {
        sm::Node::Text(_) => true,
        sm::Node::Element(element) => {
            if matches!(
                element.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                return false;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            inline_display(&display)
                && (display != "inline" || !inline_subtree_has_block(element, &style, env))
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .all(|child| inline_level(child, inherited, env)),
        _ => false,
    }
}

/// Replaced elements that can sit in an inline formatting context as atomic boxes sized
/// from their natural dimensions and CSS sizes (HTML §15.4.1, CSS 2.1 §10.3.2).
fn inline_replaced_element(element: &sm::Element) -> bool {
    // A childless control emits no text to carry its box through line breaking.
    // Keep populated textareas on the content path so their text is retained.
    matches!(element.tag.as_str(), "img" | "canvas" | "svg")
        || (element.visual_children().is_empty()
            && matches!(element.tag.as_str(), "input" | "textarea"))
}

fn replaced_element_tag(tag: &str) -> bool {
    matches!(
        tag,
        "img"
            | "svg"
            | "video"
            | "audio"
            | "canvas"
            | "iframe"
            | "object"
            | "embed"
            | "input"
            | "textarea"
            | "select"
    )
}

/// Split one flow child into inline runs and in-flow block-level boxes. A non-atomic
/// inline element that contains a block is itself split: its inline descendants keep
/// its computed style as their inheritance context, while the block descendants are
/// hoisted to the surrounding block container (CSS 2.1 §9.2.1.1).
fn split_flow_node<'n>(
    node: &'n sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    out: &mut Vec<FlowChild<'n>>,
) {
    match node {
        sm::Node::Text(_) => out.push(FlowChild::Inline(FlowInlineNode {
            node,
            inherited: inherited.clone(),
        })),
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                split_flow_node(child, inherited, env, out);
            }
        }
        sm::Node::Element(element) => {
            if matches!(
                element.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                out.push(FlowChild::Block {
                    node,
                    inherited: inherited.clone(),
                });
                return;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            if inline_display(&display) {
                if display == "inline" && inline_subtree_has_block(element, &style, env) {
                    for child in element.visual_children() {
                        split_flow_node(child, &style, env, out);
                    }
                } else {
                    out.push(FlowChild::Inline(FlowInlineNode {
                        node,
                        inherited: inherited.clone(),
                    }));
                }
            } else {
                out.push(FlowChild::Block {
                    node,
                    inherited: inherited.clone(),
                });
            }
        }
        _ => out.push(FlowChild::Block {
            node,
            inherited: inherited.clone(),
        }),
    }
}

const REPLACED_SIZE_UNKNOWN: &str = "replaced element size is unknown";
const SHADOW_ROOT_UNKNOWN: &str = "shadow root content is unknown";
const FLOAT_INSIDE_INLINE_UNKNOWN: &str =
    "float: floated box inside inline content requires block-in-inline layout";

fn push_float_inside_inline_unknown(unresolved: &mut Vec<String>) {
    if !unresolved
        .iter()
        .any(|reason| reason.as_str() == FLOAT_INSIDE_INLINE_UNKNOWN)
    {
        unresolved.push(FLOAT_INSIDE_INLINE_UNKNOWN.to_owned());
    }
}

enum ReplacedLength {
    Auto,
    Px(f64),
    Percent(f64),
    Unknown,
}

impl ReplacedLength {
    /// CSS lengths coming from presentational dimension attributes enter the same
    /// used-length zoom step as an equivalent CSS declaration. Percentages are the
    /// specified zoom exception and stay unchanged.
    fn zoomed(self, zoom: f64) -> Self {
        match self {
            Self::Px(px) => Self::Px(px * positive_zoom(zoom)),
            Self::Auto | Self::Percent(_) | Self::Unknown => self,
        }
    }
}

/// A calc with no percentage operand is definite once the element's font metrics and the
/// viewport are known (CSS Values 4 §10). Keep percentage-bearing expressions symbolic:
/// even a branch that wins at a zero basis can lose at the real containing-block basis.
fn percentless_calc_replaced_length(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    let text = unresolved_calc_text(value)?;
    if text.contains('%') {
        return None;
    }
    let (px, percent) = parse_calc_length_parts(text, env, font_size, 0.0)?;
    (percent == 0.0 && px.is_finite() && px >= 0.0).then_some(px)
}

fn replaced_length(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> ReplacedLength {
    match value {
        None => ReplacedLength::Auto,
        Some(sm::StyleValue::Keyword { value }) if matches!(value.as_str(), "auto" | "none") => {
            ReplacedLength::Auto
        }
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Percent,
        }) if value.is_finite() && *value >= 0.0 => ReplacedLength::Percent(value / 100.0),
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => replaced_length(Some(resolved), env, font_size),
        Some(sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        }) if [min, preferred, max]
            .iter()
            .any(|length| length.unit == sm::LengthUnit::Percent) =>
        {
            ReplacedLength::Unknown
        }
        Some(value @ (sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. })) => {
            value_length_px(value, env, font_size, 0.0)
                .filter(|px| px.is_finite() && *px >= 0.0)
                .map_or(ReplacedLength::Unknown, ReplacedLength::Px)
        }
        Some(value @ sm::StyleValue::Unresolved { .. }) => {
            percentless_calc_replaced_length(value, env, font_size)
                .map_or(ReplacedLength::Unknown, ReplacedLength::Px)
        }
        Some(sm::StyleValue::Number { value }) if *value == 0.0 => ReplacedLength::Px(0.0),
        Some(_) => ReplacedLength::Unknown,
    }
}

/// An HTML dimension attribute (`width`/`height` on `img`) maps to the CSS size when the
/// author style leaves that size unset.
fn dimension_attribute(element: &sm::Element, name: &str) -> ReplacedLength {
    let Some(expr) = element.props.get(name) else {
        return ReplacedLength::Auto;
    };
    match literal_expr(expr).and_then(|value| value.trim().parse::<f64>().ok()) {
        Some(value) if value.is_finite() && value >= 0.0 => ReplacedLength::Px(value),
        _ => ReplacedLength::Unknown,
    }
}

/// An outer-SVG `width`/`height` presentation attribute is a CSS geometry property value
/// (SVG 2 §8.12); unitless user units are CSS pixels (SVG 2 §8.3/§8.9). Percentages stay
/// symbolic for the same containing-block resolution as a CSS percentage width.
fn svg_dimension_attribute(
    element: &sm::Element,
    name: &str,
    env: LayoutEnvironment,
    font_size: f64,
) -> ReplacedLength {
    let Some(expr) = element.props.get(name) else {
        return ReplacedLength::Auto;
    };
    let Some(raw) = literal_expr(expr) else {
        return ReplacedLength::Unknown;
    };
    let text = raw.trim();
    if text.eq_ignore_ascii_case("auto") {
        return ReplacedLength::Auto;
    }
    let split = text.find(|ch: char| ch.is_ascii_alphabetic() || ch == '%');
    let (number, unit) = match split {
        Some(index) => (&text[..index], &text[index..]),
        None => (text, "px"),
    };
    let Ok(value) = number.parse::<f64>() else {
        return ReplacedLength::Unknown;
    };
    if !value.is_finite() || value < 0.0 {
        return ReplacedLength::Unknown;
    }
    match unit.to_ascii_lowercase().as_str() {
        "" | "px" => ReplacedLength::Px(value),
        "%" => ReplacedLength::Percent(value / 100.0),
        "em" => ReplacedLength::Px(value * font_size),
        "rem" => ReplacedLength::Px(value * env.root_font_size),
        "pt" => ReplacedLength::Px(value * 96.0 / 72.0),
        "pc" => ReplacedLength::Px(value * 16.0),
        "in" => ReplacedLength::Px(value * 96.0),
        "cm" => ReplacedLength::Px(value * 96.0 / 2.54),
        "mm" => ReplacedLength::Px(value * 96.0 / 25.4),
        "q" => ReplacedLength::Px(value * 96.0 / 101.6),
        _ => ReplacedLength::Unknown,
    }
}

/// The viewBox width and height of an outer `<svg>`. `Ok(None)` means no viewBox attribute.
/// A non-literal value, a token that is not a finite number, a wrong count or a non-positive
/// size is unproven (`Err`), never read as "no viewBox" (which would claim the 300×150
/// default object size).
fn svg_view_box_size(element: &sm::Element) -> Result<Option<(f64, f64)>, ()> {
    let Some(expr) = element.props.get("viewBox") else {
        return Ok(None);
    };
    let view_box = literal_expr(expr).ok_or(())?;
    let parts = view_box
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok().filter(|value| value.is_finite()))
        .collect::<Option<Vec<f64>>>()
        .ok_or(())?;
    match parts.as_slice() {
        &[_, _, width, height] if width > 0.0 && height > 0.0 => Ok(Some((width, height))),
        _ => Err(()),
    }
}

/// Fallback intrinsic object size of an outer `<svg>` when CSS layout asks for its natural
/// dimensions. SVG 2 §8.12 feeds the used width/height sizing values and the viewBox ratio
/// into the CSS Images 3 §4.3.1 default sizing algorithm; with no constraint the default
/// object size is 300×150 and a ratio-only SVG uses the contain constraint.
fn svg_default_object_size(element: &sm::Element) -> Option<(f64, f64)> {
    if element.tag != "svg" {
        return None;
    }
    let view_box = svg_view_box_size(element).ok()?;
    let width = number_prop(element, "width");
    let height = number_prop(element, "height");
    let ratio = positive_pair(width, height)
        .map(|(width, height)| width / height)
        .or(view_box.map(|(width, height)| width / height));
    Some(match (width, height, ratio) {
        (Some(width), Some(height), _) if width > 0.0 && height > 0.0 => (width, height),
        (Some(width), None, Some(ratio)) if width > 0.0 => (width, width / ratio),
        (None, Some(height), Some(ratio)) if height > 0.0 => (height * ratio, height),
        (Some(width), None, _) if width > 0.0 => (width, 150.0),
        (None, Some(height), _) if height > 0.0 => (300.0, height),
        // A ratio-only outer SVG has a percentage intrinsic width in CSS layout. In an
        // unconstrained/max-content negotiation that width falls back to the 300px default
        // object width, and the ratio determines the height.
        (None, None, Some(ratio)) => (300.0, 300.0 / ratio),
        _ => (300.0, 150.0),
    })
}

fn positive_pair(width: Option<f64>, height: Option<f64>) -> Option<(f64, f64)> {
    match (width, height) {
        (Some(width), Some(height))
            if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 =>
        {
            Some((width, height))
        }
        _ => None,
    }
}

fn replaced_dimension_missing(
    element: &sm::Element,
    style: &ComputedStyle,
    property: sm::StyleProperty,
    attribute: &str,
    env: LayoutEnvironment,
    font_size: f64,
) -> bool {
    let length = match style.values.get(&property) {
        Some(value) => replaced_length(Some(value), env, font_size),
        None if matches!(element.tag.as_str(), "img" | "svg") => {
            if element.tag == "svg" {
                svg_dimension_attribute(element, attribute, env, font_size)
            } else {
                dimension_attribute(element, attribute)
            }
        }
        None => ReplacedLength::Auto,
    };
    matches!(length, ReplacedLength::Auto | ReplacedLength::Unknown)
}

/// A winning but unproven sizing declaration is not the same as no sizing declaration.
/// Falling back to intrinsic/default dimensions would invent a concrete size that the
/// cascade explicitly failed to prove, so the replaced size stays unknown instead.
fn unproven_replaced_size_reason(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<String> {
    for (property, name) in [
        (sm::StyleProperty::Width, "width"),
        (sm::StyleProperty::Height, "height"),
        (sm::StyleProperty::MinWidth, "min-width"),
        (sm::StyleProperty::MaxWidth, "max-width"),
        (sm::StyleProperty::MinHeight, "min-height"),
        (sm::StyleProperty::MaxHeight, "max-height"),
    ] {
        if let Some(value) = style.unresolved_values.get(&property)
            && matches!(
                replaced_length(Some(value), env, font_size),
                ReplacedLength::Unknown
            )
        {
            return Some(format!("{name} is not a proven length"));
        }
    }
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::AspectRatio)
        && (replaced_dimension_missing(
            element,
            style,
            sm::StyleProperty::Width,
            "width",
            env,
            font_size,
        ) || replaced_dimension_missing(
            element,
            style,
            sm::StyleProperty::Height,
            "height",
            env,
            font_size,
        ))
    {
        return Some("aspect-ratio is not proven".to_owned());
    }
    None
}

/// Layout trees represent an unknown replaced size with a zero box plus an explicit
/// unresolved reason. Never use an unproven sizing constraint as though it were absent:
/// neutralize every sizing input so intrinsic dimensions, aspect ratios, min/max constraints,
/// or containing-block negotiation cannot invent a fallback size on any layout path.
fn neutralize_replaced_size(style: &mut ComputedStyle, reason: &str) {
    let reason = format!("{REPLACED_SIZE_UNKNOWN}: {reason}");
    if !style.unresolved.contains(&reason) {
        style.unresolved.push(reason);
    }
    for property in [
        sm::StyleProperty::Width,
        sm::StyleProperty::Height,
        sm::StyleProperty::MinWidth,
        sm::StyleProperty::MaxWidth,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ] {
        style.values.insert(
            property,
            sm::StyleValue::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            },
        );
    }
    style.values.remove(&sm::StyleProperty::AspectRatio);
}

fn length_contains_percentage(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => *unit == sm::LengthUnit::Percent,
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .any(|length| length.unit == sm::LengthUnit::Percent),
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().is_some_and(length_contains_percentage)
        }
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .is_some_and(length_contains_percentage),
        _ => false,
    }
}

/// CSS 2.1 §10.8: a vertical-align length raises the box when positive and lowers it
/// when negative; percentages resolve against the element's own line-height. The returned
/// distance uses the positive-is-upward sign convention.
fn vertical_align_length_offset(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<f64, String> {
    let Some(value) = style.values.get(&sm::StyleProperty::VerticalAlign) else {
        return Ok(0.0);
    };
    if matches!(value, sm::StyleValue::Keyword { .. }) {
        return Ok(0.0);
    }
    if length_contains_percentage(value) && env.font.lh.is_none() {
        return Err("percentage vertical-align requires a proven line-height".to_owned());
    }
    value_length_px(value, env, font_size, env.font.lh.unwrap_or(0.0))
        .filter(|offset| offset.is_finite())
        .ok_or_else(|| "vertical-align is not a proven length".to_owned())
}

// When a replaced element lacks a natural width, a percentage can still
// be resolved in a definite block. Reject a circular basis and any padding
// or border we cannot subtract before the line's used width is available.
fn definite_block_content_width(
    parent: &ComputedStyle,
    child: &ComputedStyle,
    env: LayoutEnvironment,
    child_font: f64,
) -> Option<f64> {
    use sm::StyleProperty as P;
    if !matches!(
        keyword(&parent.values, P::Display),
        Some("block" | "inline-block")
    ) || definite_extreme_size_constraint(parent)
        || definite_extreme_size_constraint(child)
        || matches!(
            keyword(&child.values, P::Position),
            Some("absolute" | "fixed")
        )
        || physical_float_side(child).is_some()
    {
        return None;
    }
    let parent_font = specified_font_size_of(parent, env, env.root_font_size);
    let mut width = non_percent_style_length_px(parent.values.get(&P::Width), env, parent_font)?;
    for (style, font) in [(parent, parent_font), (child, child_font)] {
        if style.unresolved.iter().any(|reason| {
            crate::unresolved_entry_property(reason).is_none_or(crate::property_affects_geometry)
        }) {
            return None;
        }
        for prop in [
            P::PaddingStart,
            P::PaddingEnd,
            P::BorderLeftWidth,
            P::BorderRightWidth,
            P::PaddingTop,
            P::PaddingBottom,
            P::BorderTopWidth,
            P::BorderBottomWidth,
        ] {
            if let Some(value) = style.values.get(&prop) {
                non_percent_style_length_px(Some(value), env, font)?;
            }
        }
    }
    if keyword(&parent.values, P::BoxSizing) == Some("border-box") {
        let (start, end, _, _) = inline_box_extras(parent, env, parent_font);
        width -= start + end;
    }
    Some(width.max(0.0))
}

/// Used content size of an inline-level replaced element (CSS 2.1 §10.3.2, §10.4, §10.6.2,
/// §10.7; CSS Sizing 4 `aspect-ratio`). Percentages of the containing block width stay
/// symbolic for line layout. Anything that cannot be proven returns the reason.
/// The placement and content evidence a replaced inline size query needs beyond the
/// element and its style: font metrics, padding-like extras, baseline offset, the
/// block parent style and any measured intrinsic content size.
struct ReplacedInlineQuery<'a> {
    font_size: f64,
    extras: (f64, f64),
    vertical_offset: f64,
    block_parent: Option<&'a ComputedStyle>,
    content_natural: Option<(f64, f64)>,
    control_intrinsic: Option<&'a ControlIntrinsic>,
}

fn replaced_inline_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    query: ReplacedInlineQuery<'_>,
) -> Result<ReplacedInline, String> {
    let ReplacedInlineQuery {
        font_size,
        extras,
        vertical_offset,
        block_parent,
        content_natural,
        control_intrinsic,
    } = query;
    let (horizontal_extras, vertical_extras) = extras;
    let tag = element.tag.as_str();
    if matches!(tag, "input" | "textarea")
        && style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Display)
    {
        return Err("form control display is not proven".to_owned());
    }
    let presentational = matches!(tag, "img" | "svg");
    let zoom = positive_zoom(env.zoom);
    let scale_natural = |(width, height): (f64, f64)| (width * zoom, height * zoom);
    let natural = match tag {
        "img" => positive_pair(
            number_prop(element, "intrinsicWidth"),
            number_prop(element, "intrinsicHeight"),
        )
        .map(scale_natural),
        "canvas" => replaced_intrinsic(element).map(scale_natural),
        "input" | "textarea" => content_natural,
        _ => None,
    };
    let attribute_ratio = match tag {
        "img" => positive_pair(
            number_prop(element, "width"),
            number_prop(element, "height"),
        ),
        "svg" => element
            .props
            .get("viewBox")
            .and_then(literal_expr)
            .and_then(|view_box| {
                let parts: Vec<f64> = view_box
                    .split(|ch: char| ch.is_whitespace() || ch == ',')
                    .filter(|part| !part.is_empty())
                    .filter_map(|part| part.parse().ok())
                    .collect();
                (parts.len() == 4)
                    .then(|| positive_pair(Some(parts[2]), Some(parts[3])))
                    .flatten()
            }),
        _ => None,
    };
    // Content-sized form controls carry independent intrinsic dimensions, not an
    // intrinsic ratio: an automatic height stays the content height at any width.
    let natural_ratio = if matches!(tag, "input" | "textarea") {
        attribute_ratio.map(|(w, h)| w / h)
    } else {
        natural.or(attribute_ratio).map(|(w, h)| w / h)
    };
    let ratio = number(&style.values, sm::StyleProperty::AspectRatio)
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .or(natural_ratio);
    if let Some(reason) = unproven_replaced_size_reason(element, style, env, font_size) {
        return Err(reason);
    }
    let specified = |property: sm::StyleProperty, attribute: &str| match style.values.get(&property)
    {
        Some(value) => replaced_length(Some(value), env, font_size),
        None if presentational => {
            let attribute_length = if tag == "svg" {
                svg_dimension_attribute(element, attribute, env, font_size)
            } else {
                dimension_attribute(element, attribute)
            };
            attribute_length.zoomed(env.zoom)
        }
        None => ReplacedLength::Auto,
    };
    let border_box = keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box");
    let content = |px: f64, extras: f64| {
        if border_box {
            (px - extras).max(0.0)
        } else {
            px
        }
    };
    let mut percent_width = None;
    let mut width = match specified(sm::StyleProperty::Width, "width") {
        ReplacedLength::Px(px) => Some(content(px, horizontal_extras)),
        ReplacedLength::Auto => None,
        ReplacedLength::Percent(fraction) => {
            percent_width = Some(fraction);
            None
        }
        ReplacedLength::Unknown => return Err("width is not a proven length".to_owned()),
    };
    let width_auto = width.is_none();
    let mut height = match specified(sm::StyleProperty::Height, "height") {
        ReplacedLength::Px(px) => Some(content(px, vertical_extras)),
        ReplacedLength::Auto => None,
        ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
            return Err("height is not a proven length".to_owned());
        }
    };
    let height_auto = height.is_none();
    let control_width = control_intrinsic.and_then(|control| control.width.as_ref().ok().copied());
    let control_height =
        control_intrinsic.and_then(|control| control.height.as_ref().ok().copied());
    if width.is_none() {
        width = height
            .zip(ratio)
            .map(|(height, ratio)| height * ratio)
            .or(natural.map(|(width, _)| width))
            .or(control_width);
    }
    if height.is_none() {
        height = width
            .zip(ratio)
            .map(|(width, ratio)| width / ratio)
            .or(natural.map(|(_, height)| height))
            .or(control_height);
    }
    if tag == "svg" {
        // CSS Images 3 §4.3.1: with no intrinsic dimension for a missing axis, the axis
        // comes from the 300×150 default object size. SVG 2 §8.12 makes the viewBox the
        // intrinsic ratio; ratio-only unconstrained SVGs use the contain constraint.
        if width.is_none() && height.is_none() {
            let Some((default_width, default_height)) =
                svg_default_object_size(element).map(scale_natural)
            else {
                return Err("no intrinsic SVG size".to_owned());
            };
            // SVG 2 §8.12: a ratio-only SVG's automatic width negotiates as a percentage
            // width in normal flow. Keep it symbolic so line layout resolves it against the
            // containing block; shrink-to-fit atomic containers reject that circular proof.
            if ratio.is_some() && percent_width.is_none() {
                percent_width = Some(1.0);
            }
            width = Some(default_width);
            height = Some(default_height);
        } else {
            if width.is_none() {
                width = Some(300.0 * zoom);
            }
            if height.is_none() {
                height = width
                    .zip(ratio)
                    .map(|(width, ratio)| width / ratio)
                    .or(Some(150.0 * zoom));
            }
        }
    }
    // Keep percent_width for final fitting. This initial width is only the
    // basis for measurement before the line is fitted to its containing block.
    if width.is_none()
        && !height_auto
        && let (Some(fraction), Some(parent)) = (percent_width, block_parent)
        && let Some(basis) = definite_block_content_width(parent, style, env, font_size)
    {
        width = Some(content(fraction * basis, horizontal_extras));
    }
    if width.is_some()
        && height.is_none()
        && let Some(Err(reason)) = control_intrinsic.map(|control| &control.height)
    {
        return Err(reason.clone());
    }
    let mut width_axis_unproven = false;
    let (mut width, mut height) = match (width, height) {
        (Some(width), Some(height)) => (width, height),
        (None, Some(height))
            if percent_width.is_none()
                && control_intrinsic.is_some_and(|control| control.width.is_err()) =>
        {
            // Keep the existing zero-width measure fallback, flagged as evidence
            // rather than as a proven intrinsic dimension. Ratio transfer would
            // make the proven height depend on that missing width.
            if ratio.is_some() {
                return Err(
                    "control height depends on its unproven width through aspect-ratio".to_owned(),
                );
            }
            width_axis_unproven = true;
            (0.0, height)
        }
        _ => return Err("no natural size and no definite CSS size".to_owned()),
    };
    let mut percent_max_width = None;
    let mut max_width = None;
    match replaced_length(
        style.values.get(&sm::StyleProperty::MaxWidth),
        env,
        font_size,
    ) {
        ReplacedLength::Px(px) => max_width = Some(content(px, horizontal_extras)),
        ReplacedLength::Percent(fraction) => percent_max_width = Some(fraction),
        ReplacedLength::Auto => {}
        ReplacedLength::Unknown => return Err("max-width is not a proven length".to_owned()),
    }
    let definite = |property: sm::StyleProperty, extras: f64| -> Result<Option<f64>, String> {
        match replaced_length(style.values.get(&property), env, font_size) {
            ReplacedLength::Px(px) => Ok(Some(content(px, extras))),
            ReplacedLength::Auto => Ok(None),
            ReplacedLength::Percent(_) | ReplacedLength::Unknown => {
                let name = serde_json::to_string(&property)
                    .unwrap_or_else(|_| "size".to_owned())
                    .trim_matches('"')
                    .to_owned();
                Err(format!("{name} is not a proven length"))
            }
        }
    };
    let min_width = definite(sm::StyleProperty::MinWidth, horizontal_extras)?;
    let max_height = definite(sm::StyleProperty::MaxHeight, vertical_extras)?;
    let min_height = definite(sm::StyleProperty::MinHeight, vertical_extras)?;
    let ratio = (!width_axis_unproven)
        .then(|| ratio.or_else(|| (height > 0.0).then(|| width / height)))
        .flatten();
    if !width_axis_unproven {
        if let Some(limit) = max_width.filter(|limit| width > *limit) {
            width = limit;
            if height_auto && let Some(ratio) = ratio {
                height = width / ratio;
            }
        }
        if let Some(limit) = min_width.filter(|limit| width < *limit) {
            width = limit;
            if height_auto && let Some(ratio) = ratio {
                height = width / ratio;
            }
        }
    }
    if let Some(limit) = max_height.filter(|limit| height > *limit) {
        height = limit;
        if width_auto && let Some(ratio) = ratio {
            width = height * ratio;
        }
    }
    if let Some(limit) = min_height.filter(|limit| height < *limit) {
        height = limit;
        if width_auto && let Some(ratio) = ratio {
            width = height * ratio;
        }
    }
    let baseline = !matches!(
        keyword(&style.values, sm::StyleProperty::VerticalAlign),
        Some("middle" | "top" | "bottom" | "text-top" | "text-bottom")
    );
    Ok(ReplacedInline {
        width,
        height,
        ratio,
        height_auto,
        percent_width,
        percent_max_width,
        border_box,
        horizontal_extras: if width_axis_unproven {
            0.0
        } else {
            horizontal_extras
        },
        vertical_extras,
        vertical_offset,
        width_axis_unproven,
        strut: baseline.then_some((0.0, 0.0)),
    })
}

fn inline_padding_contains_percentage(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> bool {
    [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
    ]
    .iter()
    .any(|property| values.get(property).is_some_and(length_contains_percentage))
}

fn push_inline_percentage_padding_unknown(unresolved: &mut Vec<String>) {
    push_unresolved_once(
        unresolved,
        "padding: percentage padding in inline content is not proven",
    );
}

fn inline_box_extras_with_percent_basis(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> (f64, f64, f64, f64) {
    let border = |property: sm::StyleProperty| -> f64 {
        if style.values.contains_key(&property) {
            horizontal_style_px_with_base(&style.values, property, env, font_size, percent_base)
        } else {
            horizontal_style_px_with_base(
                &style.values,
                sm::StyleProperty::BorderWidth,
                env,
                font_size,
                percent_base,
            )
        }
    };
    let padding = |property: sm::StyleProperty| -> f64 {
        horizontal_style_px_with_base(&style.values, property, env, font_size, percent_base)
    };
    (
        padding(sm::StyleProperty::PaddingStart) + border(sm::StyleProperty::BorderLeftWidth),
        padding(sm::StyleProperty::PaddingEnd) + border(sm::StyleProperty::BorderRightWidth),
        padding(sm::StyleProperty::PaddingTop) + border(sm::StyleProperty::BorderTopWidth),
        padding(sm::StyleProperty::PaddingBottom) + border(sm::StyleProperty::BorderBottomWidth),
    )
}

fn inline_box_extras(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> (f64, f64, f64, f64) {
    inline_box_extras_with_percent_basis(style, env, font_size, 0.0)
}

fn signed_non_percent_style_length_px(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    let px = match value? {
        sm::StyleValue::Length {
            unit: sm::LengthUnit::Percent,
            ..
        } => return None,
        sm::StyleValue::Length { .. } => value_length_px(value?, env, font_size, 0.0)?,
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            if [min, preferred, max]
                .iter()
                .any(|length| length.unit == sm::LengthUnit::Percent)
            {
                return None;
            }
            value_length_px(value?, env, font_size, 0.0)?
        }
        sm::StyleValue::Token { resolved, .. } => {
            signed_non_percent_style_length_px(resolved.as_deref(), env, font_size)?
        }
        sm::StyleValue::Number { value } if *value == 0.0 => 0.0,
        _ => return None,
    };
    px.is_finite().then_some(px)
}

fn non_percent_style_length_px(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    signed_non_percent_style_length_px(value, env, font_size).filter(|px| *px >= 0.0)
}

fn proven_non_auto_inset(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> bool {
    match values.get(&property) {
        Some(sm::StyleValue::Length { .. }) | Some(sm::StyleValue::Clamp { .. }) => true,
        Some(sm::StyleValue::Number { value }) => *value == 0.0,
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => match resolved.as_ref() {
            sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. } => true,
            sm::StyleValue::Number { value } => *value == 0.0,
            _ => false,
        },
        _ => false,
    }
}

/// Whether a vertical padding or border length is proven without a percentage. Percentage
/// padding resolves against the containing block's width, which the inline path does not
/// know when it builds items, so it is not a proven edge.
fn proven_vertical_edge(value: Option<&sm::StyleValue>) -> bool {
    match value {
        None => true,
        Some(sm::StyleValue::Number { value }) => *value == 0.0,
        Some(value @ (sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. })) => {
            !length_contains_percentage(value)
        }
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => proven_vertical_edge(Some(resolved)),
        Some(_) => false,
    }
}

fn proven_vertical_edges(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    [
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderBottomWidth,
    ]
    .iter()
    .all(|property| proven_vertical_edge(values.get(property)))
}

/// Whether `min-height` / `max-height` leave the specified height unchanged: absent, or
/// their initial values. Other limits stay out of this proof rather than being clamped
/// against an unverified basis.
fn no_vertical_size_limit(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    let min = match values.get(&sm::StyleProperty::MinHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "auto",
        Some(sm::StyleValue::Number { value }) | Some(sm::StyleValue::Length { value, .. }) => {
            *value == 0.0
        }
        Some(_) => false,
    };
    let max = match values.get(&sm::StyleProperty::MaxHeight) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "none",
        Some(_) => false,
    };
    min && max
}

/// The content-box height an atomic inline box offers its in-flow children as a percentage
/// basis. CSS2 §10.5 resolves a percentage height against the containing block's height
/// when that height does not depend on content; for an atomic inline-block or inline-flex
/// box that is its content box. The proof needs a specified, non-percentage height, no
/// min/max limit, proven non-percentage vertical padding and borders, and no unresolved
/// geometry on the box itself. For a flex container the basis is the definite cross size
/// of its items only on a horizontal main axis (CSS Flexbox 1 §9.8); in a column container
/// the item's height is its flexible main size, so that case stays unproven. A grid item
/// resolves against its grid area (CSS Grid 1 §9), which needs track sizing, so an
/// inline-grid offers no basis here.
fn atomic_percent_height_basis(
    style: &ComputedStyle,
    unresolved: &[String],
    border_box_height: Option<f64>,
    vertical_extras: f64,
) -> Option<f64> {
    let display = keyword(&style.values, sm::StyleProperty::Display)?;
    let horizontal_flex = display == "inline-flex"
        && keyword(&style.values, sm::StyleProperty::Direction)
            .is_none_or(|direction| matches!(direction, "row" | "row-reverse"));
    if !(display == "inline-block" || horizontal_flex)
        || !no_vertical_size_limit(&style.values)
        || !proven_vertical_edges(&style.values)
        || style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Direction)
        || unresolved.iter().any(|entry| {
            crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
        })
    {
        return None;
    }
    let basis = border_box_height? - vertical_extras;
    (basis.is_finite() && basis >= 0.0).then_some(basis)
}

/// Whether `align-items` / `align-self` places a flex item with a definite cross size at the
/// cross-start edge: `normal` and `stretch` behave as `flex-start` for such an item
/// (CSS Flexbox 1 §8.3, §9.4 step 11), as do the start keywords. `align-self: auto`
/// defers to the container.
fn flex_cross_start(style: &ComputedStyle, property: sm::StyleProperty) -> bool {
    !style.unresolved_values.contains_key(&property)
        && match style.values.get(&property) {
            None => true,
            Some(sm::StyleValue::Keyword { value }) => matches!(
                value.as_str(),
                "auto" | "normal" | "stretch" | "flex-start" | "start" | "self-start"
            ),
            Some(_) => false,
        }
}

/// CSS Values 4 §10.9 resolves a `<length-percentage>` calc against the same basis as a
/// bare percentage. Only a pending calc with a percentage term resolves here. The item's
/// own font metrics are not known in this path, so `ch`, `ex`, `lh` and similar units
/// leave the value unresolved.
fn atomic_percentage_calc_height(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    basis: f64,
) -> Option<f64> {
    let sm::StyleValue::Unresolved { text, reason, .. } =
        style.unresolved_values.get(&sm::StyleProperty::Height)?
    else {
        return None;
    };
    if !text.contains('%')
        || reason != sm::PENDING_CSS_CALCULATION
        || !no_vertical_size_limit(&style.values)
        || !proven_vertical_edges(&style.values)
        || style
            .unresolved
            .iter()
            .any(|entry| entry.starts_with("position:") || entry.starts_with("display:"))
    {
        return None;
    }
    let mut env = env;
    env.font = FontUnitMetrics::default();
    let height = parse_calc_length(text, env, font_size, basis)?.max(0.0);
    height.is_finite().then_some(height)
}

fn atomic_inline_border_sizes(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    horizontal_extras: f64,
    vertical_extras: f64,
) -> (Option<f64>, Option<f64>, bool) {
    let content_box = keyword(&style.values, sm::StyleProperty::BoxSizing) != Some("border-box");
    let width =
        non_percent_style_length_px(style.values.get(&sm::StyleProperty::Width), env, font_size)
            .map(|width| {
                if content_box {
                    width + horizontal_extras
                } else {
                    width
                }
            });
    let height =
        non_percent_style_length_px(style.values.get(&sm::StyleProperty::Height), env, font_size)
            .map(|height| {
                if content_box {
                    height + vertical_extras
                } else {
                    height
                }
            });
    (width, height, content_box)
}

/// Resolve a replaced child's percentage width against an atomic inline ancestor whose
/// own width is definite. CSS 2.1 §10.1 makes the ancestor's content-box width the
/// containing-block width, and §10.3.2 resolves the percentage there rather than against
/// the outer line. `border_box_width` is normalized to the ancestor's border box, so the
/// content width is always that width less horizontal padding and border.
fn definite_atomic_replaced_size(
    mut replaced: ReplacedInline,
    items: &[InlineItem],
    containing_item: Option<usize>,
) -> Option<ReplacedInline> {
    let container = containing_item
        .and_then(|index| items.get(index))
        .filter(|item| item.atomic)?;
    let border_width = container.border_box_width?;
    let containing =
        (border_width - container.horizontal_start - container.horizontal_end).max(0.0);
    let content = |fraction: f64| {
        let px = fraction * containing;
        if replaced.border_box {
            (px - replaced.horizontal_extras).max(0.0)
        } else {
            px
        }
    };
    let mut width = replaced.percent_width.map_or(replaced.width, content);
    if let Some(fraction) = replaced.percent_max_width {
        width = width.min(content(fraction));
    }
    let height = match replaced.ratio {
        Some(ratio) if replaced.height_auto => width / ratio,
        _ => replaced.height,
    };
    replaced.width = width;
    replaced.height = height;
    replaced.percent_width = None;
    replaced.percent_max_width = None;
    Some(replaced)
}

/// Definite min/max constraints interact with ratio-preserving size transfer after the
/// percentage width is known. Keep those rarer cases unknown instead of reusing the
/// unconstrained result; an unconstrained `max-width` percentage is symbolic in
/// `ReplacedInline` and is resolved with the width above.
fn definite_extreme_size_constraint(style: &ComputedStyle) -> bool {
    [
        sm::StyleProperty::MinWidth,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ]
    .iter()
    .any(|property| style.values.contains_key(property))
        || style
            .values
            .get(&sm::StyleProperty::MaxWidth)
            .is_some_and(|value| {
                !matches!(
                    value,
                    sm::StyleValue::Length {
                        unit: sm::LengthUnit::Percent,
                        ..
                    } | sm::StyleValue::Keyword { .. }
                )
            })
}

/// Append an inline-level replaced element as one atomic inline box (U+FFFC stands for
/// the object in the line-breaking text). A size that cannot be proven stays a zero box
/// marked unresolved; it is never silently dropped.
fn block_level_display(display: &str) -> bool {
    matches!(display, "block" | "flow-root")
}

fn physical_margin_length_px(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    left: bool,
) -> Option<f64> {
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let property = match (left, rtl) {
        (true, false) | (false, true) => sm::StyleProperty::MarginStart,
        _ => sm::StyleProperty::MarginEnd,
    };
    match style.values.get(&property) {
        None => Some(0.0),
        value => signed_non_percent_style_length_px(value, env, font_size),
    }
}

fn inline_item_within(items: &[InlineItem], mut item: usize, container: usize) -> bool {
    loop {
        if item == container {
            return true;
        }
        let Some(next) = items.get(item).and_then(|item| item.container) else {
            return false;
        };
        item = next;
    }
}

fn inline_item_inside_laid_out_subtree(items: &[InlineItem], item: usize) -> bool {
    let mut container = items.get(item).and_then(|item| item.container);
    while let Some(index) = container {
        let ancestor = &items[index];
        if ancestor.atomic
            && ancestor
                .subtree
                .as_ref()
                .is_some_and(|subtree| subtree.root.is_some())
        {
            return true;
        }
        container = ancestor.container;
    }
    false
}

/// Refresh the parent-line measurement token of a non-replaced atomic inline
/// container after its independent formatting context has been laid out again.
/// Only the atomic box's outer size participates in the parent line; the text
/// runs inside the independent context are painted from the nested box tree.
fn refresh_atomic_container_token(token: &mut InlineToken, item: &InlineItem, item_index: usize) {
    let outer_height = item
        .border_box_height
        .unwrap_or(item.inline_content_line_height + item.vertical_extras);
    let layout_ascent = item.vertical_start + item.inline_content_ascent;
    let layout_descent = item.vertical_end + item.inline_content_descent;
    for segment in &mut token.segments {
        if segment.item == Some(item_index) {
            segment.height = outer_height;
            segment.layout_ascent = layout_ascent;
            segment.layout_descent = layout_descent;
        }
    }
    let margin_ascent = layout_ascent + item.margin_top;
    let margin_descent = layout_descent + item.margin_bottom;
    let margin_height = (outer_height + item.margin_top + item.margin_bottom).max(0.0);
    let refresh_margin = |segment: &mut InlineSegment| {
        segment.height = margin_height;
        segment.layout_ascent = margin_ascent;
        segment.layout_descent = margin_descent;
    };
    if (item.margin_left != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0)
        && let Some(first) = token.segments.first_mut()
        && first.item.is_none()
        && first.text.is_empty()
        && (first.width - item.margin_left).abs() < 0.01
    {
        refresh_margin(first);
    }
    if (item.margin_right != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0)
        && let Some(last) = token.segments.last_mut()
        && last.item.is_none()
        && last.text.is_empty()
        && (last.width - item.margin_right).abs() < 0.01
    {
        refresh_margin(last);
    }
    if let Some(width) = item.border_box_width {
        token.width = item.margin_left + width + item.margin_right;
    }
    token.line_height = item.inline_content_line_height.max(margin_height);
}

/// Whether this atomic inline item already has significant inline content before the
/// float's static position. Collapsible white space at the start does not count (CSS 2.1
/// §16.6.1); preserved white space does.
fn atomic_item_has_prior_content(
    items: &[InlineItem],
    chars: &[InlineChar],
    container: usize,
) -> bool {
    chars.iter().any(|part| {
        let collapsible_space = wrapping_space(part.ch)
            && !matches!(
                part.style.white_space.as_str(),
                "pre" | "pre-wrap" | "pre-line"
            );
        !collapsible_space
            && part
                .item
                .is_some_and(|item| inline_item_within(items, item, container))
    })
}

fn inline_margin_length_px(
    style: &ComputedStyle,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<f64, String> {
    match style.values.get(&property) {
        None => Ok(0.0),
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Ok(0.0),
        value => signed_non_percent_style_length_px(value, env, font_size).ok_or_else(|| {
            "margin in inline content is not a definite non-percentage length".to_owned()
        }),
    }
}

/// Physical margins of an atomic inline box. Percentage margins depend on the containing
/// block width and are deliberately unproven here rather than silently treated as zero.
fn inline_item_physical_margins(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<(f64, f64, f64, f64), String> {
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let left_property = if rtl {
        sm::StyleProperty::MarginEnd
    } else {
        sm::StyleProperty::MarginStart
    };
    let right_property = if rtl {
        sm::StyleProperty::MarginStart
    } else {
        sm::StyleProperty::MarginEnd
    };
    Ok((
        inline_margin_length_px(style, left_property, env, font_size)?,
        inline_margin_length_px(style, right_property, env, font_size)?,
        inline_margin_length_px(style, sm::StyleProperty::MarginTop, env, font_size)?,
        inline_margin_length_px(style, sm::StyleProperty::MarginBottom, env, font_size)?,
    ))
}

/// A narrow provable case of a float inside an atomic inline box: a direct replaced child
/// at the first significant static position whose border box stays entirely in the float
/// side's padding/margin area. It cannot shorten any line box horizontally, so removing it
/// from the flattened inline token stream does not change the atomic box's inline content.
fn can_extract_atomic_replaced_float(
    style: &ComputedStyle,
    replaced: &ReplacedInline,
    env: LayoutEnvironment,
    font_size: f64,
    items: &[InlineItem],
    chars: &[InlineChar],
    containing_item: Option<usize>,
    direct_child_of_item: bool,
) -> bool {
    let Some(container) = containing_item.filter(|item| items[*item].atomic) else {
        return false;
    };
    if !direct_child_of_item || atomic_item_has_prior_content(items, chars, container) {
        return false;
    }
    if replaced.percent_width.is_some() || replaced.percent_max_width.is_some() {
        return false;
    }
    let Some(side) = physical_float_side(style) else {
        return false;
    };
    let left = side == "left";
    let Some(margin) = physical_margin_length_px(style, env, font_size, left) else {
        return false;
    };
    let border_width = replaced.width + replaced.horizontal_extras;
    border_width.is_finite() && margin + border_width <= 1e-6
}

/// The same extraction proof for a non-replaced element with definite dimensions. This
/// intentionally rejects automatic sizing: shrink-to-fit floats depend on their contents
/// and are not part of the narrow case proven here.
fn can_extract_atomic_sized_float(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    items: &[InlineItem],
    chars: &[InlineChar],
    containing_item: Option<usize>,
    direct_child_of_item: bool,
) -> bool {
    let Some(container) = containing_item.filter(|item| items[*item].atomic) else {
        return false;
    };
    if !direct_child_of_item || atomic_item_has_prior_content(items, chars, container) {
        return false;
    }
    let Some(side) = physical_float_side(style) else {
        return false;
    };
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        inline_box_extras(style, env, font_size);
    let (width, height, _) = atomic_inline_border_sizes(
        style,
        env,
        font_size,
        horizontal_start + horizontal_end,
        vertical_start + vertical_end,
    );
    let (Some(border_width), Some(_)) = (width, height) else {
        return false;
    };
    let left = side == "left";
    let Some(margin) = physical_margin_length_px(style, env, font_size, left) else {
        return false;
    };
    border_width.is_finite() && margin + border_width <= 1e-6
}

enum ReplacedParent<'a> {
    Block(&'a ComputedStyle),
    Inline { index: usize, direct: bool },
}

/// CSS UI 4 § field-sizing intrinsic content size of a form control. A textarea
/// measures its child text; a single-line input measures its literal value and never
/// wraps. Empty content proves nothing and stays on the unknown-size path.
/// The text a single-line control currently shows: the executed control value when
/// the runtime observed one, otherwise the static `value` attribute.
fn control_value_text(element: &sm::Element) -> String {
    element
        .props
        .get("data-dui-control-value")
        .and_then(literal_expr)
        .or_else(|| element.props.get("value").and_then(literal_expr))
        .unwrap_or_default()
}

fn control_content_size(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Option<(f64, f64)> {
    if keyword(&style.values, sm::StyleProperty::FieldSizing) != Some("content") {
        return None;
    }
    let is_textarea = element.tag.as_str() == "textarea";
    if !is_textarea && element.tag.as_str() != "input" {
        return None;
    }
    let content = if is_textarea {
        element
            .props
            .get("data-dui-control-value")
            .and_then(literal_expr)
            .unwrap_or_else(|| subtree_text(element.visual_children()))
    } else {
        control_value_text(element)
    };
    if content.is_empty() {
        return None;
    }
    // A textarea's wrapped height depends on the used width, which this point-in-time
    // measurement cannot know. Only a fully automatic textarea can use the pair.
    if is_textarea {
        let auto = |property| {
            style.values.get(&property).is_none_or(
                |value| matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            )
        };
        if !auto(sm::StyleProperty::Width) || !auto(sm::StyleProperty::Height) {
            return None;
        }
    }
    let mut text_style = text_style(style, env);
    if !is_textarea {
        text_style.white_space = "nowrap".to_owned();
    }
    let measured = measurer.measure(&content, &text_style, None);
    (measured.width.is_finite() && measured.height.is_finite() && measured.width >= 0.0)
        .then_some((measured.width, measured.height))
}

fn append_replaced(
    element: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
    items: &mut Vec<InlineItem>,
    chars: &mut Vec<InlineChar>,
    parent: ReplacedParent<'_>,
    measurer: &mut dyn TextMeasurer,
) {
    let (containing_item, direct_child_of_item, block_parent) = match parent {
        ReplacedParent::Block(style) => (None, false, Some(style)),
        ReplacedParent::Inline { index, direct } => (Some(index), direct, None),
    };
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag));
    if display == "none" {
        return;
    }
    let item_text_style = text_style(style, env);
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        inline_box_extras(style, env, font_size);
    let mut unresolved = style.unresolved.clone();
    if inline_padding_contains_percentage(&style.values) {
        push_inline_percentage_padding_unknown(&mut unresolved);
    }
    let vertical_offset = match vertical_align_length_offset(style, env, font_size) {
        Ok(offset) => offset,
        Err(reason) => {
            unresolved.push(format!("verticalAlign: {reason}"));
            0.0
        }
    };
    let nested_in_atomic = containing_item.is_some_and(|item| items[item].atomic);
    // CSS 2.1 §10.3.4 determines the width of a block-level replaced element as for an
    // inline replaced element, and §10.6.2 uses one height rule for both. A block-level
    // replaced child of an atomic inline box is inside that box's independent formatting
    // context, so it does not split the outer inline box (CSS 2.1 §9.2.1.1). The inline
    // item only seeds the parent-line measurement here; the atomic subtree's independent
    // block/flex/grid layout is the placement proof. Outside an atomic inline box a
    // block-level child must have been split into block layout instead; if it reaches this
    // path its participation is unknown.
    let content_natural = control_content_size(element, style, env, measurer);
    let control_intrinsic = (text_entry_control(element)
        && control_fixed_size_applies(element, style))
    .then(|| form_control_intrinsic_size(element, style, env, measurer));
    let size = if matches!(display, "inline" | "inline-block")
        || (nested_in_atomic && direct_child_of_item && block_level_display(display))
    {
        replaced_inline_size(
            element,
            style,
            env,
            ReplacedInlineQuery {
                font_size,
                extras: (
                    horizontal_start + horizontal_end,
                    vertical_start + vertical_end,
                ),
                vertical_offset,
                block_parent,
                content_natural,
                control_intrinsic: control_intrinsic.as_ref(),
            },
        )
    } else {
        Err(format!("display {display} inside inline content"))
    };
    let replaced = match size {
        Ok(replaced) if nested_in_atomic && replaced.percent_width.is_some() => {
            if !definite_extreme_size_constraint(style)
                && let Some(resolved) =
                    definite_atomic_replaced_size(replaced, items, containing_item)
            {
                Some(resolved)
            } else {
                unresolved.push(format!(
                    "{REPLACED_SIZE_UNKNOWN}: percentage width inside an atomic inline box"
                ));
                None
            }
        }
        Ok(replaced) => {
            if replaced.width_axis_unproven
                && let Some(Err(reason)) = control_intrinsic.as_ref().map(|control| &control.width)
            {
                push_unresolved_once(
                    &mut unresolved,
                    &format!("{REPLACED_SIZE_UNKNOWN}: width: {reason}"),
                );
            }
            Some(replaced)
        }
        Err(reason) => {
            unresolved.push(format!("{REPLACED_SIZE_UNKNOWN}: {reason}"));
            None
        }
    };
    if physical_float_side(style).is_some() {
        let extracted = replaced.as_ref().is_some_and(|replaced| {
            can_extract_atomic_replaced_float(
                style,
                replaced,
                env,
                font_size,
                items,
                chars,
                containing_item,
                direct_child_of_item,
            )
        });
        if extracted {
            if let Some(container) = containing_item
                && let Some(subtree) = items[container].subtree.as_mut()
            {
                subtree.out_of_flow.push(sm::Node::Element(element.clone()));
            }
            return;
        }
        if let Some(container) = containing_item.filter(|container| !items[*container].atomic) {
            push_float_inside_inline_unknown(&mut items[container].unresolved);
        }
        if containing_item.is_none_or(|container| !items[container].atomic) {
            push_float_inside_inline_unknown(&mut unresolved);
        }
    }
    // Padding and borders alone cannot prove an axis of a native control.
    // In particular they must not turn an unresolved control width into a
    // visible box. A proven axis keeps its own extras.
    let control_width_unproven = replaced
        .as_ref()
        .is_none_or(|replaced| replaced.width_axis_unproven);
    let control_height_unproven = replaced.is_none();
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        if matches!(element.tag.as_str(), "input" | "textarea") {
            (
                if control_width_unproven {
                    0.0
                } else {
                    horizontal_start
                },
                if control_width_unproven {
                    0.0
                } else {
                    horizontal_end
                },
                if control_height_unproven {
                    0.0
                } else {
                    vertical_start
                },
                if control_height_unproven {
                    0.0
                } else {
                    vertical_end
                },
            )
        } else {
            (
                horizontal_start,
                horizontal_end,
                vertical_start,
                vertical_end,
            )
        };
    let margins = inline_item_physical_margins(style, env, font_size);
    if let Err(reason) = &margins {
        unresolved.push(reason.clone());
    }
    let (margin_left, margin_right, margin_top, margin_bottom) =
        margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
    items.push(InlineItem {
        id: element.id.clone(),
        tag: Some(element.tag.clone()),
        unresolved,
        atomic: true,
        container: containing_item.filter(|item| items[*item].atomic),
        display: display.to_owned(),
        position: keyword(&style.values, sm::StyleProperty::Position).map(str::to_owned),
        horizontal_start,
        horizontal_end,
        vertical_start,
        vertical_end,
        vertical_extras: vertical_start + vertical_end,
        content_box: keyword(&style.values, sm::StyleProperty::BoxSizing) != Some("border-box"),
        margin_left,
        margin_right,
        margin_top,
        margin_bottom,
        vertical_align: keyword(&style.values, sm::StyleProperty::VerticalAlign).map(str::to_owned),
        effective_zoom: env.zoom,
        content_area: None,
        intrinsic: Some(replaced.map_or((0.0, 0.0), |replaced| (replaced.width, replaced.height))),
        replaced,
        border_box_width: None,
        border_box_height: None,
        percent_height_basis: None,
        cross_start_items: false,
        resolved_percent_height: None,
        inline_content_ascent: 0.0,
        inline_content_descent: 0.0,
        inline_content_line_height: 0.0,
        subtree: None,
        style: item_text_style.clone(),
    });
    chars.push(InlineChar {
        tab: None,
        break_all: false,
        ch: '\u{fffc}',
        item: Some(items.len() - 1),
        node_id: None,
        list_marker: false,
        style: item_text_style,
    });
}

/// Resolve the symbolic percentage sizes of inline replaced boxes against the line's
/// containing block width. `None` (max-content) keeps the percentage-free size.
fn fit_replaced_tokens(
    tokens: &[InlineToken],
    width: Option<f64>,
) -> std::borrow::Cow<'_, [InlineToken]> {
    let Some(containing) = width.filter(|width| width.is_finite()) else {
        return std::borrow::Cow::Borrowed(tokens);
    };
    let symbolic = |token: &InlineToken| {
        token.replaced.is_some_and(|replaced| {
            replaced.percent_width.is_some() || replaced.percent_max_width.is_some()
        })
    };
    if !tokens.iter().any(symbolic) {
        return std::borrow::Cow::Borrowed(tokens);
    }
    let containing = containing.max(0.0);
    let mut fitted = tokens.to_vec();
    for token in fitted.iter_mut().filter(|token| symbolic(token)) {
        let Some(replaced) = token.replaced else {
            continue;
        };
        let content = |fraction: f64| {
            let px = fraction * containing;
            if replaced.border_box {
                (px - replaced.horizontal_extras).max(0.0)
            } else {
                px
            }
        };
        let mut width = replaced.percent_width.map_or(replaced.width, content);
        if let Some(fraction) = replaced.percent_max_width {
            width = width.min(content(fraction));
        }
        let height = match replaced.ratio {
            Some(ratio) if replaced.height_auto => width / ratio,
            _ => replaced.height,
        };
        let outer_width = width + replaced.horizontal_extras;
        let outer_height = height + replaced.vertical_extras;
        if let Some(segment) = token
            .segments
            .iter_mut()
            .find(|segment| segment.item.is_some())
        {
            segment.width = outer_width;
            segment.height = outer_height;
            segment.layout_ascent = outer_height;
        }
        token.width = outer_width;
        token.line_height = outer_height;
    }
    std::borrow::Cow::Owned(fitted)
}

fn has_anywhere(token: &InlineToken) -> bool {
    !token.space
        && !token.hard_break
        && token
            .segments
            .iter()
            .any(|s| !s.text.is_empty() && s.style.overflow_wrap == "anywhere")
}

// Emergency breaks affect min-content only for anywhere. Use the same
// advances as line splitting, including the widest character in a mixed run.
fn anywhere_min_width(token: &InlineToken) -> Option<f64> {
    if !has_anywhere(token)
        || !break_word_token_splittable(token)
        || token
            .segments
            .iter()
            .any(|s| s.style.overflow_wrap != "anywhere")
    {
        return None;
    }
    Some(
        token
            .segments
            .iter()
            .flat_map(|s| s.break_widths.windows(2))
            .map(|pair| (pair[1] - pair[0]).max(0.0))
            .fold(0.0, f64::max),
    )
}

fn break_word_token_splittable(token: &InlineToken) -> bool {
    !token.space
        && !token.hard_break
        && token.replaced.is_none()
        && token
            .segments
            .iter()
            .any(|segment| !segment.text.is_empty())
        && token.segments.iter().all(|segment| {
            (segment.item.is_none()
                || (token.segments.len() == 1 && segment.style.overflow_wrap == "anywhere"))
                && !segment.text.is_empty()
                && matches!(
                    segment.style.overflow_wrap.as_str(),
                    "break-word" | "anywhere"
                )
                && segment.style.font.letter_spacing == 0.0
                && segment.text.is_ascii()
                && segment.break_widths.len() == segment.text.chars().count() + 1
        })
}

fn split_break_word_token(token: &InlineToken, width: f64) -> Option<Vec<InlineToken>> {
    if !break_word_token_splittable(token) || token.width <= width + 0.01 {
        return None;
    }
    #[derive(Clone, Copy)]
    struct BreakUnit<'a> {
        segment_index: usize,
        ch: char,
        width: f64,
        segment: &'a InlineSegment,
    }
    let mut units = Vec::new();
    for (segment_index, segment) in token.segments.iter().enumerate() {
        for (index, ch) in segment.text.chars().enumerate() {
            let width = (segment.break_widths[index + 1] - segment.break_widths[index]).max(0.0);
            units.push(BreakUnit {
                segment_index,
                ch,
                width,
                segment,
            });
        }
    }
    if units.is_empty() {
        return None;
    }
    let mut chunks: Vec<Vec<BreakUnit<'_>>> = Vec::new();
    let mut current: Vec<BreakUnit<'_>> = Vec::new();
    let mut current_width = 0.0;
    for unit in units {
        if !current.is_empty() && current_width + unit.width > width + 0.01 {
            chunks.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        current_width += unit.width;
        current.push(unit);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    if chunks.len() < 2 {
        return None;
    }
    let out = chunks
        .into_iter()
        .map(|chunk| {
            let mut grouped: Vec<(usize, InlineSegment)> = Vec::new();
            for unit in chunk {
                if grouped
                    .last()
                    .is_some_and(|(segment_index, _)| *segment_index == unit.segment_index)
                    && let Some((_, last)) = grouped.last_mut()
                {
                    last.text.push(unit.ch);
                    last.width += unit.width;
                    continue;
                }
                // A narrow line can split every character. Copy only the
                // fragment metadata, never the entire word and prefix table.
                let source = unit.segment;
                let segment = InlineSegment {
                    item: source.item,
                    node_id: source.node_id.clone(),
                    list_marker: source.list_marker,
                    text: unit.ch.to_string(),
                    width: unit.width,
                    height: source.height,
                    ascent: source.ascent,
                    layout_ascent: source.layout_ascent,
                    layout_descent: source.layout_descent,
                    style: source.style.clone(),
                    break_widths: Vec::new(),
                };
                grouped.push((unit.segment_index, segment));
            }
            let segments: Vec<InlineSegment> =
                grouped.into_iter().map(|(_, segment)| segment).collect();
            let width = segments.iter().map(|segment| segment.width).sum();
            InlineToken {
                tab: None,
                segments,
                width,
                line_height: token.line_height,
                space: false,
                preserved_space: false,
                pretty: false,
                balance: false,
                unsupported_word_break: false,
                hard_break: false,
                replaced: None,
            }
        })
        .collect::<Vec<_>>();
    Some(out)
}

/// Apply emergency chunks only after intrinsic sizing has determined a line
/// width. Floats make that width line-dependent and stay on the unbroken path.
fn prepare_inline_tokens<'a>(
    tokens: &'a [InlineToken],
    width: Option<f64>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> std::borrow::Cow<'a, [InlineToken]> {
    let fitted = fit_replaced_tokens(tokens, width);
    let Some(width) = width.filter(|width| width.is_finite() && *width >= 0.0) else {
        return fitted;
    };
    if no_wrap || !floats.is_empty() {
        return fitted;
    }
    if !fitted
        .iter()
        .any(|token| token.width > width + 0.01 && break_word_token_splittable(token))
    {
        return fitted;
    }
    let mut out = Vec::new();
    for token in fitted.iter() {
        if let Some(chunks) = split_break_word_token(token, width) {
            out.extend(chunks);
        } else {
            out.push(token.clone());
        }
    }
    std::borrow::Cow::Owned(out)
}

fn cjk_line_break_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{1100}'..='\u{11ff}'
            | '\u{2e80}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
            | '\u{20000}'..='\u{2a6df}'
    )
}

fn measured_token(
    items: &[InlineItem],
    chars: &[InlineChar],
    measurer: &mut dyn TextMeasurer,
    space: bool,
) -> InlineToken {
    let mut segments = Vec::new();
    let mut measured_normal_line_height: f64 = 0.0;
    let mut local_x = 0.0;
    let mut start = 0usize;
    while start < chars.len() {
        let mut end = start + 1;
        while end < chars.len()
            && chars[start].tab.is_none()
            && chars[end].tab.is_none()
            && chars[end].item == chars[start].item
            && chars[end].node_id == chars[start].node_id
            && chars[end].list_marker == chars[start].list_marker
            && chars[end].style == chars[start].style
        {
            end += 1;
        }
        let text: String = chars[start..end].iter().map(|part| part.ch).collect();
        let style = &chars[start].style;
        let whitespace_style;
        let measure_style = if space {
            whitespace_style = TextStyle {
                white_space: "pre".to_owned(),
                ..style.clone()
            };
            &whitespace_style
        } else {
            style
        };
        // A preserved tab has space metrics but no glyph of its own.
        // Atomic inline content establishes its own local tab origin.
        let run = if chars[start].tab.is_some() {
            " "
        } else {
            &text
        };
        let mut measured = measurer.measure(run, measure_style, None);
        if text == "\u{fffc}" && chars[start].item.is_some_and(|item| items[item].atomic) {
            measured.width = 0.0;
        }
        if let Some(tab) = &chars[start].tab {
            measured.width = tab.advance(local_x);
        }
        local_x += measured.width;
        if style.line_height.is_none() {
            measured_normal_line_height = measured_normal_line_height.max(measured.height);
        }
        let (natural_height, natural_ascent) = if style.line_height.is_some() {
            let natural_style = TextStyle {
                line_height: None,
                ..style.clone()
            };
            let natural = measurer.measure(run, &natural_style, None);
            (natural.height, natural.ascent)
        } else {
            (measured.height, measured.ascent)
        };
        let shaped_metrics = measurer
            .shaped_font_metrics(run, style)
            .unwrap_or((natural_ascent, (natural_height - natural_ascent).max(0.0)));
        let (layout_ascent, layout_descent) = if let Some(line_height) = style.line_height {
            let (natural_ascent, natural_descent) = measurer
                .first_available_font_metrics(style)
                .unwrap_or(shaped_metrics);
            // Blink uses integral font ascent/descent metrics when
            // distributing half-leading. The rounding is observable with
            // mixed proportional and monospace runs: fractional raw metrics
            // would either erase or exaggerate the line-box expansion.
            let natural_ascent = natural_ascent.round();
            let natural_descent = natural_descent.round();
            let line_height = line_height.max(style.font.size);
            let half_leading = (line_height - natural_ascent - natural_descent) / 2.0;
            (
                natural_ascent + half_leading,
                natural_descent + half_leading,
            )
        } else {
            shaped_metrics
        };
        // The line builder already keeps an item ID on each split
        // fragment. Only split a plain inline when no item edge, atomic
        // sizing or nested container has to be redistributed.
        let plain_run = chars[start].item.is_none_or(|index| {
            let item = &items[index];
            !item.atomic
                && item.container.is_none()
                && item.display == "inline"
                && item.unresolved.is_empty()
                && item.horizontal_start == 0.0
                && item.horizontal_end == 0.0
                && item.margin_left == 0.0
                && item.margin_right == 0.0
                && item.vertical_extras == 0.0
                && item.vertical_align.is_none()
                && !matches!(style.white_space.as_str(), "nowrap" | "pre")
        });
        let break_widths = if !space
            && plain_run
            && matches!(
                measure_style.overflow_wrap.as_str(),
                "break-word" | "anywhere"
            )
            && measure_style.font.letter_spacing == 0.0
            && text.is_ascii()
        {
            let mut widths = Vec::with_capacity(text.len() + 1);
            widths.push(0.0);
            if let Some(advance) = measurer.uniform_ascii_advance(&text, measure_style) {
                // Accumulate in the same order as full-run measurement.
                let mut sum = 0.0;
                for _ in text.bytes() {
                    sum += advance;
                    widths.push(sum);
                }
            } else if measure_style.overflow_wrap == "anywhere" && text.len() > 1024 {
                // Nonuniform advances need repeated prefix shaping. Bound
                // that quadratic work and leave the intrinsic width unknown.
                widths.clear();
            } else {
                for end in 1..=text.len() {
                    widths.push(measurer.measure(&text[..end], measure_style, None).width);
                }
            }
            widths
        } else {
            Vec::new()
        };
        segments.push(InlineSegment {
            item: chars[start].item,
            node_id: chars[start].node_id.clone(),
            list_marker: chars[start].list_marker,
            text,
            width: measured.width,
            height: if style.line_height.is_none() {
                measured.height
            } else {
                style.font.size * 1.2
            },
            ascent: measured.ascent,
            layout_ascent,
            layout_descent,
            style: style.clone(),
            break_widths,
        });
        start = end;
    }
    InlineToken {
        tab: if space && chars.len() == 1 {
            chars[0].tab.clone()
        } else {
            None
        },
        width: segments.iter().map(|segment| segment.width).sum(),
        line_height: chars
            .iter()
            .filter(|part| part.style.line_height.is_some())
            .map(|part| effective_line_height(&part.style))
            .fold(measured_normal_line_height, f64::max),
        hard_break: chars.iter().any(|part| part.ch == '\n' || part.ch == '\r'),
        pretty: false,
        balance: false,
        unsupported_word_break: chars
            .iter()
            .any(|part| part.break_all && !part.ch.is_ascii()),
        preserved_space: chars.iter().any(|part| {
            wrapping_space(part.ch)
                && part.ch != '\n'
                && part.ch != '\r'
                && matches!(part.style.white_space.as_str(), "pre" | "pre-wrap")
        }),
        segments,
        space,
        replaced: None,
    }
}

fn inline_content_for(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    let parts: Vec<FlowInlineNode<'_>> = nodes
        .iter()
        .map(|node| FlowInlineNode {
            node,
            inherited: inherited.clone(),
        })
        .collect();
    inline_content_for_parts(&parts, env, measurer)
}

fn inline_content_for_parts(
    parts: &[FlowInlineNode<'_>],
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    fn append_chars(
        nodes: &[sm::Node],
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
        items: &mut Vec<InlineItem>,
        chars: &mut Vec<InlineChar>,
        containing_item: Option<usize>,
        direct_child_of_item: bool,
        measurer: &mut dyn TextMeasurer,
    ) {
        for node in nodes {
            match node {
                sm::Node::Text(text) => {
                    let style = text_style(inherited, env);
                    let content = text
                        .parts
                        .iter()
                        .filter_map(literal_expr)
                        .collect::<String>();
                    let content = match keyword(&inherited.values, sm::StyleProperty::TextTransform)
                    {
                        Some("uppercase") => content.to_uppercase(),
                        Some("lowercase") => content.to_lowercase(),
                        Some("capitalize") => {
                            let mut output = String::with_capacity(content.len());
                            let mut boundary = true;
                            for ch in content.chars() {
                                if boundary {
                                    output.extend(ch.to_uppercase());
                                } else {
                                    output.push(ch);
                                }
                                boundary = ch.is_whitespace();
                            }
                            output
                        }
                        _ => content,
                    };
                    let break_all = keyword(&inherited.values, sm::StyleProperty::WordBreak)
                        == Some("break-all")
                        && !matches!(style.white_space.as_str(), "nowrap" | "pre");
                    let tab = if content.contains('\t')
                        && matches!(style.white_space.as_str(), "pre" | "pre-wrap")
                    {
                        TabStop::resolve(inherited, env, &style, measurer).map(std::sync::Arc::new)
                    } else {
                        None
                    };
                    for ch in content.chars() {
                        chars.push(InlineChar {
                            tab: if ch == '\t' { tab.clone() } else { None },
                            break_all,
                            ch,
                            item: containing_item,
                            node_id: Some(text.id.clone()),
                            list_marker: false,
                            style: style.clone(),
                        });
                    }
                }
                sm::Node::Element(element) => {
                    let mut style = compute_style(&element.style, inherited, env);
                    let element_env = apply_element_zoom(&mut style, env);
                    let position = keyword(&style.values, sm::StyleProperty::Position);
                    if containing_item.is_some() && matches!(position, Some("absolute" | "fixed")) {
                        if position == Some("absolute") && direct_child_of_item {
                            if let Some(container) = containing_item {
                                let container_positioned = items[container]
                                    .position
                                    .as_deref()
                                    .is_some_and(|position| position != "static");
                                let horizontal_inset_proven =
                                    proven_non_auto_inset(&style.values, sm::StyleProperty::Left)
                                        || proven_non_auto_inset(
                                            &style.values,
                                            sm::StyleProperty::Right,
                                        );
                                let vertical_inset_proven =
                                    proven_non_auto_inset(&style.values, sm::StyleProperty::Top)
                                        || proven_non_auto_inset(
                                            &style.values,
                                            sm::StyleProperty::Bottom,
                                        );
                                if items[container].atomic
                                    && container_positioned
                                    && horizontal_inset_proven
                                    && vertical_inset_proven
                                {
                                    if let Some(subtree) = items[container].subtree.as_mut() {
                                        subtree.out_of_flow.push(node.clone());
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    if physical_float_side(&style).is_some()
                        && !inline_replaced_element(element)
                        && let Some(container) = containing_item
                    {
                        let font_size =
                            specified_font_size_of(&style, element_env, element_env.root_font_size);
                        if can_extract_atomic_sized_float(
                            &style,
                            element_env,
                            font_size,
                            items,
                            chars,
                            containing_item,
                            direct_child_of_item,
                        ) {
                            if let Some(subtree) = items[container].subtree.as_mut() {
                                subtree.out_of_flow.push(node.clone());
                            }
                            continue;
                        }
                        if !items[container].atomic {
                            push_float_inside_inline_unknown(&mut items[container].unresolved);
                        }
                    }
                    if inline_replaced_element(element) {
                        let parent = match containing_item {
                            Some(index) => ReplacedParent::Inline {
                                index,
                                direct: direct_child_of_item,
                            },
                            None => ReplacedParent::Block(inherited),
                        };
                        append_replaced(
                            element,
                            &style,
                            element_env,
                            items,
                            chars,
                            parent,
                            measurer,
                        );
                        continue;
                    }
                    let element_display = keyword(&style.values, sm::StyleProperty::Display)
                        .unwrap_or_else(|| default_display(&element.tag));
                    // An in-flow HTML break survives whitespace collapsing and
                    // nowrap. It has no source text or glyph advance of its own.
                    if flow_break(element, &style, element_display)
                        && !containing_item.is_some_and(|i| items[i].atomic)
                    {
                        if element_display == "none" {
                            continue;
                        }
                        chars.push(InlineChar {
                            tab: None,
                            break_all: false,
                            ch: '\n',
                            item: containing_item,
                            node_id: None,
                            list_marker: false,
                            style: text_style(&style, element_env),
                        });
                        continue;
                    }
                    let creates_item = containing_item.is_none()
                        || matches!(
                            element_display,
                            "inline-block" | "inline-flex" | "inline-grid"
                        )
                        || element.tag.eq_ignore_ascii_case("select");
                    let item = containing_item.filter(|_| !creates_item).or_else(|| {
                        let display = element_display;
                        let item_text_style = text_style(&style, element_env);
                        let font_size =
                            specified_font_size_of(&style, element_env, element_env.root_font_size);
                        let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
                            inline_box_extras(&style, element_env, font_size);
                        let vertical_extras = vertical_start + vertical_end;
                        let intrinsic =
                            if element.tag.eq_ignore_ascii_case("select") {
                                let text = select_measure_text(element, &item_text_style, measurer);
                                let measured = measurer.measure(&text, &item_text_style, None);
                                let width =
                                    style
                                        .values
                                        .get(&sm::StyleProperty::Width)
                                        .and_then(|value| {
                                            value_length_px(value, element_env, font_size, 0.0)
                                        });
                                let height = style.values.get(&sm::StyleProperty::Height).and_then(
                                    |value| value_length_px(value, element_env, font_size, 0.0),
                                );
                                let border_box =
                                    keyword(&style.values, sm::StyleProperty::BoxSizing)
                                        != Some("content-box");
                                let control_zoom = positive_zoom(element_env.zoom);
                                let content_width = width
                                    .map(|value| {
                                        if border_box {
                                            (value - horizontal_start - horizontal_end).max(0.0)
                                        } else {
                                            value
                                        }
                                    })
                                    .unwrap_or(measured.width + 17.0 * control_zoom);
                                let content_height = height
                                    .map(|value| {
                                        if border_box {
                                            (value - vertical_extras).max(0.0)
                                        } else {
                                            value
                                        }
                                    })
                                    .unwrap_or(measured.height + 2.0 * control_zoom);
                                Some((content_width, content_height))
                            } else {
                                None
                            };
                        let atomic =
                            matches!(display, "inline-block" | "inline-flex" | "inline-grid")
                                || element.tag.eq_ignore_ascii_case("select");
                        let horizontal_extras = horizontal_start + horizontal_end;
                        let (border_box_width, border_box_height, content_box) =
                            atomic_inline_border_sizes(
                                &style,
                                element_env,
                                font_size,
                                horizontal_extras,
                                vertical_extras,
                            );
                        let mut unresolved = style.unresolved.clone();
                        if !atomic && inline_padding_contains_percentage(&style.values) {
                            push_inline_percentage_padding_unknown(&mut unresolved);
                        }
                        if display == "inline-table" {
                            push_unresolved_once(
                                &mut unresolved,
                                "display: inline-table layout is not proven",
                            );
                        }
                        let mut border_box_height = border_box_height;
                        let mut resolved_percent_height = None;
                        if atomic
                            && border_box_height.is_none()
                            && direct_child_of_item
                            && let Some(basis) =
                                containing_item.and_then(|item| items[item].percent_height_basis)
                            && let Some(height) =
                                atomic_percentage_calc_height(&style, element_env, font_size, basis)
                        {
                            let height = if content_box {
                                height + vertical_extras
                            } else {
                                height
                            };
                            border_box_height = Some(height);
                            let cross_start = containing_item
                                .is_some_and(|item| items[item].cross_start_items)
                                && flex_cross_start(&style, sm::StyleProperty::AlignSelf);
                            resolved_percent_height = Some((height, cross_start));
                            unresolved.retain(|entry| !entry.starts_with("height:"));
                        }
                        let percent_height_basis = if atomic {
                            atomic_percent_height_basis(
                                &style,
                                &unresolved,
                                border_box_height,
                                vertical_extras,
                            )
                        } else {
                            None
                        };
                        let cross_start_items = percent_height_basis.is_some()
                            && display == "inline-flex"
                            && keyword(&style.values, sm::StyleProperty::Wrap)
                                .is_none_or(|wrap| wrap == "nowrap")
                            && flex_cross_start(&style, sm::StyleProperty::AlignItems);
                        if physical_float_side(&style).is_some() {
                            push_float_inside_inline_unknown(&mut unresolved);
                        }
                        if atomic && line_clamp_lines(&style, Some(display)).is_some() {
                            unresolved.push(LINE_CLAMP_ATOMIC_INLINE.to_owned());
                        }
                        let margins = inline_item_physical_margins(&style, element_env, font_size);
                        if let Err(reason) = &margins {
                            unresolved.push(reason.clone());
                        }
                        let (margin_left, margin_right, margin_top, margin_bottom) =
                            margins.unwrap_or((0.0, 0.0, 0.0, 0.0));
                        // CSS2 §10.6.1: a non-replaced inline box's content area comes
                        // only from its first available font — never from fallback
                        // glyph faces, never from the line height. Metrics the measurer
                        // cannot prove keep the rectangle unproven rather than estimated.
                        let content_area = if atomic {
                            None
                        } else {
                            match measurer.first_available_font_metrics(&item_text_style) {
                                Some((ascent, descent)) => Some((ascent.round(), descent.round())),
                                None => {
                                    // Only an archived face the measurer is responsible
                                    // for but cannot prove makes the rectangle unknown.
                                    // A measurer on its documented deterministic fallback
                                    // reports no reason and keeps the legacy box.
                                    if let Some(reason) = measurer
                                        .first_available_font_metrics_unknown_reason(
                                            &item_text_style,
                                        )
                                    {
                                        push_unresolved_once(
                                            &mut unresolved,
                                            &format!("inlineContentArea: {reason}"),
                                        );
                                    }
                                    None
                                }
                            }
                        };
                        items.push(InlineItem {
                            id: element.id.clone(),
                            tag: Some(element.tag.clone()),
                            unresolved,
                            atomic,
                            container: containing_item.filter(|item| items[*item].atomic),
                            display: display.to_owned(),
                            position: keyword(&style.values, sm::StyleProperty::Position)
                                .map(str::to_owned),
                            horizontal_start,
                            horizontal_end,
                            vertical_start,
                            vertical_end,
                            vertical_extras,
                            content_box,
                            margin_left,
                            margin_right,
                            margin_top,
                            margin_bottom,
                            vertical_align: keyword(
                                &style.values,
                                sm::StyleProperty::VerticalAlign,
                            )
                            .map(str::to_owned),
                            intrinsic,
                            replaced: None,
                            border_box_width,
                            border_box_height,
                            percent_height_basis,
                            cross_start_items,
                            resolved_percent_height,
                            content_area,
                            effective_zoom: element_env.zoom,
                            inline_content_ascent: 0.0,
                            inline_content_descent: 0.0,
                            inline_content_line_height: 0.0,
                            subtree: atomic.then_some(InlineSubtree {
                                element: element.clone(),
                                inherited: inherited.clone(),
                                env: element_env,
                                inherited_zoom: env.zoom,
                                content_box,
                                out_of_flow: Vec::new(),
                                root: None,
                                facts: LayoutFacts::new(),
                                width_basis: element_env.width,
                            }),
                            style: item_text_style.clone(),
                        });
                        Some(items.len() - 1)
                    });
                    if element.tag.eq_ignore_ascii_case("select") {
                        if let Some(item) = item.filter(|item| items[*item].atomic) {
                            chars.push(InlineChar {
                                tab: None,
                                break_all: false,
                                ch: '\u{feff}',
                                item: Some(item),
                                node_id: None,
                                list_marker: false,
                                style: items[item].style.clone(),
                            });
                        }
                    } else {
                        let content_start = chars.len();
                        append_chars(
                            element.visual_children(),
                            &style,
                            element_env,
                            items,
                            chars,
                            item,
                            creates_item,
                            measurer,
                        );
                        if creates_item && let Some(item) = item.filter(|item| items[*item].atomic)
                        {
                            if !chars[content_start..].iter().any(|part| {
                                part.item
                                    .is_some_and(|nested| atomic_root(items, nested) == item)
                            }) {
                                chars.push(InlineChar {
                                    tab: None,
                                    break_all: false,
                                    ch: '\u{fffc}',
                                    item: Some(item),
                                    node_id: None,
                                    list_marker: false,
                                    style: items[item].style.clone(),
                                });
                            }
                        }
                    }
                }
                sm::Node::Fragment(fragment) => append_chars(
                    &fragment.children,
                    inherited,
                    env,
                    items,
                    chars,
                    containing_item,
                    direct_child_of_item,
                    measurer,
                ),
                _ => {}
            }
        }
    }

    fn atomic_root(items: &[InlineItem], mut item: usize) -> usize {
        while let Some(container) = items[item].container {
            if !items[container].atomic {
                break;
            }
            item = container;
        }
        item
    }

    let mut items = Vec::new();
    let mut chars = Vec::new();
    for part in parts {
        append_chars(
            std::slice::from_ref(part.node),
            &part.inherited,
            env,
            &mut items,
            &mut chars,
            None,
            false,
            measurer,
        );
    }

    let mut normalized: Vec<InlineChar> = Vec::new();
    let mut pending_space: Option<InlineChar> = None;
    for mut part in chars {
        let preserve_spaces = matches!(part.style.white_space.as_str(), "pre" | "pre-wrap");
        let preserve_newlines =
            part.node_id.is_none() || preserve_spaces || part.style.white_space == "pre-line";
        if matches!(part.ch, '\n' | '\r') {
            if preserve_newlines {
                if let Some(space) = pending_space.take() {
                    normalized.push(space);
                }
                normalized.push(part);
            } else if !normalized.is_empty() && pending_space.is_none() {
                part.ch = ' ';
                pending_space = Some(part);
            }
            continue;
        }
        if wrapping_space(part.ch) {
            if preserve_spaces {
                if let Some(space) = pending_space.take() {
                    normalized.push(space);
                }
                normalized.push(part);
            } else if !normalized.is_empty() && pending_space.is_none() {
                part.ch = ' ';
                pending_space = Some(part);
            }
            continue;
        }
        if let Some(space) = pending_space.take() {
            normalized.push(space);
        }
        normalized.push(part);
    }

    let normalized_text: String = normalized.iter().map(|part| part.ch).collect();
    let mut byte_positions = Vec::new();
    let mut byte_offset = 0usize;
    for (index, part) in normalized.iter().enumerate() {
        byte_positions.push((byte_offset, index));
        byte_offset += part.ch.len_utf8();
    }
    byte_positions.push((byte_offset, normalized.len()));
    let mut break_before = std::collections::BTreeSet::new();
    for (offset, _break_type) in unicode_linebreak::linebreaks(&normalized_text) {
        if offset == 0 || offset == byte_offset {
            continue;
        }
        let before = normalized_text[..offset].chars().next_back();
        let after = normalized_text[offset..].chars().next();
        let cjk_break =
            before.is_some_and(cjk_line_break_char) || after.is_some_and(cjk_line_break_char);
        if !cjk_break {
            continue;
        }
        if let Some((_, index)) = byte_positions
            .iter()
            .find(|(position, _)| *position == offset)
        {
            break_before.insert(*index);
        }
    }

    let mut tokens = Vec::new();
    let mut word: Vec<InlineChar> = Vec::new();
    let mut index = 0usize;
    let mut strut: Option<(f64, f64)> = None;
    while index < normalized.len() {
        if let Some(item_index) = normalized[index]
            .item
            .map(|item_index| atomic_root(&items, item_index))
            .filter(|item_index| items[*item_index].atomic)
        {
            if !word.is_empty() {
                tokens.push(measured_token(&items, &word, measurer, false));
                word.clear();
            }
            let mut end = index + 1;
            while end < normalized.len()
                && normalized[end]
                    .item
                    .is_some_and(|nested| atomic_root(&items, nested) == item_index)
            {
                end += 1;
            }
            let mut token = measured_token(&items, &normalized[index..end], measurer, false);
            // Nested replaced elements are part of the containing atomic inline box (CSS 2.1
            // §9.2.2/§10.8): they contribute their used object size to the container's line
            // content instead of measuring U+FFFC as glyph text.
            let mut has_nested_block_replaced = false;
            for segment in &mut token.segments {
                let Some(segment_item) = segment
                    .item
                    .filter(|segment_item| *segment_item != item_index)
                else {
                    continue;
                };
                let nested = &items[segment_item];
                if let Some((width, height)) = nested.intrinsic {
                    has_nested_block_replaced |=
                        nested.replaced.is_some() && block_level_display(&nested.display);
                    segment.text.clear();
                    segment.width = width + nested.horizontal_start + nested.horizontal_end;
                    segment.height = height + nested.vertical_extras;
                    segment.ascent = 0.0;
                    segment.layout_ascent = segment.height;
                    segment.layout_descent = 0.0;
                }
            }
            if has_nested_block_replaced {
                // Collapsible white space beside a block-level child generates no box (CSS 2.1
                // §9.2.2.1), and a white-space-only run between flex items is not rendered
                // (CSS Flexbox §4). It must not add a space advance or a line-height strut.
                for segment in &mut token.segments {
                    if segment.item == Some(item_index)
                        && matches!(segment.style.white_space.as_str(), "normal" | "nowrap")
                        && segment
                            .text
                            .chars()
                            .all(|ch| matches!(ch, ' ' | '\t' | '\n' | '\r'))
                    {
                        segment.width = 0.0;
                        segment.layout_ascent = 0.0;
                        segment.layout_descent = 0.0;
                    }
                }
            }
            token.width = token.segments.iter().map(|segment| segment.width).sum();
            // U+FFFC is only the object placeholder. A block-level replaced child inside an
            // atomic inline box does not create an inline strut of its own; recomputing from
            // the real content segments keeps a sole 20px block child from becoming a 24px
            // line box merely because the atomic box's font line-height is 24px. Inline-level
            // replaced children keep the existing strut behavior.
            let content_line_height = if has_nested_block_replaced {
                0.0
            } else {
                token.line_height
            };
            token.line_height = token
                .segments
                .iter()
                .map(|segment| segment.layout_ascent + segment.layout_descent)
                .fold(content_line_height, f64::max);
            if items[item_index].atomic
                && !replaced_element_tag(&items[item_index].tag.clone().unwrap_or_default())
            {
                let content_ascent = token
                    .segments
                    .iter()
                    .filter(|segment| {
                        segment
                            .item
                            .is_some_and(|item| inline_item_within(&items, item, item_index))
                    })
                    .map(|segment| segment.layout_ascent)
                    .fold(0.0f64, f64::max);
                let content_descent = token
                    .segments
                    .iter()
                    .filter(|segment| {
                        segment
                            .item
                            .is_some_and(|item| inline_item_within(&items, item, item_index))
                    })
                    .map(|segment| segment.layout_descent)
                    .fold(0.0f64, f64::max);
                items[item_index].inline_content_ascent = content_ascent;
                items[item_index].inline_content_descent = content_descent;
                items[item_index].inline_content_line_height = token.line_height;
                let display = items[item_index].display.clone();
                if matches!(
                    display.as_str(),
                    "inline-block" | "inline-flex" | "inline-grid"
                ) {
                    let fallback_width = token.width.max(0.0);
                    let probe_input = items[item_index].subtree.as_ref().map(|subtree| {
                        let mut element = subtree.element.clone();
                        apply_resolved_atomic_child_heights(&mut element, &items);
                        (element, subtree.inherited.clone(), subtree.env)
                    });
                    if let Some((element, inherited, subtree_env)) = probe_input {
                        let computed = compute_style(&element.style, &inherited, subtree_env);
                        match inline_atomic_subtree_probe(
                            AtomicInlineProbeInput {
                                element: &element,
                                style: &computed,
                                inherited: &inherited,
                                env: subtree_env,
                                display: &display,
                            },
                            None,
                            Some(fallback_width),
                            AtomicOuterHeightBasis::Unproven,
                            measurer,
                        ) {
                            Ok((root, facts)) => {
                                let item = &mut items[item_index];
                                if root.width.is_finite() {
                                    item.border_box_width = Some(root.width);
                                }
                                if root.height.is_finite() {
                                    item.border_box_height = Some(root.height);
                                }
                                if let Some(subtree) = item.subtree.as_mut() {
                                    subtree.root = Some(Box::new(root));
                                    subtree.facts = facts;
                                }
                            }
                            Err(_) => {
                                let item = &mut items[item_index];
                                let reason = "inline atomic contents: nested layout is not proven"
                                    .to_owned();
                                if !item.unresolved.contains(&reason) {
                                    item.unresolved.push(reason);
                                }
                            }
                        }
                    }
                }
            }
            let item = &items[item_index];
            let outer_height = item.border_box_height.unwrap_or_else(|| {
                item.intrinsic
                    .map(|(_, height)| height + item.vertical_extras)
                    .unwrap_or(token.line_height + item.vertical_extras)
            });
            let (atomic_layout_ascent, atomic_layout_descent) = if item.intrinsic.is_some() {
                let vertical_offset = item
                    .replaced
                    .map(|replaced| replaced.vertical_offset)
                    .unwrap_or(0.0);
                // CSS 2.1 §10.8.1: an inline-level replaced element's baseline is its
                // bottom margin edge. The border-box distance above the baseline therefore
                // includes a positive bottom margin, while the bottom margin edge itself
                // is the descent edge.
                (
                    outer_height + vertical_offset + item.margin_bottom,
                    -vertical_offset - item.margin_bottom,
                )
            } else {
                (
                    item.vertical_start + item.inline_content_ascent,
                    item.vertical_end + item.inline_content_descent,
                )
            };
            for segment in &mut token.segments {
                if segment.item == Some(item_index) {
                    segment.layout_ascent = atomic_layout_ascent;
                    segment.layout_descent = atomic_layout_descent;
                }
            }
            let item_style = item.style.clone();
            if let Some((width, _)) = item.intrinsic {
                let replaced = item.replaced;
                token.segments.clear();
                let margin_ascent = atomic_layout_ascent + item.margin_top;
                let margin_descent = atomic_layout_descent;
                let margin_height = (outer_height + item.margin_top + item.margin_bottom).max(0.0);
                let margin_segment = |width: f64, style: TextStyle| InlineSegment {
                    item: None,
                    node_id: None,
                    list_marker: false,
                    text: String::new(),
                    width,
                    height: margin_height,
                    ascent: 0.0,
                    layout_ascent: margin_ascent,
                    layout_descent: margin_descent,
                    style,
                    break_widths: Vec::new(),
                };
                if item.margin_left != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0 {
                    token
                        .segments
                        .push(margin_segment(item.margin_left, item_style.clone()));
                }
                token.segments.push(InlineSegment {
                    item: Some(item_index),
                    node_id: None,
                    list_marker: false,
                    text: String::new(),
                    width: width + item.horizontal_start + item.horizontal_end,
                    height: outer_height,
                    ascent: 0.0,
                    layout_ascent: atomic_layout_ascent,
                    layout_descent: atomic_layout_descent,
                    style: item_style.clone(),
                    break_widths: Vec::new(),
                });
                token.width = item.margin_left
                    + width
                    + item.horizontal_start
                    + item.horizontal_end
                    + item.margin_right;
                token.line_height = margin_height;
                if let Some(mut replaced) = replaced {
                    if replaced.strut.is_some() {
                        let (strut_ascent, strut_descent) = *strut.get_or_insert_with(|| {
                            let probe_inherited = parts
                                .first()
                                .map(|part| part.inherited.clone())
                                .unwrap_or_default();
                            let probe = InlineChar {
                                tab: None,
                                break_all: false,
                                ch: 'x',
                                item: None,
                                node_id: None,
                                list_marker: false,
                                style: text_style(&probe_inherited, env),
                            };
                            measured_token(&items, &[probe], measurer, false)
                                .segments
                                .first()
                                .map(|segment| (segment.layout_ascent, segment.layout_descent))
                                .unwrap_or((0.0, 0.0))
                        });
                        replaced.strut = Some((strut_ascent, strut_descent));
                        token.segments.push(InlineSegment {
                            item: None,
                            node_id: None,
                            list_marker: false,
                            text: String::new(),
                            width: 0.0,
                            height: 0.0,
                            ascent: 0.0,
                            layout_ascent: strut_ascent,
                            layout_descent: strut_descent,
                            style: item_style.clone(),
                            break_widths: Vec::new(),
                        });
                    }
                    token.replaced = Some(replaced);
                }
                if item.margin_right != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0 {
                    token
                        .segments
                        .push(margin_segment(item.margin_right, item_style));
                }
                tokens.push(token);
                index = end;
                continue;
            }
            for segment in &mut token.segments {
                if segment.item == Some(item_index) {
                    segment.height = outer_height;
                }
            }
            let margin_ascent = atomic_layout_ascent + item.margin_top;
            let margin_descent = atomic_layout_descent + item.margin_bottom;
            let margin_height = (outer_height + item.margin_top + item.margin_bottom).max(0.0);
            let margin_segment = |width: f64, style: TextStyle| InlineSegment {
                item: None,
                node_id: None,
                list_marker: false,
                text: String::new(),
                width,
                height: margin_height,
                ascent: 0.0,
                layout_ascent: margin_ascent,
                layout_descent: margin_descent,
                style,
                break_widths: Vec::new(),
            };
            token.segments.insert(
                0,
                InlineSegment {
                    item: Some(item_index),
                    node_id: None,
                    list_marker: false,
                    text: String::new(),
                    width: item.horizontal_start,
                    height: outer_height,
                    ascent: 0.0,
                    layout_ascent: atomic_layout_ascent,
                    layout_descent: atomic_layout_descent,
                    style: item_style.clone(),
                    break_widths: Vec::new(),
                },
            );
            if item.margin_left != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0 {
                token
                    .segments
                    .insert(0, margin_segment(item.margin_left, item_style.clone()));
            }
            token.segments.push(InlineSegment {
                item: Some(item_index),
                node_id: None,
                list_marker: false,
                text: String::new(),
                width: item.horizontal_end,
                height: outer_height,
                ascent: 0.0,
                layout_ascent: atomic_layout_ascent,
                layout_descent: atomic_layout_descent,
                style: item_style.clone(),
                break_widths: Vec::new(),
            });
            if item.margin_right != 0.0 || item.margin_top != 0.0 || item.margin_bottom != 0.0 {
                token
                    .segments
                    .push(margin_segment(item.margin_right, item_style));
            }
            token.width = item.border_box_width.map_or_else(
                || token.segments.iter().map(|segment| segment.width).sum(),
                |width| item.margin_left + width + item.margin_right,
            );
            token.line_height = token.line_height.max(margin_height);
            tokens.push(token);
            index = end;
            continue;
        }
        let part = normalized[index].clone();
        if wrapping_space(part.ch) {
            if !word.is_empty() {
                tokens.push(measured_token(&items, &word, measurer, false));
                word.clear();
            }
            tokens.push(measured_token(&items, &[part], measurer, true));
        } else {
            // CSS Text 3 §5.1: these are ordinary soft opportunities, including for
            // min-content sizing. Keep punctuation and non-ASCII clusters intact.
            let break_all = part.break_all
                && part.ch.is_ascii_alphanumeric()
                && word
                    .last()
                    .is_some_and(|prev| prev.break_all && prev.ch.is_ascii_alphanumeric());
            if (break_all || break_before.contains(&index)) && !word.is_empty() {
                let same_atomic_item = part
                    .item
                    .filter(|item_index| items[*item_index].atomic)
                    .is_some_and(|item_index| {
                        word.last().and_then(|last| last.item) == Some(item_index)
                    });
                if !same_atomic_item {
                    tokens.push(measured_token(&items, &word, measurer, false));
                    word.clear();
                }
            }
            let break_after = part.ch == '-';
            word.push(part);
            if break_after {
                tokens.push(measured_token(&items, &word, measurer, false));
                word.clear();
            }
        }
        index += 1;
    }
    if !word.is_empty() {
        tokens.push(measured_token(&items, &word, measurer, false));
    }
    (items, tokens)
}

fn horizontal_style_px_with_base(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> f64 {
    match values.get(&property) {
        Some(value @ sm::StyleValue::Length { .. }) => {
            value_length_px(value, env, font_size, percent_base).unwrap_or(0.0)
        }
        Some(value @ sm::StyleValue::Clamp { .. }) => {
            value_length_px(value, env, font_size, percent_base).unwrap_or(0.0)
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .map(|resolved| {
                horizontal_style_px_with_base(
                    &BTreeMap::from([(property, resolved.clone())]),
                    property,
                    env,
                    font_size,
                    percent_base,
                )
            })
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn horizontal_style_px(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> f64 {
    horizontal_style_px_with_base(values, property, env, font_size, 0.0)
}

fn cell_horizontal_extras(style: &ComputedStyle, env: LayoutEnvironment) -> f64 {
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
        sm::StyleProperty::BorderLeftWidth,
        sm::StyleProperty::BorderRightWidth,
    ]
    .iter()
    .map(|property| horizontal_style_px(&style.values, *property, env, font_size))
    .sum()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TableRole {
    Table,
    HeaderGroup,
    RowGroup,
    FooterGroup,
    Row,
    Cell,
    Caption,
    Column,
}

fn table_role_from_display(display: Option<&str>, tag: &str) -> Option<TableRole> {
    if let Some(display) = display {
        return match display {
            "table" | "inline-table" => Some(TableRole::Table),
            "table-header-group" => Some(TableRole::HeaderGroup),
            "table-row-group" => Some(TableRole::RowGroup),
            "table-footer-group" => Some(TableRole::FooterGroup),
            "table-row" => Some(TableRole::Row),
            "table-cell" => Some(TableRole::Cell),
            "table-caption" => Some(TableRole::Caption),
            "table-column" | "table-column-group" => Some(TableRole::Column),
            _ => None,
        };
    }
    match tag {
        "table" => Some(TableRole::Table),
        "thead" => Some(TableRole::HeaderGroup),
        "tbody" => Some(TableRole::RowGroup),
        "tfoot" => Some(TableRole::FooterGroup),
        "tr" => Some(TableRole::Row),
        "td" | "th" => Some(TableRole::Cell),
        "caption" => Some(TableRole::Caption),
        "col" | "colgroup" => Some(TableRole::Column),
        _ => None,
    }
}

fn table_role(element: &sm::Element, style: &ComputedStyle) -> Option<TableRole> {
    table_role_from_display(
        keyword(&style.values, sm::StyleProperty::Display),
        &element.tag,
    )
}

fn caption_side_bottom(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::CaptionSide) == Some("bottom")
}

fn node_table_role(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<TableRole> {
    let sm::Node::Element(element) = node else {
        return None;
    };
    let style = compute_style(&element.style, inherited, env);
    table_role(element, &style)
}

fn whitespace_only_text(node: &sm::Node) -> bool {
    let sm::Node::Text(text) = node else {
        return false;
    };
    text.parts
        .iter()
        .filter_map(literal_expr)
        .collect::<String>()
        .trim()
        .is_empty()
}

fn inline_node_has_content(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Text(_) => !whitespace_only_text(node),
        sm::Node::Element(element) => {
            if inline_replaced_element(element) {
                return true;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            if !inline_display(&display) {
                return false;
            }
            if flow_break(element, &style, &display) {
                return true;
            }
            if element.visual_children().is_empty() {
                return matches!(
                    display.as_str(),
                    "inline-block" | "inline-flex" | "inline-grid"
                );
            }
            element
                .visual_children()
                .iter()
                .any(|child| inline_node_has_content(child, &style, env))
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .any(|child| inline_node_has_content(child, inherited, env)),
        _ => false,
    }
}

/// Whether normal flow starts with a direct inline formatting context that has actual
/// content. Outside marker alignment to a first line inside a later block child is a
/// different geometry question and stays unknown instead of borrowing that line.
fn flow_starts_with_inline_content(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    for child in element.visual_children() {
        if whitespace_only_text(child) {
            continue;
        }
        let mut pieces = Vec::new();
        split_flow_node(child, inherited, env, &mut pieces);
        if let Some(piece) = pieces.into_iter().next() {
            return match piece {
                FlowChild::Inline(part) => inline_node_has_content(part.node, &part.inherited, env),
                FlowChild::Block { .. } => false,
            };
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
struct TableColumnMeasure {
    min_content: f64,
    max_content: f64,
}

#[derive(Clone, Debug)]
struct TableBuildContext {
    fixed: Option<fixed_table::Tracks>,
    columns: Vec<TableColumnMeasure>,
    rows: Vec<NodeId>,
}

#[derive(Clone, Debug)]
struct TableLayoutPlan {
    fixed: Option<fixed_table::Tracks>,
    table: NodeId,
    rows: Vec<NodeId>,
    columns: Vec<TableColumnMeasure>,
}

fn measure_table_cell_column(
    cell: &sm::Element,
    cell_style: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> TableColumnMeasure {
    // Block children need the built formatting context, including flex and grid.
    if !cell
        .children
        .iter()
        .all(|child| inline_level(child, cell_style, env))
    {
        return TableColumnMeasure {
            min_content: 0.0,
            max_content: 0.0,
        };
    }
    let (_, tokens) = inline_content_for(&cell.children, cell_style, env, measurer);
    let extras = cell_horizontal_extras(cell_style, env);
    if tokens.iter().any(|token| token.tab.is_some()) {
        let no_wrap = matches!(
            keyword(&cell_style.values, sm::StyleProperty::WhiteSpace),
            Some("pre" | "nowrap")
        );
        let column = |min| measure_inline_tokens(&tokens, None, min, no_wrap, 0.0, &[]).0 + extras;
        return TableColumnMeasure {
            min_content: column(true).max(1.0),
            max_content: column(false).max(1.0),
        };
    }
    let max_content = tokens.iter().map(|token| token.width).sum::<f64>() + extras;
    let min_content = tokens
        .iter()
        .filter(|token| !token.space)
        .map(|token| token.width)
        .fold(0.0f64, f64::max)
        + extras;
    TableColumnMeasure {
        min_content: min_content.max(1.0),
        max_content: max_content.max(1.0),
    }
}

fn measure_table_columns(
    table: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Vec<TableColumnMeasure> {
    struct MeasuredRow<'n> {
        cells: Vec<(&'n sm::Element, ComputedStyle)>,
    }

    fn row_cells<'n>(
        row: &'n sm::Element,
        row_style: &ComputedStyle,
        env: LayoutEnvironment,
    ) -> MeasuredRow<'n> {
        let mut cells = Vec::new();
        for child in &row.children {
            let sm::Node::Element(cell) = child else {
                continue;
            };
            let cell_style = compute_style(&cell.style, row_style, env);
            if table_role(cell, &cell_style) == Some(TableRole::Cell) {
                cells.push((cell, cell_style));
            }
        }
        MeasuredRow { cells }
    }

    fn collect_rows<'n>(
        element: &'n sm::Element,
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
        rows: &mut Vec<MeasuredRow<'n>>,
    ) {
        let mut index = 0usize;
        while index < element.visual_children().len() {
            let child = &element.visual_children()[index];
            if whitespace_only_text(child) {
                index += 1;
                continue;
            }
            let sm::Node::Element(child) = child else {
                index += 1;
                continue;
            };
            let child_style = compute_style(&child.style, inherited, env);
            match table_role(child, &child_style) {
                Some(TableRole::Row) => {
                    rows.push(row_cells(child, &child_style, env));
                    index += 1;
                }
                Some(TableRole::HeaderGroup | TableRole::RowGroup | TableRole::FooterGroup) => {
                    collect_rows(child, &child_style, env, rows);
                    index += 1;
                }
                Some(TableRole::Cell) => {
                    let mut cells = vec![(child, child_style)];
                    let mut next = index + 1;
                    while next < element.visual_children().len() {
                        let sibling = &element.visual_children()[next];
                        if whitespace_only_text(sibling) {
                            next += 1;
                            continue;
                        }
                        let sm::Node::Element(sibling) = sibling else {
                            break;
                        };
                        let sibling_style = compute_style(&sibling.style, inherited, env);
                        if table_role(sibling, &sibling_style) != Some(TableRole::Cell) {
                            break;
                        }
                        cells.push((sibling, sibling_style));
                        next += 1;
                    }
                    rows.push(MeasuredRow { cells });
                    index = next;
                }
                _ => index += 1,
            }
        }
    }

    let table_style = compute_style(&table.style, inherited, env);
    let mut rows = Vec::new();
    collect_rows(table, &table_style, env, &mut rows);
    let mut widths = Vec::<TableColumnMeasure>::new();
    for row in rows {
        for (column, (cell, cell_style)) in row.cells.into_iter().enumerate() {
            let measured = measure_table_cell_column(cell, &cell_style, env, measurer);
            if widths.len() <= column {
                widths.resize(
                    column + 1,
                    TableColumnMeasure {
                        min_content: 0.0,
                        max_content: 0.0,
                    },
                );
            }
            widths[column].min_content = widths[column].min_content.max(measured.min_content);
            widths[column].max_content = widths[column].max_content.max(measured.max_content);
        }
    }
    widths
}

fn translation_lengths(style: &ComputedStyle) -> (Option<sm::Length>, Option<sm::Length>) {
    let Some(sm::StyleValue::Transforms { operations }) =
        style.values.get(&sm::StyleProperty::Transform)
    else {
        return (None, None);
    };
    let mut x = None;
    let mut y = None;
    for operation in operations {
        if let sm::TransformOperation::Translate(translate) = operation {
            x = Some(translate.translate.x.clone());
            y = Some(translate.translate.y.clone());
        }
    }
    (x, y)
}

fn css_size_auto(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<bool> {
    match values.get(&property) {
        None => Some(true),
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(true),
        Some(sm::StyleValue::Keyword { .. }) => Some(false),
        Some(
            sm::StyleValue::Length { .. }
            | sm::StyleValue::Clamp { .. }
            | sm::StyleValue::Number { .. },
        ) => Some(false),
        Some(sm::StyleValue::Token { resolved, .. }) => {
            if let Some(resolved) = resolved.as_deref() {
                let mut values = BTreeMap::new();
                values.insert(property, resolved.clone());
                css_size_auto(&values, property)
            } else {
                None
            }
        }
        Some(_) => None,
    }
}

fn computed_lengths_px(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    value_length_px(values.get(&property)?, env, font_size, 0.0)
        .filter(|v| v.is_finite() && *v >= 0.0)
}

fn multicol_column_count_width(
    available_width: f64,
    count: Option<f64>,
    width: Option<f64>,
    gap: f64,
) -> Option<(usize, f64)> {
    if count.is_none() && width.is_none() {
        return None;
    }
    let denominator = (width.unwrap_or(0.0) + gap).max(0.0);
    let fit = if denominator <= 0.0 {
        1usize
    } else {
        (((available_width + gap) / denominator).floor() as isize).max(1) as usize
    };
    let count = match (count, width) {
        (Some(count), Some(_)) => (count.round() as usize).max(1).min(fit),
        (Some(count), None) => (count.round() as usize).max(1),
        (None, Some(_)) => fit,
        (None, None) => return None,
    };
    let width = (((available_width + gap) / count as f64) - gap).max(0.0);
    Some((count, width))
}

fn push_unresolved_once(unresolved: &mut Vec<String>, reason: &str) {
    if !unresolved.iter().any(|entry| entry == reason) {
        unresolved.push(reason.to_owned());
    }
}

fn pending_calc_length_evidence(entry: &str) -> bool {
    let Some((property, reason)) = entry.split_once(':') else {
        return false;
    };
    matches!(
        property,
        "width"
            | "height"
            | "minWidth"
            | "maxWidth"
            | "minHeight"
            | "maxHeight"
            | "top"
            | "right"
            | "bottom"
            | "left"
    ) && reason.trim() == sm::PENDING_CSS_CALCULATION
}

impl<'a> Builder<'a> {
    fn leaf(
        &mut self,
        id: String,
        kind: String,
        tag: Option<String>,
        style: &ComputedStyle,
        text: String,
        text_style: TextStyle,
        intrinsic: Option<IntrinsicSize>,
        inline_items: Vec<InlineItem>,
        inline_tokens: Vec<InlineToken>,
        list_marker: Option<PreparedListMarker>,
        inline_align: Option<String>,
        parent: Option<NodeId>,
    ) -> NodeId {
        self.leaf_with_measure_insets(
            id,
            kind,
            tag,
            style,
            text,
            text_style,
            intrinsic,
            inline_items,
            inline_tokens,
            list_marker,
            inline_align,
            parent,
            Size {
                width: 0.0,
                height: 0.0,
            },
        )
    }

    fn leaf_with_measure_insets(
        &mut self,
        id: String,
        kind: String,
        tag: Option<String>,
        style: &ComputedStyle,
        text: String,
        text_style: TextStyle,
        intrinsic: Option<IntrinsicSize>,
        inline_items: Vec<InlineItem>,
        inline_tokens: Vec<InlineToken>,
        list_marker: Option<PreparedListMarker>,
        inline_align: Option<String>,
        parent: Option<NodeId>,
        measure_insets: Size<f64>,
    ) -> NodeId {
        let mut taffy_style = taffy_style(style, self.env, tag.as_deref().unwrap_or("span"), true);
        if taffy_style.aspect_ratio.is_none()
            && let Some((natural_width, natural_height)) = intrinsic.and_then(IntrinsicSize::pair)
            && natural_width > 0.0
            && natural_height > 0.0
        {
            taffy_style.aspect_ratio = Some((natural_width / natural_height) as f32);
        }
        self.child_item_context.resolve_row_basis(&mut taffy_style);
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(tag.as_deref().unwrap_or("div")));
        self.child_item_context.resolve_block_minimum(
            &mut taffy_style,
            display,
            tag.as_deref().unwrap_or("div"),
        );
        let no_wrap = matches!(display, "inline-flex")
            || matches!(text_style.white_space.as_str(), "nowrap" | "pre");
        let preserve_boundary_space = self.child_item_context != ItemContext::Flow
            && matches!(display, "inline" | "inline-block" | "inline-flex");
        let text =
            collapse_leaf_white_space(&text, &text_style.white_space, preserve_boundary_space);
        if display == "block"
            && self.child_item_context == ItemContext::Flow
            && style.values.get(&sm::StyleProperty::Width).is_none_or(
                |value| matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            )
            && intrinsic.is_none()
            && physical_float_side(style).is_none()
        {
            taffy_style.size.width = Dimension::percent(1.0);
        }
        let flex_text_item = matches!(display, "flex" | "inline-flex");
        let direction = keyword(&style.values, sm::StyleProperty::Direction);
        let flex_row = !matches!(direction, Some("column" | "column-reverse"));
        let flex_horizontal_align = if flex_text_item {
            let property = if flex_row {
                sm::StyleProperty::JustifyContent
            } else {
                sm::StyleProperty::AlignItems
            };
            let reversed_row = direction == Some("row-reverse");
            match keyword(&style.values, property) {
                Some("center") => Some("center".to_owned()),
                Some("end" | "flex-end") => (!reversed_row).then(|| "right".to_owned()),
                Some("start" | "flex-start" | "stretch") | None if reversed_row => {
                    Some("right".to_owned())
                }
                _ => None,
            }
        } else {
            None
        };
        let inline_vertical_align = if flex_text_item {
            let property = if flex_row {
                sm::StyleProperty::AlignItems
            } else {
                sm::StyleProperty::JustifyContent
            };
            let reversed_column = direction == Some("column-reverse");
            match keyword(&style.values, property) {
                Some("center") => Some("center".to_owned()),
                Some("end" | "flex-end") => {
                    Some(if reversed_column { "start" } else { "end" }.to_owned())
                }
                Some("start" | "flex-start" | "stretch") | None if reversed_column => {
                    Some("end".to_owned())
                }
                other => other.map(str::to_owned),
            }
        } else {
            None
        };
        let inline_align = flex_horizontal_align.or(inline_align);
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let leaf_max_lines = line_clamp_lines(
            style,
            keyword(&style.values, sm::StyleProperty::Display)
                .or_else(|| tag.as_deref().map(default_display)),
        );
        let clamp_untokenized =
            leaf_max_lines.is_some() && inline_tokens.is_empty() && !text.is_empty();
        let container_normal_line_height = if text_style.line_height.is_none() {
            self.env.font.lh
        } else {
            None
        };
        let container_strut = if inline_tokens.iter().any(inline_token_has_outside_marker) {
            inline_strut_metrics(&text_style, container_normal_line_height, self.measurer)
        } else {
            fallback_inline_strut(container_fallback_line_height(
                &text_style,
                container_normal_line_height,
            ))
        };
        let mut text_indent = style
            .values
            .get(&sm::StyleProperty::TextIndent)
            .cloned()
            .map(|value| TextIndent {
                value,
                env: self.env,
                font_size,
            });
        let rtl_indent_unsupported = keyword(&style.values, sm::StyleProperty::WritingDirection)
            == Some("rtl")
            && text_indent.as_ref().is_some_and(TextIndent::nonzero);
        if rtl_indent_unsupported {
            // The engine's inline fragmenter is physical-left to physical-right. Do not
            // pretend that this is the inline-start (right) edge required in RTL.
            text_indent = None;
        }
        let context = LeafContext {
            text,
            style: text_style,
            container_normal_line_height,
            container_strut,
            intrinsic,
            float_rects: Vec::new(),
            replaced_shrink_to_available: intrinsic.is_some()
                && !style.values.contains_key(&sm::StyleProperty::Width)
                && style.values.get(&sm::StyleProperty::MaxWidth).is_some_and(
                    |value| !matches!(value, sm::StyleValue::Keyword { value } if value == "none"),
                ),
            no_wrap,
            measure_insets,
            inline_tokens: inline_tokens.clone(),
            text_indent: text_indent.clone(),
            no_content: false,
            max_lines: leaf_max_lines,
        };
        let node = self
            .tree
            .new_leaf_with_context(taffy_style, context)
            .expect("allocate leaf");
        if let Some(tag) = tag.as_deref()
            && let Some(role) =
                table_role_from_display(keyword(&style.values, sm::StyleProperty::Display), tag)
        {
            self.table_roles.insert(u64::from(node), role);
            if role == TableRole::Caption && caption_side_bottom(style) {
                self.table_caption_bottom.insert(u64::from(node));
            }
        }
        let leaf_display = keyword(&style.values, sm::StyleProperty::Display)
            .map(str::to_owned)
            .or_else(|| tag.as_deref().map(|tag| default_display(tag).to_owned()));
        let mut unresolved = style.unresolved.clone();
        if rtl_indent_unsupported {
            unresolved.push(
                "textIndent: inline-start indentation in rtl direction is unsupported".to_owned(),
            );
        }
        if text_indent
            .as_ref()
            .is_some_and(|indent| indent.px(Some(0.0), true).is_none())
        {
            unresolved.push("textIndent: length is unresolved".to_owned());
        }
        if inline_tokens
            .iter()
            .any(|token| token.unsupported_word_break)
        {
            unresolved
                .push("wordBreak: non-ASCII break-all opportunities are unresolved".to_owned());
        }
        if !no_wrap
            && inline_tokens
                .iter()
                .any(|token| has_anywhere(token) && anywhere_min_width(token).is_none())
        {
            unresolved.push("overflow-wrap anywhere has unproven intrinsic breaks".to_owned());
        }
        if clamp_untokenized {
            unresolved.push(LINE_CLAMP_UNTOKENIZED.to_owned());
        }
        self.records.push(Record {
            model_id: id,
            kind,
            tag,
            taffy: node,
            parent,
            unresolved,
            inline_items,
            inline_tokens,
            list_marker,
            inline_align,
            inline_vertical_align,
            inline_no_wrap: no_wrap,
            translate_x: translation_lengths(style).0,
            translate_y: translation_lengths(style).1,
            order: number(&style.values, sm::StyleProperty::Order)
                .unwrap_or(0.0)
                .round() as i64,
            unresolved_values: style.unresolved_values.clone(),
            font_size,
            font: self.env.font,
            container_strut,
            effective_zoom: self.env.zoom,
            positioned: !matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                None | Some("static")
            ),
            position: keyword(&style.values, sm::StyleProperty::Position).map(str::to_owned),
            float: physical_float_side(&style),
            transformed: matches!(
                style.values.get(&sm::StyleProperty::Transform),
                Some(sm::StyleValue::Transforms { operations }) if !operations.is_empty()
            ),
            display: leaf_display,
            break_inside: keyword(&style.values, sm::StyleProperty::BreakInside).map(str::to_owned),
            column_span: keyword(&style.values, sm::StyleProperty::ColumnSpan).map(str::to_owned),
            column_count: number(&style.values, sm::StyleProperty::ColumnCount),
            column_width: computed_lengths_px(
                &style.values,
                sm::StyleProperty::ColumnWidth,
                self.env,
                font_size,
            ),
            column_fill: keyword(&style.values, sm::StyleProperty::ColumnFill).map(str::to_owned),
            column_gap: computed_lengths_px(
                &style.values,
                sm::StyleProperty::ColumnGap,
                self.env,
                font_size,
            )
            .or_else(|| {
                computed_lengths_px(&style.values, sm::StyleProperty::Gap, self.env, font_size)
            })
            .or(Some(font_size)),
            width_auto: css_size_auto_with_pending(style, sm::StyleProperty::Width),
            height_auto: css_size_auto_with_pending(style, sm::StyleProperty::Height),
            percentage_height_basis: height_basis_uses_percentage(&style.values),
            border_box: keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box"),
            overflow_x: keyword(&style.values, sm::StyleProperty::OverflowX).map(str::to_owned),
            overflow_y: keyword(&style.values, sm::StyleProperty::OverflowY).map(str::to_owned),
            container_type: keyword(&style.values, sm::StyleProperty::ContainerType)
                .map(str::to_owned),
            container_type_unknown: style
                .unresolved_values
                .contains_key(&sm::StyleProperty::ContainerType),
            overrides: style_override_facts(style),
            max_lines: leaf_max_lines,
            block_ellipsis: block_ellipsis(style),
        });
        node
    }

    fn build_node(
        &mut self,
        node: &sm::Node,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        match node {
            sm::Node::Text(text) => {
                let style = inherited_only(inherited);
                let content = text
                    .parts
                    .iter()
                    .filter_map(literal_expr)
                    .collect::<String>();
                if content.trim().is_empty()
                    && !matches!(
                        keyword(&style.values, sm::StyleProperty::WhiteSpace),
                        Some("pre") | Some("pre-wrap")
                    )
                {
                    return Vec::new();
                }
                let (items, inline_tokens) =
                    inline_content_for(std::slice::from_ref(node), &style, self.env, self.measurer);
                let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
                vec![self.leaf(
                    text.id.clone(),
                    "text".to_owned(),
                    None,
                    &style,
                    content,
                    text_style(&style, self.env),
                    None,
                    items,
                    inline_tokens,
                    None,
                    align,
                    parent,
                )]
            }
            sm::Node::Placeholder(placeholder) => {
                let style = inherited_only(inherited);
                let mut measure_style = text_style(&style, self.env);
                measure_style.font.family = "ui-monospace, monospace".to_owned();
                measure_style.font.size = 11.0;
                measure_style.font.weight = 400.0;
                measure_style.font.italic = false;
                measure_style.font.letter_spacing = 0.0;
                // The canonical placeholder strip is height-fixed: renderers paint its
                // subject text in an absolutely positioned overlay, so the strip is one
                // 16px line box (12 + 4 insets) no matter how long the reason is, and the
                // text never wraps.
                measure_style.line_height = Some(12.0);
                measure_style.white_space = "nowrap".to_owned();
                vec![self.leaf_with_measure_insets(
                    placeholder.id.clone(),
                    "placeholder".to_owned(),
                    Some("div".to_owned()),
                    &style,
                    placeholder.reason.clone(),
                    measure_style,
                    None,
                    Vec::new(),
                    Vec::new(),
                    None,
                    None,
                    parent,
                    Size {
                        width: 10.0,
                        height: 4.0,
                    },
                )]
            }
            sm::Node::Fragment(fragment) => fragment
                .children
                .iter()
                .flat_map(|child| self.build_node(child, inherited, parent))
                .collect(),
            sm::Node::Element(element) => self.build_element(element, inherited, parent),
            sm::Node::Layer(layer) => {
                let element = sm::Element {
                    prop_sources: Vec::new(),
                    id: layer.id.clone(),
                    tag: "div".to_owned(),
                    role: None,
                    role_provenance: None,
                    module: None,
                    package: None,
                    props: BTreeMap::new(),
                    class_evidence: None,
                    style: layer.style.clone(),
                    unresolved_style: Vec::new(),
                    unmodeled_style: Vec::new(),
                    generated_text: None,
                    marker: None,
                    omitted_component_ancestors: Vec::new(),
                    children: layer.children.clone(),
                    shadow_root: None,
                    location: layer.location.clone(),
                };
                self.build_element(&element, inherited, parent)
            }
            sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_) => Vec::new(),
        }
    }

    fn measure_anonymous_row_columns(
        &mut self,
        row_nodes: &[&sm::Node],
        inherited: &ComputedStyle,
    ) -> Vec<TableColumnMeasure> {
        let mut columns = Vec::new();
        for node in row_nodes {
            let sm::Node::Element(cell) = node else {
                continue;
            };
            let cell_style = compute_style(&cell.style, inherited, self.env);
            if table_role(cell, &cell_style) != Some(TableRole::Cell) {
                continue;
            }
            columns.push(measure_table_cell_column(
                cell,
                &cell_style,
                self.env,
                self.measurer,
            ));
        }
        columns
    }

    fn build_anonymous_table_row(
        &mut self,
        row_nodes: &[&sm::Node],
        inherited: &ComputedStyle,
        use_outer_table: bool,
    ) -> NodeId {
        let mut values = BTreeMap::new();
        values.insert(
            sm::StyleProperty::Display,
            sm::StyleValue::Keyword {
                value: "grid".to_owned(),
            },
        );
        let anonymous_style = ComputedStyle {
            values,
            font_size_evidence: inherited.font_size_evidence,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let taffy_style = taffy_style(&anonymous_style, self.env, "div", false);
        let mut children = Vec::new();
        for child in row_nodes {
            children.extend(self.build_node(child, inherited, None));
        }
        let node = self
            .tree
            .new_with_children(taffy_style, &children)
            .expect("allocate anonymous table row");
        for child in &children {
            if let Some(record) = self
                .records
                .iter_mut()
                .find(|record| record.taffy == *child && record.parent.is_none())
            {
                record.parent = Some(node);
            }
        }
        self.table_roles.insert(u64::from(node), TableRole::Row);
        self.records.push(Record {
            model_id: format!("anonymous-table-row/{}", u64::from(node)),
            kind: "anonymous-table-row".to_owned(),
            tag: None,
            taffy: node,
            parent: None,
            unresolved: Vec::new(),
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker: None,
            inline_align: None,
            inline_vertical_align: None,
            inline_no_wrap: false,
            translate_x: None,
            translate_y: None,
            order: 0,
            unresolved_values: BTreeMap::new(),
            font_size: 16.0,
            font: self.env.font,
            container_strut: fallback_inline_strut(self.env.font.lh.unwrap_or(19.2)),
            effective_zoom: self.env.zoom,
            positioned: false,
            position: None,
            float: None,
            transformed: false,
            display: None,
            break_inside: None,
            column_span: None,
            column_count: None,
            column_width: None,
            column_fill: None,
            column_gap: None,
            width_auto: None,
            height_auto: None,
            percentage_height_basis: false,
            border_box: false,
            overflow_x: None,
            overflow_y: None,
            container_type: None,
            container_type_unknown: false,
            overrides: StyleOverrideFacts::default(),
            max_lines: None,
            block_ellipsis: false,
        });
        if use_outer_table && let Some(table_context) = self.table_columns.as_mut() {
            table_context.rows.push(node);
        }
        node
    }

    fn build_misparented_anonymous_table(
        &mut self,
        row_nodes: &[&sm::Node],
        inherited: &ComputedStyle,
    ) -> NodeId {
        let columns = self.measure_anonymous_row_columns(row_nodes, inherited);
        let row = self.build_anonymous_table_row(row_nodes, inherited, false);
        let table_style = Style {
            display: Display::Block,
            item_is_table: true,
            ..Default::default()
        };
        let table = self
            .tree
            .new_with_children(table_style, &[row])
            .expect("allocate anonymous table");
        if let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.taffy == row && record.parent.is_none())
        {
            record.parent = Some(table);
        }
        self.table_roles.insert(u64::from(table), TableRole::Table);
        self.records.push(Record {
            model_id: format!("anonymous-table/{}", u64::from(table)),
            kind: "anonymous-table".to_owned(),
            tag: None,
            taffy: table,
            parent: None,
            unresolved: Vec::new(),
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker: None,
            inline_align: None,
            inline_vertical_align: None,
            inline_no_wrap: false,
            translate_x: None,
            translate_y: None,
            order: 0,
            unresolved_values: BTreeMap::new(),
            font_size: 16.0,
            font: self.env.font,
            container_strut: fallback_inline_strut(self.env.font.lh.unwrap_or(19.2)),
            effective_zoom: self.env.zoom,
            positioned: false,
            position: None,
            float: None,
            transformed: false,
            display: None,
            break_inside: None,
            column_span: None,
            column_count: None,
            column_width: None,
            column_fill: None,
            column_gap: None,
            width_auto: None,
            height_auto: None,
            percentage_height_basis: false,
            border_box: false,
            overflow_x: None,
            overflow_y: None,
            container_type: None,
            container_type_unknown: false,
            overrides: StyleOverrideFacts::default(),
            max_lines: None,
            block_ellipsis: false,
        });
        self.tables.push(TableLayoutPlan {
            fixed: None,
            table,
            rows: vec![row],
            columns,
        });
        table
    }

    fn consecutive_cell_row<'n>(
        children: &'n [sm::Node],
        start: usize,
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
    ) -> Option<(Vec<&'n sm::Node>, usize)> {
        let child = children.get(start)?;
        if node_table_role(child, inherited, env) != Some(TableRole::Cell) {
            return None;
        }
        let mut row_nodes = vec![child];
        let mut next = start + 1;
        while next < children.len() {
            let sibling = &children[next];
            if whitespace_only_text(sibling) {
                next += 1;
                continue;
            }
            if node_table_role(sibling, inherited, env) != Some(TableRole::Cell) {
                break;
            }
            row_nodes.push(sibling);
            next += 1;
        }
        Some((row_nodes, next))
    }

    fn build_table_children(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
    ) -> Vec<NodeId> {
        let mut children = Vec::new();
        let mut index = 0usize;
        while index < element.visual_children().len() {
            let child = &element.visual_children()[index];
            if whitespace_only_text(child) {
                index += 1;
                continue;
            }
            if let Some((row_nodes, next)) =
                Self::consecutive_cell_row(element.visual_children(), index, inherited, self.env)
            {
                children.push(self.build_anonymous_table_row(&row_nodes, inherited, true));
                index = next;
            } else {
                children.extend(self.build_node(child, inherited, None));
                index += 1;
            }
        }
        children
    }

    fn build_anonymous_block(
        &mut self,
        parts: &[FlowInlineNode<'_>],
        inherited: &ComputedStyle,
        first_inflow_child: bool,
        marker: Option<&PreparedListMarker>,
    ) -> Option<NodeId> {
        if parts.is_empty() && marker.is_none() {
            return None;
        }
        let mut style = inherited_only(inherited);
        if !first_inflow_child {
            // CSS Text 3 §8.1: without each-line only the element's first formatted
            // line is indented. A later anonymous block is not that line.
            style.values.remove(&sm::StyleProperty::TextIndent);
        }
        style.values.insert(
            sm::StyleProperty::Display,
            sm::StyleValue::Keyword {
                value: "block".to_owned(),
            },
        );
        let (items, mut inline_tokens) = inline_content_for_parts(parts, self.env, self.measurer);
        if let Some(marker) = marker {
            inline_tokens.insert(0, list_marker_token(marker, self.measurer));
        }
        if inline_tokens.is_empty() {
            return None;
        }
        if items.iter().enumerate().any(|(index, item)| {
            !inline_item_inside_laid_out_subtree(&items, index)
                && item
                    .unresolved
                    .iter()
                    .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN))
        }) {
            let reason = format!("inline content: {REPLACED_SIZE_UNKNOWN}");
            if !style.unresolved.contains(&reason) {
                style.unresolved.push(reason);
            }
        }
        let mut text = parts
            .iter()
            .map(|part| subtree_text(std::slice::from_ref(part.node)))
            .collect::<String>();
        if let Some(marker) = marker.filter(|marker| !marker.outside) {
            text.insert_str(0, &marker.text);
        }
        let text_style = text_style(&style, self.env);
        let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
        let id = format!("anonymous-block/{}", self.records.len());
        Some(self.leaf(
            id,
            "anonymous-block".to_owned(),
            None,
            &style,
            text,
            text_style,
            None,
            items,
            inline_tokens,
            None,
            align,
            None,
        ))
    }

    fn flush_anonymous_block(
        &mut self,
        inline_run: &mut Vec<FlowInlineNode<'_>>,
        inherited: &ComputedStyle,
        first_inflow_child: bool,
        marker: Option<&PreparedListMarker>,
    ) -> Option<NodeId> {
        let parts = std::mem::take(inline_run);
        self.build_anonymous_block(&parts, inherited, first_inflow_child, marker)
    }

    fn build_children_with_anonymous_tables(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        marker: Option<&PreparedListMarker>,
    ) -> Vec<NodeId> {
        let mut children = Vec::new();
        let mut pending_marker = marker;
        let mut inline_run: Vec<FlowInlineNode<'_>> = Vec::new();
        let mut has_inflow_child = false;
        let child_items = self.child_item_context != ItemContext::Flow;
        let mut index = 0usize;
        while index < element.visual_children().len() {
            let child = &element.visual_children()[index];
            if let Some((row_nodes, next)) =
                Self::consecutive_cell_row(element.visual_children(), index, inherited, self.env)
            {
                let marker_for_line = if !has_inflow_child {
                    pending_marker
                } else {
                    None
                };
                if let Some(node) = self.flush_anonymous_block(
                    &mut inline_run,
                    inherited,
                    !has_inflow_child,
                    marker_for_line,
                ) {
                    if marker_for_line.is_some() {
                        pending_marker = None;
                    }
                    children.push(node);
                }
                children.push(self.build_misparented_anonymous_table(&row_nodes, inherited));
                has_inflow_child = true;
                index = next;
                continue;
            }
            if child_items {
                let before = children.len();
                children.extend(self.build_node(child, inherited, None));
                has_inflow_child |= children.len() != before;
                index += 1;
                continue;
            }
            let mut pieces = Vec::new();
            split_flow_node(child, inherited, self.env, &mut pieces);
            for piece in pieces {
                match piece {
                    FlowChild::Inline(part) => inline_run.push(part),
                    FlowChild::Block {
                        node,
                        inherited: block_inherited,
                    } => {
                        let marker_for_line = if !has_inflow_child {
                            pending_marker
                        } else {
                            None
                        };
                        if let Some(anonymous) = self.flush_anonymous_block(
                            &mut inline_run,
                            inherited,
                            !has_inflow_child,
                            marker_for_line,
                        ) {
                            if marker_for_line.is_some() {
                                pending_marker = None;
                            }
                            children.push(anonymous);
                            has_inflow_child = true;
                        }
                        let before = children.len();
                        children.extend(self.build_node(node, &block_inherited, None));
                        has_inflow_child |= children.len() != before;
                    }
                }
            }
            index += 1;
        }
        let marker_for_line = if !has_inflow_child {
            pending_marker
        } else {
            None
        };
        if let Some(node) = self.flush_anonymous_block(
            &mut inline_run,
            inherited,
            !has_inflow_child,
            marker_for_line,
        ) {
            children.push(node);
        }
        children
    }

    fn build_element(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let mut style = compute_style(&element.style, inherited, self.env);
        if element.shadow_tree_is_unresolved() {
            push_unresolved_once(&mut style.unresolved, SHADOW_ROOT_UNKNOWN);
        }
        self.child_item_context
            .resolve_fit_minimum(element, &mut style);
        let parent_env = self.env;
        let zoomed_env = apply_element_zoom(&mut style, parent_env);
        let is_root = !self.root_element_seen;
        self.root_element_seen = true;
        let (element_env, element_line_height) = font_environment(
            &mut style,
            inherited,
            zoomed_env,
            self.measurer,
            self.root_line_height,
            is_root,
        );
        if is_root && element_line_height.is_some() {
            self.root_line_height = element_line_height;
        }
        self.env = element_env;
        mark_unknown_font_metrics(&mut style, self.env.font);
        mark_container_query_lengths(&mut style);
        let font_size = specified_font_size_of(&style, self.env, self.env.root_font_size);
        let mut list_marker = match prepare_list_marker(element, self.env, self.measurer) {
            Ok(marker) => marker,
            Err(reason) => {
                push_unresolved_once(
                    &mut style.unresolved,
                    &list_marker_geometry_entry(element, &reason),
                );
                None
            }
        };
        if list_marker.as_ref().is_some_and(|marker| marker.outside)
            && (keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl")
                || style
                    .unresolved_values
                    .contains_key(&sm::StyleProperty::WritingDirection))
        {
            push_unresolved_once(
                &mut style.unresolved,
                &list_marker_geometry_entry(element, "outside rtl marker position is not modeled"),
            );
            list_marker = None;
        }
        let replaced_size_unknown = replaced_element_tag(&element.tag)
            .then(|| unproven_replaced_size_reason(element, &style, self.env, font_size))
            .flatten();
        if let Some(reason) = &replaced_size_unknown {
            neutralize_replaced_size(&mut style, reason);
        }
        let role = table_role(element, &style);
        if element.tag == "option" || role == Some(TableRole::Column) {
            return Vec::new();
        }
        // CSS UI 4 § field-sizing: with `content`, the control's intrinsic size is
        // its content size rather than the fixed character-based UA size. Measure the
        // control text the way the populated content path already does: a textarea
        // uses its child text, an input its literal value. An empty control has no
        // content to prove a size from and keeps the unknown-size path.
        if matches!(element.tag.as_str(), "input" | "textarea")
            && keyword(&style.values, sm::StyleProperty::FieldSizing) == Some("content")
        {
            let is_textarea = element.tag.as_str() == "textarea";
            let content = if is_textarea {
                element
                    .props
                    .get("data-dui-control-value")
                    .and_then(literal_expr)
                    .unwrap_or_else(|| subtree_text(element.visual_children()))
            } else {
                control_value_text(element)
            };
            if !content.is_empty() {
                let mut text_style = text_style(&style, self.env);
                if !is_textarea {
                    // Single-line controls never wrap their value (HTML rendering §
                    // form controls); the text overflows instead of breaking.
                    text_style.white_space = "nowrap".to_owned();
                }
                let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
                let node = self.leaf_with_measure_insets(
                    element.id.clone(),
                    "element".to_owned(),
                    Some(element.tag.clone()),
                    &style,
                    content,
                    text_style,
                    None,
                    Vec::new(),
                    Vec::new(),
                    None,
                    align,
                    parent,
                    Size {
                        width: 0.0,
                        height: 0.0,
                    },
                );
                self.env = parent_env;
                return vec![node];
            }
        }
        if element.tag.eq_ignore_ascii_case("select") {
            let text_style = text_style(&style, self.env);
            let text = select_measure_text(element, &text_style, self.measurer);
            let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
            let node = self.leaf_with_measure_insets(
                element.id.clone(),
                "element".to_owned(),
                Some(element.tag.clone()),
                &style,
                text,
                text_style,
                None,
                Vec::new(),
                Vec::new(),
                None,
                align,
                parent,
                Size {
                    width: 17.0,
                    height: 2.0,
                },
            );
            self.env = parent_env;
            return vec![node];
        }
        if keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(&element.tag))
            == "inline-table"
        {
            push_unresolved_once(
                &mut style.unresolved,
                "display: inline-table layout is not proven",
            );
        }
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(&element.tag));
        if display == "contents" && display_contents_flattens_tag(&element.tag) {
            let parent_item_context = self.child_item_context != ItemContext::Flow;
            let independent_children = element
                .visual_children()
                .iter()
                .all(|child| contents_child_hoists_as_independent_box(child, &style, self.env));
            if parent_item_context || independent_children {
                let mut children = Vec::new();
                for child in element.visual_children() {
                    children.extend(self.build_node(child, &style, None));
                }
                self.env = parent_env;
                return children;
            }
        }
        let full_line =
            display == "block" && fills_inline_line(element.visual_children(), &style, self.env);
        let inline_group = !full_line
            && matches!(
                display,
                "block" | "inline-block" | "inline" | "table-cell" | "table-caption"
            )
            && !element.visual_children().is_empty()
            && element
                .visual_children()
                .iter()
                .all(|child| inline_level(child, &style, self.env));
        let all_text = !element.visual_children().is_empty()
            && element
                .visual_children()
                .iter()
                .all(|child| matches!(child, sm::Node::Text(_)));
        let no_children = element.visual_children().is_empty();
        let intrinsic = if replaced_size_unknown.is_some() {
            Some(IntrinsicSize::full(0.0, 0.0))
        } else if text_entry_control(element) && control_fixed_size_applies(element, &style) {
            // A native text-entry control has no intrinsic aspect ratio. Evaluate
            // only the automatic axes: a definite CSS size never needs the intrinsic
            // axis and must not inherit its unknown reason.
            let width_auto =
                css_size_auto_with_pending(&style, sm::StyleProperty::Width) == Some(true);
            let height_auto =
                css_size_auto_with_pending(&style, sm::StyleProperty::Height) == Some(true);
            if width_auto || height_auto {
                let control = form_control_intrinsic_size(element, &style, self.env, self.measurer);
                let mut width = None;
                let mut height = None;
                if width_auto {
                    match control.width {
                        Ok(value) => width = Some(value),
                        Err(reason) => push_unresolved_once(
                            &mut style.unresolved,
                            &format!("{REPLACED_SIZE_UNKNOWN}: width: {reason}"),
                        ),
                    }
                }
                if height_auto {
                    match control.height {
                        Ok(value) => height = Some(value),
                        Err(reason) => push_unresolved_once(
                            &mut style.unresolved,
                            &format!("{REPLACED_SIZE_UNKNOWN}: height: {reason}"),
                        ),
                    }
                }
                // Even when neither axis is proven, the control keeps the existing
                // zero-box measure fallback. The missing axes remain unknown evidence;
                // they are never written as proven zero dimensions.
                Some(IntrinsicSize { width, height })
            } else {
                None
            }
        } else {
            let zoom = positive_zoom(self.env.zoom);
            replaced_intrinsic(element)
                .map(|(width, height)| IntrinsicSize::full(width * zoom, height * zoom))
        };
        if all_text || no_children || inline_group {
            let mut text = subtree_text(element.visual_children());
            if let Some(marker) = list_marker.as_ref().filter(|marker| !marker.outside) {
                text.insert_str(0, &marker.text);
            }
            let text_style = text_style(&style, self.env);
            let (items, mut inline_tokens) = if inline_group || all_text {
                inline_content_for(element.visual_children(), &style, self.env, self.measurer)
            } else {
                (Vec::new(), Vec::new())
            };
            if let Some(marker) = list_marker.as_ref() {
                inline_tokens.insert(0, list_marker_token(marker, self.measurer));
            }
            // Multi-column layout fragments these lines into column boxes whose
            // per-column breaking this pass does not model, so no strategy applies.
            let multicol = [
                sm::StyleProperty::ColumnCount,
                sm::StyleProperty::ColumnWidth,
            ]
            .iter()
            .any(|property| style.values.contains_key(property));
            if display == "block" && !multicol {
                let pretty = pretty::eligible(&style, &items, &inline_tokens);
                let balanced = !pretty && balance::eligible(&style, &items, &inline_tokens);
                if pretty || balanced {
                    for token in &mut inline_tokens {
                        token.pretty = pretty;
                        token.balance = balanced;
                    }
                }
            }
            // A requested line-break strategy that this line builder cannot apply must
            // not silently fall back to greedy geometry: Chrome would break those lines
            // differently, so the box stays unresolved with the reason. A mode that
            // never soft-wraps makes the strategy inert, and a run whose hard-break
            // segments each hold at most one word offers no break choice, so greedy
            // and balanced lines coincide there.
            if let Some(strategy) = keyword(&style.values, sm::StyleProperty::LineBreakStrategy)
                .filter(|value| matches!(*value, "balance" | "pretty"))
            {
                let wrap_allowed = !matches!(
                    keyword(&style.values, sm::StyleProperty::WhiteSpace),
                    Some("nowrap" | "pre")
                );
                let applied = inline_tokens
                    .first()
                    .is_some_and(|token| token.pretty || token.balance);
                let mut words_in_segment = 0usize;
                let break_choice_exists = inline_tokens.iter().any(|token| {
                    if token.hard_break {
                        words_in_segment = 0;
                        return false;
                    }
                    if !token.space {
                        words_in_segment += 1;
                    }
                    words_in_segment > 1
                });
                if wrap_allowed && !applied && break_choice_exists {
                    style.unresolved.push(format!(
                        "lineBreakStrategy: line-break strategy {strategy} is not supported for this inline content"
                    ));
                }
            }
            // A line box holding a replaced box of unknown size has an unknown height.
            if items.iter().enumerate().any(|(index, item)| {
                !inline_item_inside_laid_out_subtree(&items, index)
                    && item
                        .unresolved
                        .iter()
                        .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN))
            }) {
                let reason = format!("inline content: {REPLACED_SIZE_UNKNOWN}");
                if !style.unresolved.contains(&reason) {
                    style.unresolved.push(reason);
                }
            }
            let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
            // CSS 2.1 §10.6.3 and §9.4.2: a box without children lays out no line box, so a
            // non-replaced block container, flex or grid container (block-level or atomic
            // inline) has zero content size. An empty inline box keeps its font's line, a
            // list item its marker line, and `br` its line break. Replaced elements and form
            // controls have intrinsic or UA-defined content and are left as they are.
            let no_content = no_children
                && intrinsic.is_none()
                && ![
                    "br", "img", "svg", "video", "audio", "canvas", "iframe", "object", "embed",
                    "input", "textarea", "select", "button", "meter", "progress",
                ]
                .iter()
                .any(|tag| element.tag.eq_ignore_ascii_case(tag))
                && list_marker.is_none()
                && matches!(
                    display,
                    "block"
                        | "flow-root"
                        | "flex"
                        | "grid"
                        | "inline-block"
                        | "inline-flex"
                        | "inline-grid"
                );
            let node = self.leaf(
                element.id.clone(),
                "element".to_owned(),
                Some(element.tag.clone()),
                &style,
                text,
                text_style,
                intrinsic,
                items,
                inline_tokens,
                list_marker,
                align,
                parent,
            );
            if no_content && let Some(context) = self.tree.get_node_context_mut(node) {
                context.no_content = true;
            }
            self.env = parent_env;
            return vec![node];
        }
        let previous_table = if role == Some(TableRole::Table) {
            let fixed = fixed_table::tracks(element, &style, self.env);
            let columns = if fixed.is_some() {
                Vec::new()
            } else {
                measure_table_columns(element, &style, self.env, self.measurer)
            };
            Some(self.table_columns.replace(TableBuildContext {
                fixed,
                columns,
                rows: Vec::new(),
            }))
        } else {
            None
        };
        let mut children = Vec::new();
        let mut taffy_style = taffy_style(&style, self.env, &element.tag, false);
        if element.tag == "svg"
            && taffy_style.aspect_ratio.is_none()
            && let Some((natural_width, natural_height)) = intrinsic.and_then(IntrinsicSize::pair)
            && natural_width > 0.0
            && natural_height > 0.0
        {
            taffy_style.aspect_ratio = Some((natural_width / natural_height) as f32);
            if taffy_style.size.width == Dimension::auto()
                && taffy_style.size.height == Dimension::auto()
            {
                taffy_style.size.width = Dimension::length(natural_width as f32);
                taffy_style.size.height = Dimension::length(natural_height as f32);
            }
        }
        if list_marker.is_some()
            && (matches!(
                role,
                Some(
                    TableRole::Table
                        | TableRole::HeaderGroup
                        | TableRole::RowGroup
                        | TableRole::FooterGroup
                        | TableRole::Row
                )
            ) || full_line)
        {
            push_unresolved_once(
                &mut style.unresolved,
                &list_marker_geometry_entry(
                    element,
                    "markers in table or single-atomic-line layout are not modeled",
                ),
            );
            list_marker = None;
        }
        if list_marker.as_ref().is_some_and(|marker| marker.outside)
            && !flow_starts_with_inline_content(element, &style, self.env)
        {
            push_unresolved_once(
                &mut style.unresolved,
                &list_marker_geometry_entry(
                    element,
                    "outside alignment to a descendant block's first line is not modeled",
                ),
            );
            list_marker = None;
        }
        let child_parent_placeholder = None;
        self.child_item_context.resolve_row_basis(&mut taffy_style);
        self.child_item_context
            .resolve_block_minimum(&mut taffy_style, display, &element.tag);
        let previous_context = self.child_item_context;
        self.child_item_context = ItemContext::children_of(&taffy_style);
        if matches!(
            role,
            Some(
                TableRole::Table
                    | TableRole::HeaderGroup
                    | TableRole::RowGroup
                    | TableRole::FooterGroup
            )
        ) {
            children.extend(self.build_table_children(element, &style));
        } else if role == Some(TableRole::Row) || full_line {
            for child in element.visual_children() {
                children.extend(self.build_node(child, &style, child_parent_placeholder));
            }
        } else {
            children.extend(self.build_children_with_anonymous_tables(
                element,
                &style,
                list_marker.as_ref(),
            ));
        }
        self.child_item_context = previous_context;
        let mut ordered_children = children.clone();
        ordered_children.sort_by_key(|child| {
            self.records
                .iter()
                .find(|record| record.taffy == *child)
                .map(|record| record.order)
                .unwrap_or(0)
        });
        if role == Some(TableRole::Table) {
            let mut top_captions = Vec::new();
            let mut bottom_captions = Vec::new();
            let mut headers = Vec::new();
            let mut rows = Vec::new();
            let mut footers = Vec::new();
            let mut seen_header = false;
            let mut seen_footer = false;
            for child in ordered_children.drain(..) {
                match self.table_roles.get(&u64::from(child)).copied() {
                    Some(TableRole::Caption) => {
                        if self.table_caption_bottom.contains(&u64::from(child)) {
                            bottom_captions.push(child);
                        } else {
                            top_captions.push(child);
                        }
                    }
                    Some(TableRole::HeaderGroup) if !seen_header => {
                        seen_header = true;
                        headers.push(child);
                    }
                    Some(TableRole::FooterGroup) if !seen_footer => {
                        seen_footer = true;
                        footers.push(child);
                    }
                    _ => rows.push(child),
                }
            }
            ordered_children.extend(
                top_captions
                    .into_iter()
                    .chain(headers)
                    .chain(rows)
                    .chain(footers)
                    .chain(bottom_captions),
            );
        }
        let node = self
            .tree
            .new_with_children(taffy_style, &ordered_children)
            .expect("allocate element");
        if let Some(role) = role {
            self.table_roles.insert(u64::from(node), role);
            if role == TableRole::Caption && caption_side_bottom(&style) {
                self.table_caption_bottom.insert(u64::from(node));
            }
        }
        for child in &children {
            if let Some(record) = self
                .records
                .iter_mut()
                .find(|record| record.taffy == *child && record.parent.is_none())
            {
                record.parent = Some(node);
            }
        }
        let mut unresolved = style.unresolved.clone();
        if line_clamp_lines(
            &style,
            Some(
                keyword(&style.values, sm::StyleProperty::Display)
                    .unwrap_or_else(|| default_display(&element.tag)),
            ),
        )
        .is_some()
        {
            unresolved.push(LINE_CLAMP_BLOCK_CHILDREN.to_owned());
        }
        self.records.push(Record {
            model_id: element.id.clone(),
            kind: "element".to_owned(),
            tag: Some(element.tag.clone()),
            taffy: node,
            parent,
            unresolved,
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker,
            inline_align: None,
            inline_vertical_align: None,
            inline_no_wrap: false,
            translate_x: translation_lengths(&style).0,
            translate_y: translation_lengths(&style).1,
            order: number(&style.values, sm::StyleProperty::Order)
                .unwrap_or(0.0)
                .round() as i64,
            unresolved_values: style.unresolved_values.clone(),
            font_size,
            font: self.env.font,
            container_strut: fallback_inline_strut(self.env.font.lh.unwrap_or(19.2)),
            effective_zoom: self.env.zoom,
            positioned: !matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                None | Some("static")
            ),
            position: keyword(&style.values, sm::StyleProperty::Position).map(str::to_owned),
            float: physical_float_side(&style),
            transformed: matches!(
                style.values.get(&sm::StyleProperty::Transform),
                Some(sm::StyleValue::Transforms { operations }) if !operations.is_empty()
            ),
            display: Some(
                keyword(&style.values, sm::StyleProperty::Display)
                    .unwrap_or_else(|| default_display(&element.tag))
                    .to_owned(),
            ),
            break_inside: keyword(&style.values, sm::StyleProperty::BreakInside).map(str::to_owned),
            column_span: keyword(&style.values, sm::StyleProperty::ColumnSpan).map(str::to_owned),
            column_count: number(&style.values, sm::StyleProperty::ColumnCount),
            column_width: computed_lengths_px(
                &style.values,
                sm::StyleProperty::ColumnWidth,
                self.env,
                font_size,
            ),
            column_fill: keyword(&style.values, sm::StyleProperty::ColumnFill).map(str::to_owned),
            column_gap: computed_lengths_px(
                &style.values,
                sm::StyleProperty::ColumnGap,
                self.env,
                font_size,
            )
            .or_else(|| {
                computed_lengths_px(&style.values, sm::StyleProperty::Gap, self.env, font_size)
            })
            .or(Some(font_size)),
            width_auto: css_size_auto_with_pending(&style, sm::StyleProperty::Width),
            height_auto: css_size_auto_with_pending(&style, sm::StyleProperty::Height),
            percentage_height_basis: height_basis_uses_percentage(&style.values),
            border_box: keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box"),
            overflow_x: keyword(&style.values, sm::StyleProperty::OverflowX).map(str::to_owned),
            overflow_y: keyword(&style.values, sm::StyleProperty::OverflowY).map(str::to_owned),
            container_type: keyword(&style.values, sm::StyleProperty::ContainerType)
                .map(str::to_owned),
            container_type_unknown: style
                .unresolved_values
                .contains_key(&sm::StyleProperty::ContainerType),
            overrides: style_override_facts(&style),
            max_lines: None,
            block_ellipsis: false,
        });
        if role == Some(TableRole::Row)
            && let Some(table_context) = self.table_columns.as_mut()
        {
            table_context.rows.push(node);
        }
        if role == Some(TableRole::Table)
            && let Some(context) = self.table_columns.take()
        {
            self.tables.push(TableLayoutPlan {
                fixed: context.fixed,
                table: node,
                rows: context.rows,
                columns: context.columns,
            });
        }
        if let Some(previous) = previous_table {
            self.table_columns = previous;
        }
        self.env = parent_env;
        vec![node]
    }
}

#[derive(Clone, Copy, Debug)]
struct InlineStrut {
    ascent: f64,
    descent: f64,
}

fn fallback_inline_strut(line_height: f64) -> InlineStrut {
    InlineStrut {
        ascent: line_height * 0.8,
        descent: line_height * 0.2,
    }
}

/// Metrics of the zero-width strut every block container line box starts with. CSS
/// distributes leading over the first available font's independently rounded ascent
/// and descent; shaped fallback glyphs of later content never change that strut.
fn inline_strut_metrics(
    style: &TextStyle,
    normal_line_height: Option<f64>,
    measurer: &mut dyn TextMeasurer,
) -> InlineStrut {
    let line_height = container_fallback_line_height(style, normal_line_height);
    let natural_style = TextStyle {
        line_height: None,
        ..style.clone()
    };
    let metrics =
        if let Some((ascent, descent)) = measurer.first_available_font_metrics(&natural_style) {
            (ascent.round(), descent.round())
        } else {
            let probe = measurer.measure(" ", &natural_style, None);
            measurer
                .shaped_font_metrics(" ", &natural_style)
                .unwrap_or((probe.ascent, (probe.height - probe.ascent).max(0.0)))
        };
    if !metrics.0.is_finite() || !metrics.1.is_finite() {
        return fallback_inline_strut(line_height);
    }
    let (ascent, descent) = inline_leading_metrics(metrics.0, metrics.1, line_height);
    InlineStrut { ascent, descent }
}

#[derive(Clone, Debug)]
struct InlineLineEntry {
    token: Option<usize>,
    width: f64,
}

#[derive(Clone, Debug)]
struct InlineLine {
    entries: Vec<InlineLineEntry>,
    indent: f64,
    x: f64,
    y: f64,
    available_width: f64,
    width: f64,
    line_height: f64,
    baseline: f64,
    strut_line: bool,
}

fn line_slot(floats: &[FloatRect], content_width: f64, top: f64, height: f64) -> (f64, f64) {
    if floats.is_empty() || !content_width.is_finite() {
        return (0.0, content_width);
    }
    let bottom = top + height.max(0.0);
    let mut left_edge: f64 = 0.0;
    let mut right_edge = content_width;
    for float in floats {
        let overlaps = float.top < bottom && float.bottom > top;
        if !overlaps {
            continue;
        }
        if float.right <= 0.0 || float.left >= content_width {
            continue;
        }
        if float.left_float {
            left_edge = left_edge.max(float.right);
        } else {
            right_edge = right_edge.min(float.left);
        }
    }
    (left_edge, (right_edge - left_edge).max(0.0))
}

/// CSS 2.1 §9.5: when a shortened line box is too small for any content, move its top
/// below float bottom edges until the first token fits (or only an unbreakably wide token
/// remains, which overflows even without floats).
fn shifted_line_slot(
    floats: &[FloatRect],
    content_width: f64,
    mut top: f64,
    height: f64,
    needed_width: f64,
) -> (f64, f64, f64) {
    if floats.is_empty() || !content_width.is_finite() {
        return (top, 0.0, content_width);
    }
    for _ in 0..64 {
        let (left, width) = line_slot(floats, content_width, top, height);
        if width + 0.01 >= needed_width || needed_width > content_width + 0.01 {
            return (top, left, width);
        }
        let bottom = top + height.max(0.0);
        let mut next_bottom = f64::INFINITY;
        for float in floats {
            let vertically_active = float.top < bottom && float.bottom > top;
            let horizontally_relevant = float.right > 0.0 && float.left < content_width;
            if vertically_active && horizontally_relevant && float.bottom > top + 0.01 {
                next_bottom = next_bottom.min(float.bottom);
            }
        }
        if !next_bottom.is_finite() || next_bottom <= top + 0.01 {
            return (top, left, width);
        }
        top = next_bottom;
    }
    let (left, width) = line_slot(floats, content_width, top, height);
    (top, left, width)
}

fn inline_token_has_outside_marker(token: &InlineToken) -> bool {
    token
        .segments
        .iter()
        .any(|segment| segment.list_marker && segment.width.abs() <= 0.001)
}

#[derive(Clone, Copy, Debug)]
struct InlineEntryMetrics {
    height: f64,
    ascent: f64,
    descent: f64,
    strut_line: bool,
}

fn inline_entries_line_metrics(
    entries: &[InlineLineEntry],
    tokens: &[InlineToken],
    fallback_line_height: f64,
    strut: Option<InlineStrut>,
) -> InlineEntryMetrics {
    let has_outside_marker = entries.iter().any(|entry| {
        entry
            .token
            .is_some_and(|token_index| inline_token_has_outside_marker(&tokens[token_index]))
    });
    let mut ascent = 0.0f64;
    let mut descent = 0.0f64;
    let mut has_content = false;
    if has_outside_marker {
        let strut = strut.unwrap_or_else(|| fallback_inline_strut(fallback_line_height));
        ascent = strut.ascent;
        descent = strut.descent;
        has_content = true;
    }
    for entry in entries {
        let Some(token_index) = entry.token else {
            continue;
        };
        for segment in &tokens[token_index].segments {
            let outside_marker = segment.list_marker && segment.width.abs() <= 0.001;
            if has_outside_marker {
                ascent = ascent.max(segment.layout_ascent);
                if !outside_marker {
                    descent = descent.max(segment.layout_descent);
                }
            } else {
                ascent = ascent.max(segment.layout_ascent);
                descent = descent.max(segment.layout_descent);
            }
            has_content = true;
        }
    }
    if has_outside_marker {
        InlineEntryMetrics {
            height: ascent + descent,
            ascent,
            descent,
            strut_line: true,
        }
    } else {
        InlineEntryMetrics {
            height: if has_content {
                (ascent + descent).max(fallback_line_height)
            } else {
                fallback_line_height
            },
            ascent,
            descent,
            strut_line: false,
        }
    }
}

fn indented_line_slot(x: f64, limit: f64, indent: f64) -> (f64, f64) {
    (x + indent, (limit - indent).max(0.0))
}

#[allow(unused_assignments)]
#[cfg(test)]
fn layout_inline_tokens(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
) -> Vec<InlineLine> {
    layout_inline_tokens_with_indent(
        tokens,
        width_limit,
        no_wrap,
        fallback_line_height,
        floats,
        0.0,
        None,
    )
}

#[allow(unused_assignments)]
fn layout_inline_tokens_with_indent(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
    first_line_indent: f64,
    strut: Option<InlineStrut>,
) -> Vec<InlineLine> {
    if tokens.is_empty() {
        return Vec::new();
    }
    let unlimited = no_wrap || width_limit.is_none_or(|width| !width.is_finite());
    let content_width = width_limit.unwrap_or(f64::INFINITY);
    let mut lines: Vec<InlineLine> = Vec::new();
    let mut entries: Vec<InlineLineEntry> = Vec::new();
    let mut line_width = 0.0;
    let mut line_height = fallback_line_height;
    let mut line_y = 0.0;
    let (mut line_x, mut limit) = if unlimited {
        indented_line_slot(0.0, f64::INFINITY, first_line_indent)
    } else {
        let (x, limit) = line_slot(floats, content_width, line_y, fallback_line_height);
        indented_line_slot(x, limit, first_line_indent)
    };
    let mut pending_space = 0.0;
    let mut pending_space_token = None::<usize>;

    #[allow(clippy::too_many_arguments)]
    fn finish_line(
        lines: &mut Vec<InlineLine>,
        entries: &mut Vec<InlineLineEntry>,
        width: &mut f64,
        line_height: &mut f64,
        fallback_line_height: f64,
        tokens: &[InlineToken],
        line_x: f64,
        limit: f64,
        line_y: &mut f64,
        first_line_indent: f64,
        strut: Option<InlineStrut>,
    ) {
        if !entries.is_empty() {
            let metrics = inline_entries_line_metrics(entries, tokens, fallback_line_height, strut);
            let height = if metrics.strut_line {
                metrics.height
            } else {
                (*line_height).max(metrics.height)
            };
            let baseline = if metrics.strut_line {
                metrics.ascent
            } else {
                (height - metrics.ascent - metrics.descent).max(0.0) / 2.0 + metrics.ascent
            };
            lines.push(InlineLine {
                entries: std::mem::take(entries),
                indent: if lines.is_empty() {
                    first_line_indent
                } else {
                    0.0
                },
                x: line_x,
                y: *line_y,
                available_width: limit,
                width: *width,
                line_height: height,
                baseline,
                strut_line: metrics.strut_line,
            });
            *line_y += height;
        }
        *width = 0.0;
        *line_height = fallback_line_height;
    }

    macro_rules! close_line {
        ($soft:expr) => {{
            // A preserved pre-wrap sequence breaks after its last space or
            // tab. Keep the fragments and exclude their hanging advances
            // from alignment and the width of a soft-wrapped line.
            if $soft || line_width > limit {
                for entry in entries.iter().rev() {
                    if !entry.token.is_some_and(|i| tokens[i].pre_wrap_space()) {
                        break;
                    }
                    line_width -= entry.width;
                }
                line_width = line_width.max(0.0);
            }
            finish_line(
                &mut lines,
                &mut entries,
                &mut line_width,
                &mut line_height,
                fallback_line_height,
                tokens,
                line_x,
                limit,
                &mut line_y,
                first_line_indent,
                strut,
            );
            if !unlimited {
                let (x, slot_limit) =
                    line_slot(floats, content_width, line_y, fallback_line_height);
                (line_x, limit) = if lines.is_empty() {
                    indented_line_slot(x, slot_limit, first_line_indent)
                } else {
                    (x, slot_limit)
                };
            }
        }};
    }

    let mut segment_start = 0;
    let pretty = !unlimited && floats.is_empty() && tokens[0].pretty;
    let balance = !unlimited && floats.is_empty() && tokens[0].balance;
    for (index, token) in tokens.iter().enumerate() {
        if token.hard_break {
            // Leading and consecutive breaks each terminate a line, even
            // if it contains no text. A trailing break starts no extra line.
            if entries.is_empty() {
                entries.push(InlineLineEntry {
                    token: None,
                    width: 0.0,
                });
            }
            close_line!(false);
            if pretty || balance {
                if pretty {
                    pretty::finish(
                        &mut lines[segment_start..],
                        tokens,
                        fallback_line_height,
                        strut,
                    );
                } else {
                    balance::finish(
                        &mut lines[segment_start..],
                        tokens,
                        fallback_line_height,
                        strut,
                    );
                }
                segment_start = lines.len();
                if let Some(last) = lines.last() {
                    line_y = last.y + last.line_height;
                }
            }
            pending_space = 0.0;
            pending_space_token = None;
            continue;
        }
        if unlimited {
            let width = token.width_at(line_width);
            entries.push(InlineLineEntry {
                token: Some(index),
                width,
            });
            line_width += width;
            line_height = line_height.max(token.line_height);
            continue;
        }
        if token.space && !token.preserved_space {
            if !entries.is_empty() {
                if pending_space == 0.0 {
                    pending_space_token = Some(index);
                }
                pending_space += token.width;
            }
            continue;
        }
        if !unlimited && entries.is_empty() {
            let probe_height = fallback_line_height.max(token.line_height);
            let shifted = shifted_line_slot(
                floats,
                content_width,
                line_y,
                probe_height,
                token.width_at(line_x),
            );
            if shifted.0 != line_y {
                line_y = shifted.0;
                line_height = fallback_line_height;
            }
            (line_x, limit) = if lines.is_empty() {
                indented_line_slot(shifted.1, shifted.2, first_line_indent)
            } else {
                (shifted.1, shifted.2)
            };
        }
        let mut space_before = if entries.is_empty() {
            0.0
        } else {
            pending_space
        };
        let mut width = token.width_at(line_x + line_width + space_before);
        if !entries.is_empty()
            && limit >= 0.0
            && !token.pre_wrap_space()
            && line_width + space_before + width > limit + 0.01
        {
            close_line!(true);
            pending_space = 0.0;
            pending_space_token = None;
            space_before = 0.0;
            width = token.width_at(line_x);
        }
        if space_before > 0.0 {
            entries.push(InlineLineEntry {
                token: pending_space_token,
                width: space_before,
            });
            line_width += space_before;
            pending_space = 0.0;
            pending_space_token = None;
        }
        entries.push(InlineLineEntry {
            token: Some(index),
            width,
        });
        line_width += width;
        line_height = line_height.max(token.line_height);
    }
    close_line!(false);
    if pretty {
        pretty::finish(
            &mut lines[segment_start..],
            tokens,
            fallback_line_height,
            strut,
        );
    } else if balance {
        balance::finish(
            &mut lines[segment_start..],
            tokens,
            fallback_line_height,
            strut,
        );
    }
    lines
}

fn measure_inline_tokens(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    min_content: bool,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
) -> (f64, f64) {
    measure_inline_tokens_with_indent(
        tokens,
        width_limit,
        min_content,
        no_wrap,
        fallback_line_height,
        floats,
        InlineMeasureOptions::default(),
        None,
    )
}

/// Optional line-shaping inputs beyond the token run and its measure: the first-line
/// indent of the block and the line-clamp limit of the block size.
#[derive(Clone, Copy, Default)]
struct InlineMeasureOptions {
    first_line_indent: f64,
    max_lines: Option<usize>,
}

/// Inline sizes always count every line box: Chrome 158 sizes a shrink-to-fit clamped
/// box from all of its content (a 1-line clamp of `aa<br>bbbbbbbbbb` is as wide as the
/// suppressed second line). Only the block size stops at the clamp point.
fn measure_inline_tokens_with_indent(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    min_content: bool,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
    options: InlineMeasureOptions,
    strut: Option<InlineStrut>,
) -> (f64, f64) {
    let InlineMeasureOptions {
        first_line_indent,
        max_lines,
    } = options;
    if tokens.is_empty() {
        return (0.0, 0.0);
    }
    if min_content && !no_wrap {
        // Compressible replaced boxes with percentage sizes contribute zero to min-content
        // (CSS Sizing 3 §5.2.2).
        let fitted = fit_replaced_tokens(tokens, Some(0.0));
        let width = fitted
            .iter()
            .filter(|token| !token.space || token.preserved_space)
            .map(|token| anywhere_min_width(token).unwrap_or(token.width))
            .fold(0.0f64, f64::max);
        return measure_inline_tokens_with_indent(
            tokens,
            Some(width),
            false,
            false,
            fallback_line_height,
            &[],
            options,
            strut,
        );
    }
    let tokens = prepare_inline_tokens(tokens, width_limit, no_wrap, floats);
    let lines = layout_inline_tokens_with_indent(
        &tokens,
        width_limit,
        no_wrap,
        fallback_line_height,
        floats,
        first_line_indent,
        strut,
    );
    let width = lines
        .iter()
        .map(|line| line.width + line.indent)
        .fold(0.0f64, f64::max);
    (width, clamped_lines_height(&lines, max_lines))
}

#[cfg(test)]
fn inline_item_bounds(
    tokens: &[InlineToken],
    item_count: usize,
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> Vec<Option<(f64, f64, f64, f64)>> {
    inline_item_bounds_impl(
        tokens,
        None,
        item_count,
        width,
        container_line_height,
        align,
        no_wrap,
        floats,
        0.0,
        None,
    )
}

fn inline_item_bounds_with_items_and_indent(
    tokens: &[InlineToken],
    items: &[InlineItem],
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
    first_line_indent: f64,
    strut: Option<InlineStrut>,
) -> Vec<Option<(f64, f64, f64, f64)>> {
    inline_item_bounds_impl(
        tokens,
        Some(items),
        items.len(),
        width,
        container_line_height,
        align,
        no_wrap,
        floats,
        first_line_indent,
        strut,
    )
}

fn inline_item_bounds_impl(
    tokens: &[InlineToken],
    items: Option<&[InlineItem]>,
    item_count: usize,
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
    first_line_indent: f64,
    strut: Option<InlineStrut>,
) -> Vec<Option<(f64, f64, f64, f64)>> {
    let tokens = prepare_inline_tokens(tokens, Some(width), no_wrap, floats);
    let tokens = tokens.as_ref();
    let lines = layout_inline_tokens_with_indent(
        tokens,
        Some(width),
        no_wrap,
        container_line_height,
        floats,
        first_line_indent,
        strut,
    );
    let mut bounds = vec![None::<(f64, f64, f64, f64)>; item_count];
    for line in &lines {
        let line_y = line.y;
        let line_baseline = line_y + line.baseline;
        let available_width = if line.available_width.is_finite() {
            line.available_width
        } else {
            width.max(0.0)
        };
        let mut cursor = line.x
            + match align {
                Some("center") | Some("-webkit-center") => (available_width - line.width) / 2.0,
                Some("right") | Some("end") | Some("-webkit-right") => available_width - line.width,
                _ => 0.0,
            };
        if line.indent >= 0.0 {
            cursor = cursor.max(0.0);
        }
        for entry in &line.entries {
            if let Some(token_index) = entry.token {
                let token = &tokens[token_index];
                let mut segment_x = cursor;
                let baseline_replaced = token
                    .replaced
                    .is_some_and(|replaced| replaced.strut.is_some());
                for segment in &token.segments {
                    if let Some(item) = segment.item {
                        let baseline_atomic = segment.item.is_some_and(|item| {
                            items.is_some_and(|items| {
                                items[item].atomic
                                    && (items[item].margin_top != 0.0
                                        || items[item].margin_bottom != 0.0)
                                    && matches!(
                                        items[item].vertical_align.as_deref(),
                                        None | Some("baseline")
                                    )
                            })
                        });
                        // CSS2 §10.6.1: a baseline-aligned non-replaced inline box's
                        // border box is its first-available-font content area — the
                        // independently rounded ascent and descent — plus its vertical
                        // padding and border, with the content top on the line baseline
                        // minus the rounded ascent. Fallback glyph faces and the line
                        // height never count toward it.
                        let inline_content_area = items
                            .map(|items| &items[item])
                            .filter(|entry| {
                                !entry.atomic
                                    && matches!(
                                        entry.vertical_align.as_deref(),
                                        None | Some("baseline")
                                    )
                            })
                            .and_then(|entry| entry.content_area.map(|area| (entry, area)));
                        let (segment_y, bottom) =
                            if let Some((inline, (content_ascent, content_descent))) =
                                inline_content_area
                            {
                                let top = line_baseline - content_ascent - inline.vertical_start;
                                (
                                    top,
                                    top + content_ascent + content_descent + inline.vertical_extras,
                                )
                            } else {
                                let segment_y = if baseline_replaced || baseline_atomic {
                                    line_baseline - segment.layout_ascent
                                } else {
                                    line_y + (line.line_height - segment.height).max(0.0) / 2.0
                                };
                                (segment_y, segment_y + segment.height)
                            };
                        if let Some(fixed_width) = items.and_then(|items| {
                            items[item].border_box_width.filter(|_| items[item].atomic)
                        }) {
                            bounds[item] = Some(match bounds[item] {
                                Some((x, y, right, old_bottom)) => {
                                    (x, y.min(segment_y), right, old_bottom.max(bottom))
                                }
                                None => (segment_x, segment_y, segment_x + fixed_width, bottom),
                            });
                        } else {
                            let right = segment_x + token.segment_width(segment, entry);
                            bounds[item] = Some(match bounds[item] {
                                Some((x, y, old_right, old_bottom)) => (
                                    x.min(segment_x),
                                    y.min(segment_y),
                                    old_right.max(right),
                                    old_bottom.max(bottom),
                                ),
                                None => (segment_x, segment_y, right, bottom),
                            });
                        }
                    }
                    segment_x += token.segment_width(segment, entry);
                }
            }
            cursor += entry.width;
        }
    }
    // A nested atomic box whose height was resolved from a percentage keeps that border-box
    // height. In a cross-start flex line it starts at the container's content edge;
    // otherwise it stays centred on its own line content, as other nested boxes are.
    if let Some(items) = items {
        for index in 0..items.len().min(bounds.len()) {
            let item = &items[index];
            let Some((height, cross_start)) = item.resolved_percent_height else {
                continue;
            };
            let Some((x, y, right, bottom)) = bounds[index] else {
                continue;
            };
            let container_top = item
                .container
                .filter(|_| cross_start)
                .and_then(|container| {
                    bounds[container].map(|(_, top, _, _)| top + items[container].vertical_start)
                });
            let top = match container_top {
                Some(top) => top + item.margin_top,
                None => (y + bottom - height) / 2.0,
            };
            bounds[index] = Some((x, top, right, top + height));
        }
    }
    bounds
}

#[cfg(test)]
fn inline_text_fragments(
    tokens: &[InlineToken],
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> Vec<TextLineFragment> {
    inline_text_fragments_with_indent(
        tokens,
        width,
        container_line_height,
        align,
        no_wrap,
        floats,
        0.0,
        None,
    )
}

fn inline_text_fragments_with_indent(
    tokens: &[InlineToken],
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
    first_line_indent: f64,
    strut: Option<InlineStrut>,
) -> Vec<TextLineFragment> {
    let tokens = prepare_inline_tokens(tokens, Some(width), no_wrap, floats);
    let tokens = tokens.as_ref();
    let lines = layout_inline_tokens_with_indent(
        tokens,
        Some(width),
        no_wrap,
        container_line_height,
        floats,
        first_line_indent,
        strut,
    );
    let mut fragments = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let line_y = line.y;
        let available_width = if line.available_width.is_finite() {
            line.available_width
        } else {
            width.max(0.0)
        };
        let mut cursor = line.x
            + match align {
                Some("center") | Some("-webkit-center") => (available_width - line.width) / 2.0,
                Some("right") | Some("end") | Some("-webkit-right") => available_width - line.width,
                _ => 0.0,
            };
        if line.indent >= 0.0 {
            cursor = cursor.max(0.0);
        }
        let line_fragment_start = fragments.len();
        for entry in &line.entries {
            if let Some(token_index) = entry.token {
                let token = &tokens[token_index];
                let mut segment_x = cursor;
                for segment in &token.segments {
                    if !segment.text.is_empty() {
                        fragments.push(TextLineFragment {
                            line: line_index,
                            text: segment.text.clone(),
                            node_id: segment.node_id.clone(),
                            list_marker: segment.list_marker,
                            marker_symbol: None,
                            x: segment_x,
                            y: line_y,
                            width: token.segment_width(segment, entry),
                            height: line.line_height,
                            baseline: if line.strut_line {
                                line_y + line.baseline
                            } else {
                                line_y
                                    + (line.line_height - segment.height).max(0.0) / 2.0
                                    + segment.ascent
                            },
                            style: segment.style.clone(),
                        });
                    }
                    segment_x += token.segment_width(segment, entry);
                }
            }
            cursor += entry.width;
        }
        if fragments.len() > line_fragment_start {
            let baseline = fragments[line_fragment_start..]
                .iter()
                .map(|fragment| fragment.baseline)
                .fold(0.0f64, f64::max);
            for fragment in &mut fragments[line_fragment_start..] {
                fragment.baseline = baseline;
            }
        }
    }

    let mut merged: Vec<TextLineFragment> = Vec::new();
    for fragment in fragments {
        if let Some(last) = merged.last_mut() {
            let adjacent = (last.x + last.width - fragment.x).abs() <= 0.01;
            let same_baseline = (last.baseline - fragment.baseline).abs() <= 0.01;
            if last.line == fragment.line
                && last.node_id == fragment.node_id
                && last.list_marker == fragment.list_marker
                && last.style == fragment.style
                && (last.y - fragment.y).abs() <= 0.01
                && same_baseline
                && adjacent
            {
                let end = (last.x + last.width).max(fragment.x + fragment.width);
                last.text.push_str(&fragment.text);
                last.width = end - last.x;
                last.height = last.height.max(fragment.height);
                continue;
            }
        }
        merged.push(fragment);
    }
    merged
}

fn collect_source_text_ids(nodes: &[sm::Node], out: &mut BTreeSet<String>) {
    for node in nodes {
        match node {
            sm::Node::Text(text) => {
                out.insert(text.id.clone());
            }
            sm::Node::Element(element) => collect_source_text_ids(element.visual_children(), out),
            sm::Node::Fragment(fragment) => collect_source_text_ids(&fragment.children, out),
            _ => {}
        }
    }
}

fn translate_box_node(node: &BoxNode, dx: f64, dy: f64) -> BoxNode {
    let mut out = node.clone();
    out.x += dx;
    out.y += dy;
    out.children = out
        .children
        .iter()
        .map(|child| translate_box_node(child, dx, dy))
        .collect();
    out
}

fn append_child_box(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    child: NodeId,
    offset_x: f64,
    offset_y: f64,
    children: &BTreeMap<u64, Vec<NodeId>>,
    out: &mut Vec<BoxNode>,
) {
    let Some(record) = records.get(&u64::from(child)).copied() else {
        return;
    };
    if record.kind.starts_with("anonymous-table") {
        let layout = tree
            .layout(record.taffy)
            .expect("layout anonymous table row");
        let x = offset_x + f64::from(layout.location.x);
        let y = offset_y + f64::from(layout.location.y);
        if let Some(ids) = children.get(&u64::from(record.taffy)) {
            for grandchild in ids {
                append_child_box(records, tree, *grandchild, x, y, children, out);
            }
        }
    } else {
        out.push(absolute_box(
            records, tree, record, offset_x, offset_y, children,
        ));
    }
}

struct ListMarkerFragment {
    fragment: TextLineFragment,
    host_x: f64,
    host_y: f64,
}

fn take_list_marker_fragments(
    node: &mut BoxNode,
    owner_id: &str,
    out: &mut Vec<ListMarkerFragment>,
) {
    let mut kept = Vec::new();
    for fragment in std::mem::take(&mut node.text_lines) {
        if fragment.list_marker && fragment.node_id.as_deref() == Some(owner_id) {
            out.push(ListMarkerFragment {
                fragment,
                host_x: node.x,
                host_y: node.y,
            });
        } else {
            kept.push(fragment);
        }
    }
    node.text_lines = kept;
    for child in &mut node.children {
        take_list_marker_fragments(child, owner_id, out);
    }
}

/// Move generated marker fragments out of the list item's ordinary text lines. The
/// fragments already shaped the first line; the generated box only rehomes their paint
/// geometry, so line breaking and principal-box height are not recomputed here.
fn finish_list_marker_box(out: &mut BoxNode, marker: &PreparedListMarker) {
    let mut fragments = Vec::new();
    take_list_marker_fragments(out, &marker.owner_id, &mut fragments);
    if fragments.is_empty() {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: marker line box was not laid out",
        );
        return;
    }
    fragments.sort_by(|a, b| {
        (
            a.fragment.line,
            a.host_y + a.fragment.y,
            a.host_x + a.fragment.x,
        )
            .partial_cmp(&(
                b.fragment.line,
                b.host_y + b.fragment.y,
                b.host_x + b.fragment.x,
            ))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let first_line = fragments[0].fragment.line;
    if fragments
        .iter()
        .any(|part| part.fragment.line != first_line)
    {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: fragmented multi-line marker boxes are not modeled",
        );
    }
    fragments.retain(|part| part.fragment.line == first_line);
    let first_baseline = fragments
        .iter()
        .map(|part| part.host_y + part.fragment.baseline)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_x = fragments
        .iter()
        .map(|part| part.host_x + part.fragment.x)
        .fold(f64::INFINITY, f64::min);
    let (height, box_ascent) = if marker.outside {
        (marker.line_height, marker.line_ascent)
    } else {
        (
            marker.content_ascent + marker.content_descent,
            marker.content_ascent,
        )
    };
    let width = marker.width;
    if !width.is_finite() || !height.is_finite() {
        push_unresolved_once(
            &mut out.unresolved,
            "listStyleType: list marker geometry: marker box size is not finite",
        );
        return;
    }
    let box_x = min_x + marker.margin_start;
    let box_y = first_baseline - box_ascent;
    let mut text_lines = Vec::new();
    let mut symbol = marker.symbol.clone();
    for mut part in fragments {
        let absolute_x = part.host_x + part.fragment.x;
        part.fragment.line = 0;
        part.fragment.x = if marker.outside {
            // An outside marker's inline advance is zero. Its text content starts at the
            // marker box's content edge, not at the line cursor where the zero-width
            // token influenced the host line.
            0.0
        } else {
            absolute_x - box_x
        };
        part.fragment.y = 0.0;
        part.fragment.width = width;
        part.fragment.height = height;
        part.fragment.baseline = box_ascent;
        part.fragment.marker_symbol = symbol.take();
        text_lines.push(part.fragment);
    }
    out.children.insert(
        0,
        BoxNode {
            id: format!("{}::marker", out.id),
            kind: "list-marker".to_owned(),
            tag: None,
            x: box_x,
            y: box_y,
            width,
            height,
            border: EdgeSizes::default(),
            padding: EdgeSizes::default(),
            unresolved: Vec::new(),
            text_lines,
            block_ellipsis: None,
            children: Vec::new(),
        },
    );
}

fn absolute_box(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    record: &Record,
    offset_x: f64,
    offset_y: f64,
    children: &BTreeMap<u64, Vec<NodeId>>,
) -> BoxNode {
    let layout = tree.layout(record.taffy).expect("layout recorded node");
    let width = f64::from(layout.size.width);
    let height = f64::from(layout.size.height);
    let mut x = offset_x + f64::from(layout.location.x);
    let mut y = offset_y + f64::from(layout.location.y);
    if let Some(length) = &record.translate_x
        && let Some(px) = crate::style::length_px_public(length, 16.0, width)
    {
        x += px;
    }
    if let Some(length) = &record.translate_y
        && let Some(px) = crate::style::length_px_public(length, 16.0, height)
    {
        y += px;
    }
    let mut out = BoxNode {
        id: record.model_id.clone(),
        kind: record.kind.clone(),
        tag: record.tag.clone(),
        x,
        y,
        width,
        height,
        border: EdgeSizes {
            left: f64::from(layout.border.left),
            top: f64::from(layout.border.top),
            right: f64::from(layout.border.right),
            bottom: f64::from(layout.border.bottom),
        },
        padding: EdgeSizes {
            left: f64::from(layout.padding.left),
            top: f64::from(layout.padding.top),
            right: f64::from(layout.padding.right),
            bottom: f64::from(layout.padding.bottom),
        },
        unresolved: record.unresolved.clone(),
        text_lines: Vec::new(),
        block_ellipsis: None,
        children: Vec::new(),
    };
    if let Some(ids) = children.get(&u64::from(record.taffy)) {
        for child in ids {
            append_child_box(records, tree, *child, x, y, children, &mut out.children);
        }
    }
    if !record.inline_tokens.is_empty() {
        let border_left = f64::from(layout.border.left);
        let border_top = f64::from(layout.border.top);
        let padding_left = f64::from(layout.padding.left);
        let padding_top = f64::from(layout.padding.top);
        let content_x = x + border_left + padding_left;
        let content_y = y + border_top + padding_top;
        let content_width = (out.width
            - border_left
            - f64::from(layout.border.right)
            - padding_left
            - f64::from(layout.padding.right))
        .max(0.0);
        let container_line_height = record
            .inline_tokens
            .iter()
            .map(|token| token.line_height)
            .fold(0.0f64, f64::max);
        let content_height = (out.height
            - border_top
            - f64::from(layout.border.bottom)
            - padding_top
            - f64::from(layout.padding.bottom))
        .max(0.0);
        let fragment_x = border_left + padding_left;
        let fragment_y = border_top + padding_top;
        let first_line_indent = tree
            .get_node_context(record.taffy)
            .and_then(|context| {
                context
                    .text_indent
                    .as_ref()
                    .and_then(|indent| indent.px(Some(content_width), false))
            })
            .unwrap_or(0.0);
        let text_lines = inline_text_fragments_with_indent(
            &record.inline_tokens,
            content_width,
            container_line_height,
            record.inline_align.as_deref(),
            record.inline_no_wrap,
            tree.get_node_context(record.taffy)
                .map(|context| context.float_rects.as_slice())
                .unwrap_or(&[]),
            first_line_indent,
            Some(record.container_strut),
        );
        let mut laid_out_text_ids = BTreeSet::new();
        for item in &record.inline_items {
            if let Some(subtree) = item.subtree.as_ref()
                && subtree.root.is_some()
            {
                collect_source_text_ids(&subtree.element.visual_children(), &mut laid_out_text_ids);
            }
        }
        let text_lines: Vec<_> = text_lines
            .into_iter()
            .filter(|fragment| {
                fragment
                    .node_id
                    .as_ref()
                    .is_none_or(|id| !laid_out_text_ids.contains(id))
            })
            .collect();
        let text_height = text_lines
            .iter()
            .map(|fragment| fragment.y + fragment.height)
            .fold(0.0f64, f64::max);
        let free_height = (content_height - text_height).max(0.0);
        let vertical_shift = match record.inline_vertical_align.as_deref() {
            Some("center") => free_height / 2.0,
            Some("end") | Some("flex-end") => free_height,
            _ => 0.0,
        };
        out.text_lines = text_lines
            .into_iter()
            .map(|mut fragment| {
                fragment.x += fragment_x;
                fragment.y += fragment_y + vertical_shift;
                fragment.baseline += fragment_y + vertical_shift;
                fragment
            })
            .collect();
        if let Some(limit) = record.max_lines {
            // CSS Overflow 4 §line-clamp-containers: line boxes after the clamp point are
            // visually suppressed. With `limit` or fewer lines there is no clamp point.
            let clamped = out.text_lines.iter().any(|fragment| fragment.line >= limit);
            out.text_lines.retain(|fragment| fragment.line < limit);
            if clamped && record.block_ellipsis {
                out.block_ellipsis =
                    block_ellipsis_anchor(&out.text_lines, limit, fragment_x + content_width);
            }
        }
        if !record.inline_items.is_empty() {
            let bounds = inline_item_bounds_with_items_and_indent(
                &record.inline_tokens,
                &record.inline_items,
                content_width,
                container_line_height,
                record.inline_align.as_deref(),
                record.inline_no_wrap,
                tree.get_node_context(record.taffy)
                    .map(|context| context.float_rects.as_slice())
                    .unwrap_or(&[]),
                first_line_indent,
                Some(record.container_strut),
            );
            for (index, item) in record.inline_items.iter().enumerate() {
                if inline_item_inside_laid_out_subtree(&record.inline_items, index) {
                    continue;
                }
                if let Some((left, top, right, bottom)) = bounds.get(index).copied().flatten() {
                    let x = content_x + left;
                    let y = content_y + top;
                    let mut item_box = BoxNode {
                        id: item.id.clone(),
                        kind: "element".to_owned(),
                        tag: item.tag.clone(),
                        x,
                        y,
                        width: right - left,
                        height: bottom - top,
                        border: EdgeSizes::default(),
                        padding: EdgeSizes::default(),
                        unresolved: item.unresolved.clone(),
                        text_lines: Vec::new(),
                        block_ellipsis: None,
                        children: Vec::new(),
                    };
                    if let Some(subtree) = &item.subtree
                        && let Some(root) = &subtree.root
                    {
                        item_box.border = root.border;
                        item_box.padding = root.padding;
                        // The nested layout owns the atomic element's flow geometry. If it
                        // resolved a calc that the parent-line probe had only recorded as
                        // pending, do not keep that stale evidence beside the proven result.
                        item_box.unresolved.retain(|entry| {
                            !pending_calc_length_evidence(entry)
                                || root.unresolved.iter().any(|nested| nested == entry)
                        });
                        for reason in &root.unresolved {
                            if !item_box.unresolved.contains(reason) {
                                item_box.unresolved.push(reason.clone());
                            }
                        }
                        if (item_box.width - root.width).abs() > 0.01
                            || (item_box.height - root.height).abs() > 0.01
                        {
                            let reason = "inline atomic contents: line-box size differs from independent layout".to_owned();
                            if !item_box.unresolved.contains(&reason) {
                                item_box.unresolved.push(reason);
                            }
                        }
                        let placed = translate_box_node(root, x - root.x, y - root.y);
                        item_box.text_lines = placed.text_lines;
                        item_box.children = placed.children;
                    }
                    out.children.push(item_box);
                }
            }
        }
    }
    if let Some(marker) = &record.list_marker {
        finish_list_marker_box(&mut out, marker);
    }
    out
}

fn measure_block_cell(
    tree: &mut TaffyTree<LeafContext>,
    cell: NodeId,
    measurer: &mut dyn TextMeasurer,
) -> Result<TableColumnMeasure, LayoutError> {
    // Intrinsic flex sizing uses a scroll item's basis directly. A definite
    // minimum still constrains its contribution. Clamp only for the probes:
    // changing the basis during final layout would redistribute free space.
    let mut restore = Vec::new();
    let mut pending = vec![cell];
    while let Some(parent) = pending.pop() {
        let row = ItemContext::children_of(tree.style(parent)?) == ItemContext::FlexRow;
        for child in tree.children(parent)? {
            let style = tree.style(child)?;
            if matches!(style.position, Position::Absolute | Position::Fixed) {
                continue;
            }
            if row
                && (style.overflow.x.is_scroll_container()
                    || style.overflow.y.is_scroll_container())
                && let Some(minimum) = Dimension::from(style.min_size.width).into_option()
                && style
                    .flex_basis
                    .into_option()
                    .is_some_and(|basis| basis < minimum)
            {
                let mut probe = style.clone();
                probe.flex_basis = Dimension::length(minimum);
                restore.push((child, style.clone()));
                tree.set_style(child, probe)?;
            }
            if tree.child_count(child) > 0 {
                pending.push(child);
            }
        }
    }
    let mut measure = |width| -> Result<f64, LayoutError> {
        compute_tree_layout(
            tree,
            cell,
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            measurer,
        )?;
        Ok(f64::from(tree.layout(cell)?.size.width))
    };
    let min_content = measure(AvailableSpace::MinContent)?;
    let max_content = measure(AvailableSpace::MaxContent)?.max(min_content);
    for (child, style) in restore {
        tree.set_style(child, style)?;
    }
    Ok(TableColumnMeasure {
        min_content,
        max_content,
    })
}

impl Builder<'_> {
    fn prepare_table_columns(&mut self) -> Result<(), LayoutError> {
        // Plans are recorded inside out. A nested table must have its tracks
        // before it contributes to its containing cell.
        for plan in &mut self.tables {
            if let Some(fixed) = &plan.fixed {
                fixed.prepare(&mut self.tree, &plan.rows)?;
                continue;
            }
            if plan.columns.is_empty() {
                continue;
            }
            for &row in &plan.rows {
                let children = self.tree.children(row)?;
                let cells = children
                    .into_iter()
                    .filter(|id| self.table_roles.get(&u64::from(*id)) == Some(&TableRole::Cell));
                for (column, cell) in plan.columns.iter_mut().zip(cells) {
                    if self.tree.child_count(cell) == 0 {
                        continue;
                    }
                    let measured = measure_block_cell(&mut self.tree, cell, self.measurer)?;
                    column.min_content = column.min_content.max(measured.min_content);
                    column.max_content = column.max_content.max(measured.max_content);
                }
            }
            let tracks: Vec<taffy::GridTemplateComponent<String>> = plan
                .columns
                .iter()
                .map(|column| {
                    minmax(
                        MinTrackSizingFunction::length(column.min_content as f32),
                        MaxTrackSizingFunction::fr(column.max_content as f32),
                    )
                })
                .collect();
            for &row in &plan.rows {
                let mut style = self.tree.style(row)?.clone();
                style.grid_template_columns.clone_from(&tracks);
                self.tree.set_style(row, style)?;
            }
        }
        Ok(())
    }
}

fn automatic_table_column_widths(
    columns: &[TableColumnMeasure],
    assignable_width: f64,
) -> Vec<f64> {
    let minimum_sum: f64 = columns.iter().map(|column| column.min_content).sum();
    let maximum_sum: f64 = columns.iter().map(|column| column.max_content).sum();
    if maximum_sum == 0.0 && !columns.is_empty() {
        return vec![assignable_width / columns.len() as f64; columns.len()];
    }
    if assignable_width <= minimum_sum {
        return columns.iter().map(|column| column.min_content).collect();
    }
    if assignable_width < maximum_sum {
        let interpolate = (assignable_width - minimum_sum) / (maximum_sum - minimum_sum);
        return columns
            .iter()
            .map(|column| {
                column.min_content + (column.max_content - column.min_content) * interpolate
            })
            .collect();
    }
    let excess = assignable_width - maximum_sum;
    columns
        .iter()
        .map(|column| column.max_content + excess * column.max_content / maximum_sum)
        .collect()
}

fn apply_table_widths(
    tree: &mut TaffyTree<LeafContext>,
    plans: &[TableLayoutPlan],
) -> Result<(), LayoutError> {
    for plan in plans {
        let table_layout = tree
            .layout(plan.table)
            .map_err(|error| LayoutError(error.to_string()))?;
        let assignable_width = (f64::from(table_layout.size.width)
            - f64::from(table_layout.border.left)
            - f64::from(table_layout.border.right)
            - f64::from(table_layout.padding.left)
            - f64::from(table_layout.padding.right))
        .max(0.0);
        // Resolve the author's minimum (including percentages) in the first
        // layout. Only raise a table that actually undershoots its grid.
        let minimum: f64 = match &plan.fixed {
            Some(fixed) => fixed.minimum(),
            None => plan.columns.iter().map(|column| column.min_content).sum(),
        };
        if minimum > assignable_width {
            let mut style = tree.style(plan.table)?.clone();
            let insets = if style.box_sizing == BoxSizing::BorderBox {
                f64::from(table_layout.size.width) - assignable_width
            } else {
                0.0
            };
            style.min_size.width = LengthPercentageAuto::length((minimum + insets) as f32);
            tree.set_style(plan.table, style)?;
        }
        let widths = match &plan.fixed {
            Some(fixed) => fixed.widths(assignable_width),
            None => automatic_table_column_widths(&plan.columns, assignable_width),
        };
        for row in &plan.rows {
            let mut style = tree
                .style(*row)
                .cloned()
                .map_err(|error| LayoutError(error.to_string()))?;
            style.grid_template_columns = widths
                .iter()
                .map(|width| {
                    taffy::GridTemplateComponent::Single(taffy::style_helpers::length(*width))
                })
                .collect();
            tree.set_style(*row, style)
                .map_err(|error| LayoutError(error.to_string()))?;
        }
    }
    Ok(())
}

// Atomic inline containers are measured before the parent line's containing
// width is known. Replay their independent formatting context with the used
// inline containing width, then measure the parent line again. This is the
// same shrink-to-fit/percentage basis CSS gives the atomic box; viewport units
// still come from the original layout environment.
fn replay_inline_atomic_contexts(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        element: sm::Element,
        inherited: ComputedStyle,
        env: LayoutEnvironment,
        display: String,
        width_basis: f64,
        fallback_width: Option<f64>,
    }

    let mut converged = false;
    for _pass in 0..6 {
        let mut jobs = Vec::new();
        for (record_index, record) in builder.records.iter().enumerate() {
            if !record.inline_items.iter().enumerate().any(|(index, item)| {
                item.subtree
                    .as_ref()
                    .is_some_and(|subtree| subtree.root.is_some())
                    && !inline_item_inside_laid_out_subtree(&record.inline_items, index)
            }) {
                continue;
            }
            let layout = builder
                .tree
                .layout(record.taffy)
                .map_err(|error| LayoutError(error.to_string()))?;
            let content_width = (f64::from(layout.size.width)
                - f64::from(layout.border.left)
                - f64::from(layout.border.right)
                - f64::from(layout.padding.left)
                - f64::from(layout.padding.right))
            .max(0.0);
            for (item_index, item) in record.inline_items.iter().enumerate() {
                if inline_item_inside_laid_out_subtree(&record.inline_items, item_index) {
                    continue;
                }
                let Some(subtree) = item.subtree.as_ref() else {
                    continue;
                };
                if subtree.root.is_none() || (subtree.width_basis - content_width).abs() <= 0.01 {
                    continue;
                }
                let mut element = subtree.element.clone();
                apply_resolved_atomic_child_heights(&mut element, &record.inline_items);
                let fallback_width = record
                    .inline_tokens
                    .iter()
                    .find(|token| {
                        token
                            .segments
                            .iter()
                            .any(|segment| segment.item == Some(item_index))
                    })
                    .map(|token| token.width.max(0.0));
                jobs.push(Job {
                    record_index,
                    item_index,
                    element,
                    inherited: subtree.inherited.clone(),
                    env: subtree.env,
                    display: item.display.clone(),
                    width_basis: content_width,
                    fallback_width,
                });
            }
        }
        if jobs.is_empty() {
            converged = true;
            break;
        }

        let mut results = Vec::new();
        for job in jobs {
            let computed = compute_style(&job.element.style, &job.inherited, job.env);
            let outcome = inline_atomic_subtree_probe(
                AtomicInlineProbeInput {
                    element: &job.element,
                    style: &computed,
                    inherited: &job.inherited,
                    env: job.env,
                    display: &job.display,
                },
                Some(job.width_basis),
                job.fallback_width,
                AtomicOuterHeightBasis::Unproven,
                &mut *builder.measurer,
            );
            results.push((job, outcome));
        }

        for (job, outcome) in results {
            match outcome {
                Ok((root_box, facts)) => {
                    let record = &mut builder.records[job.record_index];
                    let Some(item) = record.inline_items.get_mut(job.item_index) else {
                        continue;
                    };
                    if root_box.width.is_finite() {
                        item.border_box_width = Some(root_box.width);
                    }
                    if root_box.height.is_finite() {
                        item.border_box_height = Some(root_box.height);
                    }
                    if let Some(subtree) = item.subtree.as_mut() {
                        subtree.width_basis = job.width_basis;
                        subtree.root = Some(Box::new(root_box));
                        subtree.facts = facts;
                    }
                    let item = item.clone();
                    let tokens = {
                        if let Some(token) = record.inline_tokens.iter_mut().find(|token| {
                            token
                                .segments
                                .iter()
                                .any(|segment| segment.item == Some(job.item_index))
                        }) {
                            refresh_atomic_container_token(token, &item, job.item_index);
                        }
                        record.inline_tokens.clone()
                    };
                    if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
                        context.inline_tokens = tokens;
                    }
                    builder
                        .tree
                        .mark_dirty(record.taffy)
                        .map_err(|error| LayoutError(error.to_string()))?;
                }
                Err(_) => {
                    let record = &mut builder.records[job.record_index];
                    if let Some(item) = record.inline_items.get_mut(job.item_index) {
                        let reason =
                            "inline atomic contents: nested layout is not proven".to_owned();
                        if !item.unresolved.contains(&reason) {
                            item.unresolved.push(reason);
                        }
                        if let Some(subtree) = item.subtree.as_mut() {
                            subtree.width_basis = job.width_basis;
                        }
                    }
                }
            }
        }
        builder.compute_layout(root, available)?;
    }

    if !converged {
        let reason = "inline atomic contents: containing-width replay did not converge".to_owned();
        for record in &mut builder.records {
            for item in &mut record.inline_items {
                if item
                    .subtree
                    .as_ref()
                    .is_some_and(|subtree| subtree.root.is_some())
                    && !item.unresolved.contains(&reason)
                {
                    item.unresolved.push(reason.clone());
                }
            }
        }
    }
    Ok(())
}

fn pending_percentage_calc_text<'a>(
    style: &'a ComputedStyle,
    property: sm::StyleProperty,
) -> Option<&'a str> {
    let value @ sm::StyleValue::Unresolved { text, reason, .. } =
        style.unresolved_values.get(&property)?
    else {
        return None;
    };
    (text.contains('%') && reason == sm::PENDING_CSS_CALCULATION)
        .then(|| unresolved_calc_text(value))?
}

fn atomic_root_has_percentage_height_input(style: &ComputedStyle) -> bool {
    [
        sm::StyleProperty::Height,
        sm::StyleProperty::MinHeight,
        sm::StyleProperty::MaxHeight,
    ]
    .iter()
    .any(|property| {
        style
            .values
            .get(property)
            .is_some_and(length_contains_percentage)
            || pending_percentage_calc_text(style, *property).is_some()
    })
}

/// Whether a flex or grid item's automatic block size is stretched to its line
/// or grid area. Flex `normal` always behaves as stretch. Grid `normal` is
/// stretch-like here only for a non-replaced box with no preferred aspect ratio;
/// the atomic containing blocks using this proof are ordinary non-replaced flow
/// boxes.
fn atomic_item_stretches_in_block_axis(item_style: &Style, parent_style: &Style) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedDimension, ExpandedLengthPercentageAuto};
    let alignment = item_style
        .align_self
        .unwrap_or(parent_style.align_items)
        .keyword();
    let normal_ratio_exception = parent_style.display == Display::Grid
        && alignment == AlignItemsKeyword::Normal
        && item_style.aspect_ratio.is_some();
    if !matches!(
        alignment,
        AlignItemsKeyword::Normal | AlignItemsKeyword::Stretch
    ) || normal_ratio_exception
        || !matches!(item_style.size.height.expand(), ExpandedDimension::Auto)
    {
        return false;
    }
    !matches!(
        item_style.margin.top.expand(),
        ExpandedLengthPercentageAuto::Auto
    ) && !matches!(
        item_style.margin.bottom.expand(),
        ExpandedLengthPercentageAuto::Auto
    )
}

fn record_geometry_unproven(record: &Record) -> bool {
    record.unresolved.iter().any(|entry| {
        crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
    })
}

/// Unresolved parent properties that decide which flex/grid axis and alignment
/// rule applies. An unrelated width proof does not invalidate the already
/// established cross/main size relayout rule, but an unresolved direction,
/// alignment or track input does.
fn atomic_parent_context_unproven(record: &Record) -> bool {
    use sm::StyleProperty as P;
    record.unresolved.iter().any(|entry| {
        matches!(
            crate::unresolved_entry_property(entry),
            Some(
                P::Display
                    | P::Direction
                    | P::AlignItems
                    | P::AlignContent
                    | P::Wrap
                    | P::RowGap
                    | P::Gap
                    | P::GridTemplateRows
                    | P::GridTemplateColumns
                    | P::GridAutoRows
                    | P::GridAutoColumns
                    | P::GridAutoFlow
            )
        )
    })
}

/// The height basis an in-flow atomic inline root sees in the block container
/// whose inline formatting context contains it. This follows the relayout part
/// of the flex/grid algorithms: once a stretched cross size, flexed main size
/// or grid area has been established, contents are laid out again with that
/// size treated as definite. The used size is read only after that proof; a
/// content-dependent box instead proves the CSS2 `auto` outcome.
fn atomic_containing_block_height_basis(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    record_index: usize,
    depth: usize,
) -> Result<AtomicOuterHeightBasis, LayoutError> {
    use taffy::style::ExpandedDimension;
    if depth > 24 {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let Some(record) = builder.records.get(record_index) else {
        return Ok(AtomicOuterHeightBasis::Unproven);
    };
    if !matches!(
        record.display.as_deref(),
        Some(
            "block"
                | "flow-root"
                | "inline-block"
                | "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "list-item"
                | "table-cell"
                | "table-caption"
        )
    ) || record_geometry_unproven(record)
    {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let style = builder
        .tree
        .style(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let layout = builder
        .tree
        .layout(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let used = layout_content_height(layout);
    if !used.is_finite() {
        return Ok(AtomicOuterHeightBasis::Unproven);
    }
    let height_input = style.size.height.expand();

    if !matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        && let Some(parent) = record.parent
    {
        let parent_style = builder
            .tree
            .style(parent)
            .map_err(|error| LayoutError(error.to_string()))?;
        let parent_context_proven = !matches!(parent_style.display, Display::Flex | Display::Grid)
            || indices
                .get(&u64::from(parent))
                .is_some_and(|&parent_index| {
                    !atomic_parent_context_unproven(&builder.records[parent_index])
                });
        if !parent_context_proven {
            return Ok(AtomicOuterHeightBasis::Unproven);
        }
        match parent_style.display {
            Display::Flex
                if matches!(
                    parent_style.flex_direction,
                    FlexDirection::Row | FlexDirection::RowReverse
                ) =>
            {
                // Flexbox §9.4 step 11 / §9.8: after the line cross size is
                // determined, a stretched item's cross size is definite for
                // relayout of its contents, including in an auto-sized container.
                if atomic_item_stretches_in_block_axis(style, &parent_style) {
                    return Ok(AtomicOuterHeightBasis::Definite(used));
                }
            }
            Display::Flex
                if matches!(
                    parent_style.flex_direction,
                    FlexDirection::Column | FlexDirection::ColumnReverse
                ) =>
            {
                let mut container_definite = false;
                if let Some(&parent_index) = indices.get(&u64::from(parent)) {
                    container_definite = matches!(
                        atomic_containing_block_height_basis(
                            builder,
                            indices,
                            parent_index,
                            depth + 1,
                        )?,
                        AtomicOuterHeightBasis::Definite(_)
                    );
                }
                let basis = style.flex_basis.expand();
                // With `flex-basis: auto`, the main size property supplies the
                // flex base size (Flexbox §7.1.1). Flexbox §9.8 then makes the
                // post-flexing main size definite either because that basis is
                // definite or because the container's main size is definite.
                let definite_basis = match basis {
                    ExpandedDimension::Length(_) => true,
                    ExpandedDimension::Percent(_) => container_definite,
                    ExpandedDimension::Auto => match height_input {
                        ExpandedDimension::Length(_) => true,
                        ExpandedDimension::Percent(_) => container_definite,
                        _ => false,
                    },
                    _ => false,
                };
                if definite_basis || container_definite {
                    return Ok(AtomicOuterHeightBasis::Definite(used));
                }
            }
            Display::Grid => {
                // CSS Grid 1 §11: after track sizing the grid area is definite for
                // laying out the item, and a stretched item's resulting size is
                // therefore definite for its contents.
                if atomic_item_stretches_in_block_axis(style, &parent_style) {
                    return Ok(AtomicOuterHeightBasis::Definite(used));
                }
            }
            _ => {}
        }
    }

    match height_input {
        ExpandedDimension::Length(_) => {
            let Some(input) = independent_content_height(record, style) else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            if (used - input).abs() <= 0.01 {
                Ok(AtomicOuterHeightBasis::Definite(input))
            } else {
                Ok(AtomicOuterHeightBasis::Unproven)
            }
        }
        ExpandedDimension::Percent(_) => {
            // Grid item percentages use the grid area rather than simply the grid
            // container's content box, and flex items have main/cross-axis special
            // rules. Keep those recursive cases outside this proof. For an ordinary
            // in-flow block, a definite containing-block height makes the final
            // percentage-used height definite; an indefinite one proves `auto`.
            let Some(parent) = record.parent else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            let parent_style = builder
                .tree
                .style(parent)
                .map_err(|error| LayoutError(error.to_string()))?;
            if matches!(parent_style.display, Display::Flex | Display::Grid) {
                return Ok(AtomicOuterHeightBasis::Unproven);
            }
            let Some(&parent_index) = indices.get(&u64::from(parent)) else {
                return Ok(AtomicOuterHeightBasis::Unproven);
            };
            match atomic_containing_block_height_basis(builder, indices, parent_index, depth + 1)? {
                AtomicOuterHeightBasis::Definite(_) => Ok(AtomicOuterHeightBasis::Definite(used)),
                AtomicOuterHeightBasis::Auto => Ok(AtomicOuterHeightBasis::Auto),
                AtomicOuterHeightBasis::Unproven => Ok(AtomicOuterHeightBasis::Unproven),
            }
        }
        ExpandedDimension::Auto => {
            // An automatic height is content-dependent only when no other definite
            // sizing rule can supply it. Aspect-ratio transfer, opposed absolute
            // insets, size containment and table row sizing can make the used height
            // definite; those proofs are separate and must not be laundered into the
            // `auto` outcome.
            if style.aspect_ratio.is_some()
                || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
                || record.container_type.as_deref() == Some("size")
                || matches!(
                    record.display.as_deref(),
                    Some("table-cell" | "table-caption")
                )
            {
                Ok(AtomicOuterHeightBasis::Unproven)
            } else {
                Ok(AtomicOuterHeightBasis::Auto)
            }
        }
        // Intrinsic sizing keywords are not plain `auto`; whether their used size
        // is definite depends on the sizing keyword and layout context. Until that
        // proof is implemented they must not be laundered into the `auto` outcome.
        _ => Ok(AtomicOuterHeightBasis::Unproven),
    }
}

/// Resolve percentage heights of atomic inline roots after flex/grid negotiation.
/// This deliberately does not run another outer sizing pass: the established
/// stretched, flexed or grid-area size is the input to the required content
/// relayout, not a result that may be recomputed circularly from that relayout.
fn resolve_inline_atomic_percentage_heights(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        element: sm::Element,
        computed: ComputedStyle,
        inherited: ComputedStyle,
        env: LayoutEnvironment,
        display: String,
        width_basis: f64,
        height_basis: AtomicOuterHeightBasis,
        fallback_width: Option<f64>,
    }

    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut jobs = Vec::new();
    for record_index in 0..builder.records.len() {
        let record = &builder.records[record_index];
        let mut candidates = Vec::new();
        for (item_index, item) in record.inline_items.iter().enumerate() {
            if inline_item_inside_laid_out_subtree(&record.inline_items, item_index)
                || matches!(item.position.as_deref(), Some("absolute" | "fixed"))
            {
                continue;
            }
            let Some(subtree) = item.subtree.as_ref() else {
                continue;
            };
            if subtree.root.is_none() {
                continue;
            }
            let mut element = subtree.element.clone();
            apply_resolved_atomic_child_heights(&mut element, &record.inline_items);
            let computed = compute_style(&element.style, &subtree.inherited, subtree.env);
            if !atomic_root_has_percentage_height_input(&computed) {
                continue;
            }
            let fallback_width = record
                .inline_tokens
                .iter()
                .find(|token| {
                    token
                        .segments
                        .iter()
                        .any(|segment| segment.item == Some(item_index))
                })
                .map(|token| token.width.max(0.0));
            candidates.push(Job {
                record_index,
                item_index,
                element,
                computed,
                inherited: subtree.inherited.clone(),
                env: subtree.env,
                display: item.display.clone(),
                width_basis: subtree.width_basis,
                height_basis: AtomicOuterHeightBasis::Unproven,
                fallback_width,
            });
        }
        if candidates.is_empty() {
            continue;
        }
        let height_basis =
            atomic_containing_block_height_basis(builder, &indices, record_index, 0)?;
        if height_basis == AtomicOuterHeightBasis::Unproven {
            continue;
        }
        for mut job in candidates {
            job.height_basis = height_basis;
            jobs.push(job);
        }
    }

    for job in jobs {
        let outcome = inline_atomic_subtree_probe(
            AtomicInlineProbeInput {
                element: &job.element,
                style: &job.computed,
                inherited: &job.inherited,
                env: job.env,
                display: &job.display,
            },
            Some(job.width_basis),
            job.fallback_width,
            job.height_basis,
            &mut *builder.measurer,
        );
        let Ok((root_box, facts)) = outcome else {
            continue;
        };
        let record = &mut builder.records[job.record_index];
        let Some(item) = record.inline_items.get_mut(job.item_index) else {
            continue;
        };
        if root_box.width.is_finite() {
            item.border_box_width = Some(root_box.width);
        }
        if root_box.height.is_finite() {
            item.border_box_height = Some(root_box.height);
        }
        for property in [
            sm::StyleProperty::Height,
            sm::StyleProperty::MinHeight,
            sm::StyleProperty::MaxHeight,
        ] {
            let reason = format!(
                "{}: atomic inline percentage height basis is not proven",
                container_property_name(property)
            );
            item.unresolved.retain(|entry| entry != &reason);
        }
        if let Some(subtree) = item.subtree.as_mut() {
            subtree.root = Some(Box::new(root_box));
            subtree.facts = facts;
        }
        let item = item.clone();
        let tokens = {
            if let Some(token) = record.inline_tokens.iter_mut().find(|token| {
                token
                    .segments
                    .iter()
                    .any(|segment| segment.item == Some(job.item_index))
            }) {
                refresh_atomic_container_token(token, &item, job.item_index);
            }
            record.inline_tokens.clone()
        };
        if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
            context.inline_tokens = tokens;
        }
    }
    Ok(())
}

// A growing row item can get its final width only after flex negotiation.
// If its auto height collapsed, let the normal ratio and min/max sizing
// rules run once with that width. Stretch supplies a different cross size.
fn reflow_ratio_items(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut items = Vec::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let style = builder
            .tree
            .style(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        // A zero basis is independent of the preferred width we supply.
        if style.aspect_ratio.is_none()
            || (style.flex_basis != Dimension::percent(0.0)
                && style.flex_basis != Dimension::length(0.0))
            || record.width_auto != Some(true)
            || record.height_auto != Some(true)
            || !style.size.width.is_auto()
            || !style.size.height.is_auto()
            || style.flex_grow <= 0.0
            || matches!(style.position, Position::Absolute | Position::Fixed)
            || style.item_is_compressible_replaced
        {
            continue;
        }
        let container = builder
            .tree
            .style(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        if ItemContext::children_of(container) != ItemContext::FlexRow
            || !matches!(
                style.align_self.unwrap_or(container.align_items),
                AlignItems::START | AlignItems::CENTER | AlignItems::END | AlignItems::BASELINE
            )
        {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        if layout.size.height == 0.0 && layout.size.width.is_finite() && layout.size.width > 0.0 {
            items.push((record.taffy, layout.size.width, style.clone()));
        }
    }
    replay_with_used_widths(builder, root, available, items)
}

// A flex column may negotiate its auto height before its final inline size is
// known. A percentage cap on a fit-content item can then wrap the child without
// updating the height of its ancestors. Replay with the resolved column width
// once, and discard the replay if it changes the basis itself.
fn reflow_percentage_caps(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut caps = Vec::new();
    let mut seen = BTreeSet::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let style = builder
            .tree
            .style(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        let max = style.max_size.width;
        if style.size.width != Dimension::fit_content()
            || max.into_raw().tag() != LengthPercentageAuto::percent(1.0).into_raw().tag()
            || style.position == Position::Absolute
        {
            continue;
        }
        let container = builder
            .tree
            .style(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        if !container.size.width.is_auto()
            || container.box_sizing != BoxSizing::BorderBox
            || container.display != Display::Flex
            || !matches!(
                container.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        {
            continue;
        }
        let outer = builder
            .tree
            .layout(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        let inner = builder
            .tree
            .layout(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        if !container.size.height.is_auto()
            || !container.max_size.height.is_auto()
            || inner.size.height <= outer.size.height + 0.001
        {
            continue;
        }
        let basis = outer.size.width;
        if basis > 0.0 && basis.is_finite() && seen.insert(u64::from(parent)) {
            caps.push((parent, basis, container.clone()));
        }
    }
    replay_with_used_widths(builder, root, available, caps)
}

fn replay_with_used_widths(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    items: Vec<(NodeId, f32, Style)>,
) -> Result<(), LayoutError> {
    if items.is_empty() {
        return Ok(());
    }
    for (id, basis, original) in &items {
        let mut style = original.clone();
        let width = if original.box_sizing == BoxSizing::ContentBox {
            layout_content_width(
                builder
                    .tree
                    .layout(*id)
                    .map_err(|e| LayoutError(e.to_string()))?,
            ) as f32
        } else {
            *basis
        };
        style.size.width = Dimension::length(width);
        builder
            .tree
            .set_style(*id, style)
            .map_err(|e| LayoutError(e.to_string()))?;
    }
    builder.compute_layout(root, available)?;
    for (id, basis, _) in &items {
        let actual = builder
            .tree
            .layout(*id)
            .map_err(|e| LayoutError(e.to_string()))?
            .size
            .width;
        if !actual.is_finite() || (actual - basis).abs() > 0.001 {
            for (id, _, original) in items {
                builder
                    .tree
                    .set_style(id, original)
                    .map_err(|e| LayoutError(e.to_string()))?;
            }
            builder.compute_layout(root, available)?;
            break;
        }
    }
    Ok(())
}

fn compute_tree_layout(
    tree: &mut TaffyTree<LeafContext>,
    root: NodeId,
    available: Size<AvailableSpace>,
    measurer: &mut dyn TextMeasurer,
) -> Result<(), LayoutError> {
    tree.compute_layout_with_measure(
        root,
        available,
        |inputs: TaffyInput, _node, context, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known_dimensions, available_space| {
                    let Some(context) = context else {
                        return Size::zero();
                    };
                    if context.no_content {
                        return Size {
                            width: known_dimensions
                                .width
                                .unwrap_or(context.measure_insets.width as f32),
                            height: known_dimensions
                                .height
                                .unwrap_or(context.measure_insets.height as f32),
                        };
                    }
                    if let Some(intrinsic) = context.intrinsic {
                        // An unknown axis is not evidence. Controls keep main's
                        // existing zero-box fallback in the measure result only;
                        // their unresolved entry, not this fallback, is the fact.
                        let natural_width = intrinsic.width.unwrap_or(0.0);
                        let natural_height = intrinsic.height.unwrap_or(0.0);
                        // A zero natural axis carries no aspect ratio. Keep the
                        // independent axis, including zero, instead of transferring
                        // a known width into the height of a control or vice versa.
                        let ratio = (intrinsic.pair().is_some()
                            && natural_width > 0.0
                            && natural_height > 0.0)
                            .then(|| natural_height / natural_width);
                        return match (known_dimensions.width, known_dimensions.height) {
                            (Some(width), Some(height)) => Size { width, height },
                            (Some(width), None) => Size {
                                width,
                                height: ratio.map_or(natural_height as f32, |r| width * r as f32),
                            },
                            (None, Some(height)) => Size {
                                width: ratio.map_or(natural_width as f32, |r| height / r as f32),
                                height,
                            },
                            (None, None) => {
                                let available_width = context
                                    .replaced_shrink_to_available
                                    .then(|| available_space.width.into_option().map(f64::from))
                                    .flatten()
                                    .filter(|width| width.is_finite() && *width >= 0.0);
                                let width = available_width
                                    .map_or(natural_width, |limit| natural_width.min(limit))
                                    .max(0.0);
                                Size {
                                    width: width as f32,
                                    height: ratio.map_or(natural_height, |r| width * r).max(0.0)
                                        as f32,
                                }
                            }
                        };
                    }
                    let min_content = !context.no_wrap
                        && matches!(available_space.width, AvailableSpace::MinContent);
                    let width_limit = if context.no_wrap {
                        None
                    } else if min_content {
                        Some(0.0)
                    } else {
                        available_space.width.into_option().map(f64::from)
                    };
                    let width_limit =
                        width_limit.map(|width| (width - context.measure_insets.width).max(0.0));
                    let fallback_line_height = container_fallback_line_height(
                        &context.style,
                        context.container_normal_line_height,
                    );
                    // Taffy has already subtracted padding and border from a definite
                    // available width. That is exactly the block container's own
                    // inline-axis inner size required by CSS Text 3 §8.1.
                    let indent_basis = width_limit;
                    let indent_intrinsic = min_content || width_limit.is_none();
                    let first_line_indent = context
                        .text_indent
                        .as_ref()
                        .and_then(|indent| indent.px(indent_basis, indent_intrinsic))
                        .unwrap_or(0.0);
                    let mut measured = if context.inline_tokens.is_empty() {
                        measurer.measure(&context.text, &context.style, width_limit)
                    } else {
                        let (width, height) = measure_inline_tokens_with_indent(
                            &context.inline_tokens,
                            width_limit,
                            min_content,
                            context.no_wrap,
                            fallback_line_height,
                            &context.float_rects,
                            InlineMeasureOptions {
                                first_line_indent,
                                max_lines: context.max_lines,
                            },
                            Some(context.container_strut),
                        );
                        TextMeasure {
                            width,
                            height,
                            ascent: fallback_line_height * 0.8,
                        }
                    };
                    if style.size.width == Dimension::fit_content()
                        && known_dimensions.width.is_none()
                        && !min_content
                        && let Some(limit) = width_limit
                        && !context.inline_tokens.is_empty()
                    {
                        // The longest wrapped line can be shorter than the available
                        // width. Shrink-to-fit clamps max-content, not that line.
                        let natural_indent = context
                            .text_indent
                            .as_ref()
                            .and_then(|indent| indent.px(None, true))
                            .unwrap_or(0.0);
                        let (natural, _) = measure_inline_tokens_with_indent(
                            &context.inline_tokens,
                            None,
                            false,
                            context.no_wrap,
                            fallback_line_height,
                            &[],
                            // Width counts every line; only the discarded height
                            // would stop at the clamp point.
                            InlineMeasureOptions {
                                first_line_indent: natural_indent,
                                max_lines: context.max_lines,
                            },
                            Some(context.container_strut),
                        );
                        measured.width = measured.width.max(natural.min(limit));
                    }
                    if min_content
                        && measured.width > 0.0
                        && !context
                            .inline_tokens
                            .iter()
                            // A whole-string remeasure loses emergency opportunities
                            // and can inflate the intrinsic width back to a whole word.
                            .any(|token| token.tab.is_some() || has_anywhere(token))
                    {
                        measured =
                            measurer.measure(&context.text, &context.style, Some(measured.width));
                    }
                    Size {
                        width: known_dimensions
                            .width
                            .unwrap_or((measured.width + context.measure_insets.width) as f32),
                        height: known_dimensions
                            .height
                            .unwrap_or((measured.height + context.measure_insets.height) as f32),
                    }
                },
            )
        },
    )
    .map_err(|error| LayoutError(error.to_string()))
}

#[derive(Clone, Copy)]
struct SvgTransform {
    scale: f64,
    tx: f64,
    ty: f64,
}

fn svg_points(text: &str) -> Vec<(f64, f64)> {
    let numbers: Vec<f64> = text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter_map(|part| part.parse::<f64>().ok())
        .collect();
    numbers
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

fn svg_path_bounds(data: &str) -> Option<(f64, f64, f64, f64)> {
    #[derive(Clone, Copy)]
    enum Token {
        Command(char),
        Number(f64),
    }
    let mut tokens = Vec::new();
    let mut chars = data.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_whitespace() || ch == ',' {
            continue;
        }
        if ch.is_ascii_alphabetic() {
            tokens.push(Token::Command(ch));
            continue;
        }
        if ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.' {
            let mut text = String::from(ch);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_digit()
                    || next == '.'
                    || ((next == '-' || next == '+')
                        && matches!(text.chars().last(), Some('e' | 'E')))
                    || ((next == 'e' || next == 'E') && !text.contains(['e', 'E']))
                {
                    text.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            if let Ok(number) = text.parse::<f64>() {
                tokens.push(Token::Number(number));
            }
        }
    }
    fn number(tokens: &[Token], index: &mut usize) -> Option<f64> {
        match tokens.get(*index) {
            Some(Token::Number(value)) => {
                *index += 1;
                Some(*value)
            }
            _ => None,
        }
    }
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut index = 0usize;
    let mut command: Option<char> = None;
    let mut x = 0.0;
    let mut y = 0.0;
    let mut start_x = 0.0;
    let mut start_y = 0.0;
    while index < tokens.len() {
        if let Some(Token::Command(next)) = tokens.get(index) {
            command = Some(*next);
            index += 1;
        }
        let Some(cmd) = command else { break };
        let relative = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        if upper == 'Z' {
            x = start_x;
            y = start_y;
            command = None;
            continue;
        }
        let arity = match upper {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => break,
        };
        if index + arity > tokens.len() {
            break;
        }
        match upper {
            'M' | 'L' | 'T' => {
                let dx = number(&tokens, &mut index)?;
                let dy = number(&tokens, &mut index)?;
                let nx = if relative { x + dx } else { dx };
                let ny = if relative { y + dy } else { dy };
                points.push((nx, ny));
                x = nx;
                y = ny;
                if upper == 'M' {
                    start_x = x;
                    start_y = y;
                    command = Some(if relative { 'l' } else { 'L' });
                } else {
                    command = Some(cmd);
                }
            }
            'H' => {
                let dx = number(&tokens, &mut index)?;
                x = if relative { x + dx } else { dx };
                points.push((x, y));
                command = Some(cmd);
            }
            'V' => {
                let dy = number(&tokens, &mut index)?;
                y = if relative { y + dy } else { dy };
                points.push((x, y));
                command = Some(cmd);
            }
            'S' | 'Q' | 'C' | 'A' => {
                let values: Option<Vec<f64>> = (0..arity).try_fold(Vec::new(), |mut values, _| {
                    number(&tokens, &mut index).map(|value| {
                        values.push(value);
                        values
                    })
                });
                let values = values?;
                if upper == 'A' {
                    let nx = if relative { x + values[5] } else { values[5] };
                    let ny = if relative { y + values[6] } else { values[6] };
                    points.push((nx, ny));
                    x = nx;
                    y = ny;
                } else {
                    let pair_count = if upper == 'C' { 3 } else { 2 };
                    for pair in 0..pair_count {
                        let dx = values[pair * 2];
                        let dy = values[pair * 2 + 1];
                        let nx = if relative { x + dx } else { dx };
                        let ny = if relative { y + dy } else { dy };
                        points.push((nx, ny));
                        if pair + 1 == pair_count {
                            x = nx;
                            y = ny;
                        }
                    }
                }
                command = Some(cmd);
            }
            _ => break,
        }
    }
    let min_x = points.iter().map(|point| point.0).reduce(f64::min)?;
    let max_x = points.iter().map(|point| point.0).reduce(f64::max)?;
    let min_y = points.iter().map(|point| point.1).reduce(f64::min)?;
    let max_y = points.iter().map(|point| point.1).reduce(f64::max)?;
    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

fn svg_shape_local_bounds(element: &sm::Element) -> Option<(f64, f64, f64, f64)> {
    fn prop(element: &sm::Element, name: &str, fallback: f64) -> f64 {
        number_prop(element, name)
            .or_else(|| number_prop(element, &name.replace('_', "-")))
            .unwrap_or(fallback)
    }
    match element.tag.as_str() {
        "rect" => Some((
            prop(element, "x", 0.0),
            prop(element, "y", 0.0),
            prop(element, "width", 0.0),
            prop(element, "height", 0.0),
        )),
        "circle" => {
            let radius = prop(element, "r", 0.0);
            Some((
                prop(element, "cx", 0.0) - radius,
                prop(element, "cy", 0.0) - radius,
                radius * 2.0,
                radius * 2.0,
            ))
        }
        "ellipse" => {
            let rx = prop(element, "rx", 0.0);
            let ry = prop(element, "ry", 0.0);
            Some((
                prop(element, "cx", 0.0) - rx,
                prop(element, "cy", 0.0) - ry,
                rx * 2.0,
                ry * 2.0,
            ))
        }
        "line" => {
            let x1 = prop(element, "x1", 0.0);
            let y1 = prop(element, "y1", 0.0);
            let x2 = prop(element, "x2", 0.0);
            let y2 = prop(element, "y2", 0.0);
            Some((x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs()))
        }
        "polygon" | "polyline" => {
            let text = element.props.get("points").and_then(literal_expr)?;
            let points = svg_points(&text);
            let min_x = points.iter().map(|point| point.0).reduce(f64::min)?;
            let max_x = points.iter().map(|point| point.0).reduce(f64::max)?;
            let min_y = points.iter().map(|point| point.1).reduce(f64::min)?;
            let max_y = points.iter().map(|point| point.1).reduce(f64::max)?;
            Some((min_x, min_y, max_x - min_x, max_y - min_y))
        }
        "path" => svg_path_bounds(&element.props.get("d").and_then(literal_expr)?),
        _ => None,
    }
}

fn svg_transform(element: &sm::Element, width: f64, height: f64) -> SvgTransform {
    let fallback_width = number_prop(element, "width").unwrap_or(width.max(1.0));
    let fallback_height = number_prop(element, "height").unwrap_or(height.max(1.0));
    let view_box = element
        .props
        .get("viewBox")
        .and_then(literal_expr)
        .and_then(|text| {
            let parts: Vec<f64> = text
                .split_whitespace()
                .filter_map(|part| part.parse().ok())
                .collect();
            (parts.len() == 4).then(|| (parts[0], parts[1], parts[2], parts[3]))
        })
        .unwrap_or((0.0, 0.0, fallback_width, fallback_height));
    let scale = (width / view_box.2.max(0.0001)).min(height / view_box.3.max(0.0001));
    SvgTransform {
        scale,
        tx: (width - view_box.2 * scale) / 2.0 - view_box.0 * scale,
        ty: (height - view_box.3 * scale) / 2.0 - view_box.1 * scale,
    }
}

fn apply_svg_child_geometry(
    element: &sm::Element,
    box_node: &mut BoxNode,
    svg_x: f64,
    svg_y: f64,
    transform: SvgTransform,
) {
    if let Some((x, y, width, height)) = svg_shape_local_bounds(element) {
        box_node.x = svg_x + x * transform.scale + transform.tx;
        box_node.y = svg_y + y * transform.scale + transform.ty;
        box_node.width = width * transform.scale;
        box_node.height = height * transform.scale;
    }
    for child_box in &mut box_node.children {
        if let Some(child_element) = element.visual_children().iter().find_map(|child| {
            if let sm::Node::Element(candidate) = child
                && candidate.id == child_box.id
            {
                Some(candidate)
            } else {
                None
            }
        }) {
            apply_svg_child_geometry(child_element, child_box, svg_x, svg_y, transform);
        }
    }
}

fn apply_svg_geometry(box_node: &mut BoxNode, node: &sm::Node) {
    if let sm::Node::Element(element) = node
        && element.id == box_node.id
    {
        if element.tag == "svg" {
            let transform = svg_transform(element, box_node.width, box_node.height);
            for child_box in &mut box_node.children {
                if let Some(child_element) = element.visual_children().iter().find_map(|child| {
                    if let sm::Node::Element(candidate) = child
                        && candidate.id == child_box.id
                    {
                        Some(candidate)
                    } else {
                        None
                    }
                }) {
                    apply_svg_child_geometry(
                        child_element,
                        child_box,
                        box_node.x,
                        box_node.y,
                        transform,
                    );
                }
            }
        }
        for child_box in &mut box_node.children {
            if let Some(child_node) = element.visual_children().iter().find(|child| match child {
                sm::Node::Element(element) => element.id == child_box.id,
                sm::Node::Text(text) => text.id == child_box.id,
                sm::Node::Fragment(fragment) => fragment.id == child_box.id,
                sm::Node::Placeholder(placeholder) => placeholder.id == child_box.id,
                sm::Node::Layer(layer) => layer.id == child_box.id,
                _ => false,
            }) {
                apply_svg_geometry(child_box, child_node);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ContainerAxis {
    Inline,
    Block,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WritingModeOrientation {
    Horizontal,
    Vertical,
    Unknown,
}

fn unmodeled_simple_keyword(style: &sm::UnmodeledStyle) -> Option<String> {
    let raw = style.substituted_value.as_deref().unwrap_or_else(|| {
        style
            .text
            .split_once(':')
            .map_or(style.text.as_str(), |(_, value)| value)
    });
    let mut value = raw.trim().trim_end_matches(';').trim();
    if value
        .get(value.len().saturating_sub(10)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        value = value[..value.len() - 10].trim_end();
    }
    (value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'))
    .then(|| value.to_ascii_lowercase())
}

fn collect_writing_mode_evidence(
    node: &sm::Node,
    inherited: Option<WritingModeOrientation>,
    out: &mut BTreeMap<String, WritingModeOrientation>,
) {
    let mut effective = inherited;
    if let sm::Node::Element(element) = node {
        let mut orientation = None;
        for style in element.unmodeled_style.iter().filter(|style| {
            matches!(
                style.css_property.as_str(),
                "writing-mode" | "-webkit-writing-mode"
            )
        }) {
            let next = match unmodeled_simple_keyword(style).as_deref() {
                Some("horizontal-tb" | "initial") => WritingModeOrientation::Horizontal,
                Some("vertical-rl" | "vertical-lr" | "sideways-rl" | "sideways-lr") => {
                    WritingModeOrientation::Vertical
                }
                _ => WritingModeOrientation::Unknown,
            };
            orientation = match (orientation, next) {
                (None, next) => Some(next),
                (Some(current), next) if current == next => Some(current),
                _ => Some(WritingModeOrientation::Unknown),
            };
        }
        if let Some(orientation) = orientation {
            effective = Some(orientation);
        }
        if let Some(orientation) = effective {
            out.insert(element.id.clone(), orientation);
        }
    }
    for child in node.children() {
        collect_writing_mode_evidence(child, effective, out);
    }
}

fn writing_mode_axis_unproven(builder: &Builder<'_>, index: usize) -> bool {
    builder
        .records
        .get(index)
        .and_then(|record| builder.writing_mode_evidence.get(&record.model_id))
        .is_some_and(|orientation| *orientation != WritingModeOrientation::Horizontal)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct ScrollbarGutterRisk {
    inline: bool,
    block: bool,
}

impl ScrollbarGutterRisk {
    fn axis(self, axis: ContainerAxis) -> bool {
        match axis {
            ContainerAxis::Inline => self.inline,
            ContainerAxis::Block => self.block,
        }
    }
}

fn unmodeled_keyword_winner(element: &sm::Element, property: &str) -> Option<Option<String>> {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|style| style.css_property == property);
    let Some(entry) = entries.next() else {
        return Some(None);
    };
    if entries.next().is_some() {
        return None;
    }
    unmodeled_simple_keyword(entry).map(Some)
}

fn modeled_overflow_keyword(element: &sm::Element, property: sm::StyleProperty) -> Option<String> {
    match element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
    {
        None => Some("visible".to_owned()),
        Some(sm::StyleDeclaration {
            when: None,
            value: sm::StyleValue::Keyword { value },
            ..
        }) => {
            let value = value.to_ascii_lowercase();
            matches!(
                value.as_str(),
                "visible" | "hidden" | "clip" | "scroll" | "auto" | "overlay"
            )
            .then_some(value)
        }
        _ => None,
    }
}

/// Whether classic scrollbars can reduce each physical content-box axis. The layout
/// engine uses zero-thickness scrollbars, so query-container geometry is evidence only
/// where the corresponding gutter is proven absent. Overflow pair conversion follows
/// CSS Overflow 3 §3.1; `scrollbar-gutter` reserves inline-edge space per §5.1.
fn classic_scrollbar_gutter_risk(element: &sm::Element) -> ScrollbarGutterRisk {
    let unknown = ScrollbarGutterRisk {
        inline: true,
        block: true,
    };
    if element.unmodeled_style.iter().any(|style| {
        matches!(
            style.css_property.as_str(),
            "overflow" | "overflow-x" | "overflow-y" | "overflow-inline" | "overflow-block"
        )
    }) {
        return unknown;
    }
    if unmodeled_keyword_winner(element, "scrollbar-width")
        .is_some_and(|winner| winner.as_deref() == Some("none"))
    {
        return ScrollbarGutterRisk::default();
    }
    let mut axes = Vec::new();
    for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
        let Some(value) = modeled_overflow_keyword(element, property) else {
            return unknown;
        };
        axes.push(if value == "overlay" {
            "auto".to_owned()
        } else {
            value
        });
    }
    let non_clipping_axes = axes
        .iter()
        .map(|value| !matches!(value.as_str(), "visible" | "clip"))
        .collect::<Vec<_>>();
    let mut computed = axes.clone();
    for axis in 0..2 {
        let other = 1 - axis;
        if non_clipping_axes[other] {
            if axes[axis] == "visible" {
                computed[axis] = "auto".to_owned();
            } else if axes[axis] == "clip" {
                computed[axis] = "hidden".to_owned();
            }
        }
    }
    let inline_axis = computed[0].as_str();
    let block_axis = computed[1].as_str();
    let mut risk = ScrollbarGutterRisk {
        inline: matches!(block_axis, "auto" | "scroll"),
        block: matches!(inline_axis, "auto" | "scroll"),
    };
    let gutter = match unmodeled_keyword_winner(element, "scrollbar-gutter") {
        Some(None) => "auto".to_owned(),
        Some(Some(value)) => value,
        None => {
            risk.inline = true;
            return risk;
        }
    };
    if matches!(gutter.as_str(), "auto" | "initial" | "unset") {
        return risk;
    }
    if gutter == "stable" {
        risk.inline |= matches!(block_axis, "hidden" | "auto" | "scroll");
        return risk;
    }
    risk.inline = true;
    risk
}

fn collect_scrollbar_gutter_risks(
    node: &sm::Node,
    out: &mut BTreeMap<String, ScrollbarGutterRisk>,
) {
    if let sm::Node::Element(element) = node {
        let risk = classic_scrollbar_gutter_risk(element);
        if risk != ScrollbarGutterRisk::default() {
            out.insert(element.id.clone(), risk);
        }
    }
    for child in node.children() {
        collect_scrollbar_gutter_risks(child, out);
    }
}

fn container_axis_fallback(env: LayoutEnvironment, axis: ContainerAxis) -> f64 {
    // CSS Containment 3 §6: without an eligible query container the unit uses the
    // small-viewport size. dui's layout environment is one settled viewport, so the large,
    // small and dynamic viewport values coincide here.
    match axis {
        ContainerAxis::Inline => env.width / 100.0,
        ContainerAxis::Block => env.height / 100.0,
    }
}

fn container_dimension_proven(record: &Record, axis: ContainerAxis) -> bool {
    let prefixes: &[&str] = match axis {
        ContainerAxis::Inline => &[
            "width:",
            "minWidth:",
            "maxWidth:",
            "marginStart:",
            "marginEnd:",
            "paddingStart:",
            "paddingEnd:",
            "borderLeftWidth:",
            "borderRightWidth:",
            "borderWidth:",
            "boxSizing:",
            "flexBasis:",
            "display:",
            "position:",
            "float:",
        ],
        ContainerAxis::Block => &[
            "height:",
            "minHeight:",
            "maxHeight:",
            "paddingTop:",
            "paddingBottom:",
            "borderTopWidth:",
            "borderBottomWidth:",
            "borderWidth:",
            "boxSizing:",
            "flexBasis:",
            "display:",
            "position:",
            "float:",
        ],
    };
    !record
        .unresolved
        .iter()
        .any(|entry| prefixes.iter().any(|prefix| entry.starts_with(prefix)))
}

fn container_axis_dimension(style: &Style, axis: ContainerAxis) -> Dimension {
    match axis {
        ContainerAxis::Inline => style.size.width,
        ContainerAxis::Block => style.size.height,
    }
}

fn container_axis_minimum(style: &Style, axis: ContainerAxis) -> LengthPercentageAuto {
    match axis {
        ContainerAxis::Inline => style.min_size.width,
        ContainerAxis::Block => style.min_size.height,
    }
}

fn container_axis_maximum(style: &Style, axis: ContainerAxis) -> LengthPercentageAuto {
    match axis {
        ContainerAxis::Inline => style.max_size.width,
        ContainerAxis::Block => style.max_size.height,
    }
}

fn container_axis_auto(record: &Record, axis: ContainerAxis) -> Option<bool> {
    match axis {
        ContainerAxis::Inline => record.width_auto,
        ContainerAxis::Block => record.height_auto,
    }
}

/// Container units use the content box. Percentage padding can re-enter layout through
/// the containing block (including shrink-to-fit cycles), so the proven subset accepts
/// only absolute padding and border widths on the measured axis.
fn container_axis_insets_absolute(style: &Style, axis: ContainerAxis) -> bool {
    use taffy::style::ExpandedLengthPercentage as LP;
    let (padding, border) = match axis {
        ContainerAxis::Inline => (
            [style.padding.left, style.padding.right],
            [style.border.left, style.border.right],
        ),
        ContainerAxis::Block => (
            [style.padding.top, style.padding.bottom],
            [style.border.top, style.border.bottom],
        ),
    };
    padding
        .into_iter()
        .chain(border)
        .all(|value| matches!(value.expand(), LP::Length(_)))
}

fn container_fill_margins_absolute_or_auto(style: &Style) -> bool {
    use taffy::style::ExpandedLengthPercentageAuto as Auto;
    [style.margin.left, style.margin.right]
        .into_iter()
        .all(|value| matches!(value.expand(), Auto::Length(_) | Auto::Auto))
}

/// A definite preferred size is independent of the element's contents only when no
/// automatic minimum can silently replace it by a content measurement. Flex and grid
/// items have such content-based automatic minima; ordinary block layout treats the
/// automatic minimum as zero. Table layout can grow even a fixed preferred width from
/// contents, so it is outside the proven subset.
fn container_definite_input_proven(
    builder: &Builder<'_>,
    record: &Record,
    style: &Style,
    axis: ContainerAxis,
) -> bool {
    use taffy::style::ExpandedLengthPercentageAuto as Auto;
    if !container_display_supports_size_containment(record.display.as_deref()) {
        return false;
    }
    let minimum = container_axis_minimum(style, axis).expand();
    let maximum = container_axis_maximum(style, axis).expand();
    if !matches!(minimum, Auto::Length(_) | Auto::Auto)
        || !matches!(maximum, Auto::Length(_) | Auto::Auto)
    {
        return false;
    }
    if matches!(minimum, Auto::Auto)
        && record.parent.is_some_and(|parent| {
            builder.tree.style(parent).is_ok_and(|parent_style| {
                matches!(parent_style.display, Display::Flex | Display::Grid)
            })
        })
    {
        return false;
    }
    true
}

/// On a flex item's main axis, `flex-basis` overrides the preferred size. An absolute
/// basis is independent of the item's contents. A percentage basis is independent when
/// the flex container's own main-axis input is proven independent of its contents; it
/// stays unproven otherwise because an indefinite row can fall back to content sizing.
/// `auto` falls through to the width or height input and content-based bases stay unproven.
fn container_flex_basis_override(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
    depth: usize,
) -> Option<bool> {
    let record = builder.records.get(index)?;
    let parent = record.parent?;
    let parent_style = builder.tree.style(parent).ok()?;
    if parent_style.display != Display::Flex {
        return None;
    }
    let main_axis = match parent_style.flex_direction {
        FlexDirection::Row | FlexDirection::RowReverse => ContainerAxis::Inline,
        FlexDirection::Column | FlexDirection::ColumnReverse => ContainerAxis::Block,
    };
    if axis != main_axis {
        return None;
    }
    let style = builder.tree.style(record.taffy).ok()?;
    match style.flex_basis.expand() {
        taffy::style::ExpandedDimension::Auto => None,
        taffy::style::ExpandedDimension::Length(_) => Some(true),
        taffy::style::ExpandedDimension::Percent(_) => {
            indices.get(&u64::from(parent)).map(|&parent_index| {
                container_axis_input_independent(builder, indices, parent_index, axis, depth + 1)
            })
        }
        _ => Some(false),
    }
}

fn container_axis_input_independent(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
    depth: usize,
) -> bool {
    if depth > 24 {
        return false;
    }
    let Some(record) = builder.records.get(index) else {
        return false;
    };
    if builder
        .scrollbar_gutter_risks
        .get(&record.model_id)
        .copied()
        .unwrap_or_default()
        .axis(axis)
    {
        return false;
    }
    let Ok(style) = builder.tree.style(record.taffy) else {
        return false;
    };
    if !container_axis_insets_absolute(style, axis) {
        return false;
    }
    // When the containment pass detached this grid, its inline contribution was laid out
    // as empty and then the contents were measured in the final box. That is an actual
    // application of inline-size containment, so the resulting inline geometry may be used.
    if axis == ContainerAxis::Inline && builder.contained.contains(&record.model_id) {
        return true;
    }
    if let Some(basis_proven) = container_flex_basis_override(builder, indices, index, axis, depth)
    {
        return basis_proven && container_definite_input_proven(builder, record, style, axis);
    }
    match container_axis_dimension(style, axis).expand() {
        taffy::style::ExpandedDimension::Length(_) => {
            // A length can also be a substituted intrinsic, multicol, or other post-pass
            // size. Only an explicit non-auto input (or the viewport-sized root inline
            // box) is a definite input rather than a content-dependent used size.
            let definite_input = container_axis_auto(record, axis) == Some(false)
                || (axis == ContainerAxis::Inline && record.parent.is_none());
            definite_input && container_definite_input_proven(builder, record, style, axis)
        }
        taffy::style::ExpandedDimension::Percent(_) => {
            if !container_definite_input_proven(builder, record, style, axis)
                || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
            {
                return false;
            }
            let Some(parent) = record.parent else {
                // The initial containing block is the settled layout viewport.
                return true;
            };
            let Some(&parent_index) = indices.get(&u64::from(parent)) else {
                return false;
            };
            // Grid item percentages resolve against their grid area, not simply the grid
            // container's content box. An auto or content-sized track can feed the item's
            // own contents back into that area, so only a separately proven track sizing
            // rule could use this input. That proof does not exist yet.
            if builder
                .tree
                .style(parent)
                .is_ok_and(|parent_style| parent_style.display == Display::Grid)
            {
                return false;
            }
            // A percentage input is definite only when the containing block's axis is
            // itself independent. The tree walk is acyclic; the depth bound is only a
            // defense against malformed anonymous-box parent chains.
            container_axis_input_independent(builder, indices, parent_index, axis, depth + 1)
        }
        taffy::style::ExpandedDimension::Auto if axis == ContainerAxis::Inline => {
            // CSS2 §10.3.3: an in-flow block-level box with inline size auto fills the
            // containing block. That used width does not intrinsically depend on the
            // box's own contents. The same is not true for floats, atomic inlines,
            // out-of-flow boxes, tables, or flex/grid items.
            let mut multicol_ancestor = false;
            let mut ancestor = record.parent;
            while let Some(taffy) = ancestor {
                let Some(&ancestor_index) = indices.get(&u64::from(taffy)) else {
                    break;
                };
                let ancestor_record = &builder.records[ancestor_index];
                multicol_ancestor |= ancestor_record.column_count.is_some()
                    || ancestor_record.column_width.is_some();
                ancestor = ancestor_record.parent;
            }
            // The root inline box is viewport-sized, so descendant floats cannot narrow it.
            // Other fill-available boxes can be affected by a float in their formatting
            // context; without a same-context proof, any float in the layout tree stays unsafe.
            if record.width_auto != Some(true)
                || record.float.is_some()
                || multicol_ancestor
                || style.aspect_ratio.is_some()
                || !container_fill_margins_absolute_or_auto(style)
                || !container_definite_input_proven(builder, record, style, axis)
                || (record.parent.is_some()
                    && builder
                        .records
                        .iter()
                        .any(|candidate| candidate.float.is_some()))
                || !matches!(
                    record.position.as_deref(),
                    None | Some("static" | "relative" | "sticky")
                )
                || !matches!(
                    record.display.as_deref(),
                    Some("block" | "flow-root" | "list-item" | "flex" | "grid")
                )
            {
                return false;
            }
            let Some(parent) = record.parent else {
                return true;
            };
            let Some(&parent_index) = indices.get(&u64::from(parent)) else {
                return false;
            };
            let Ok(parent_style) = builder.tree.style(parent) else {
                return false;
            };
            if matches!(parent_style.display, Display::Flex | Display::Grid)
                || matches!(
                    builder.records[parent_index].display.as_deref(),
                    Some("inline")
                )
            {
                return false;
            }
            container_axis_input_independent(builder, indices, parent_index, axis, depth + 1)
        }
        _ => false,
    }
}

fn container_type_establishes(container_type: Option<&str>, axis: ContainerAxis) -> bool {
    match container_type {
        Some("size") => true,
        Some("inline-size") => axis == ContainerAxis::Inline,
        _ => false,
    }
}

/// The proof accepts only display values whose validity and principal-box type are
/// both known. CSS has other display forms to which size containment can apply, but
/// an invalid or unsupported keyword must never fall through as if it were a block.
fn container_display_supports_size_containment(display: Option<&str>) -> bool {
    matches!(
        display,
        Some(
            "block"
                | "flow-root"
                | "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "inline-block"
        )
    )
}

fn container_axis_basis(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
) -> Result<Option<f64>, LayoutError> {
    let mut uncertain_container_type = false;
    let mut parent = builder.records[index].parent;
    while let Some(taffy) = parent {
        let Some(&parent_index) = indices.get(&u64::from(taffy)) else {
            break;
        };
        let candidate = &builder.records[parent_index];
        if container_type_establishes(candidate.container_type.as_deref(), axis) {
            if writing_mode_axis_unproven(builder, parent_index)
                || !container_display_supports_size_containment(candidate.display.as_deref())
                || !container_dimension_proven(candidate, axis)
                || !container_axis_input_independent(builder, indices, parent_index, axis, 0)
            {
                return Ok(None);
            }
            let layout = builder
                .tree
                .layout(candidate.taffy)
                .map_err(|error| LayoutError(error.to_string()))?;
            let content = match axis {
                ContainerAxis::Inline => layout_content_width(layout),
                ContainerAxis::Block => layout_content_height(layout),
            };
            // Container queries and container-query units use the unscaled CSS-pixel
            // size of the query container. The solver's content box is scaled, so
            // remove the container's own effective zoom before deriving one unit;
            // the consuming element's effective zoom is applied separately later.
            let unscaled_content = content / positive_zoom(candidate.effective_zoom);
            return (unscaled_content.is_finite())
                .then_some(Some(unscaled_content / 100.0))
                .ok_or_else(|| LayoutError("non-finite query-container content box".to_owned()));
        }
        if candidate.container_type_unknown {
            uncertain_container_type = true;
        }
        parent = candidate.parent;
    }
    if uncertain_container_type || writing_mode_axis_unproven(builder, index) {
        Ok(None)
    } else {
        Ok(Some(container_axis_fallback(builder.env, axis)))
    }
}

fn container_unit_bases(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
) -> Result<ContainerUnitBases, LayoutError> {
    Ok(ContainerUnitBases {
        inline: container_axis_basis(builder, indices, index, ContainerAxis::Inline)?,
        block: container_axis_basis(builder, indices, index, ContainerAxis::Block)?,
    })
}

fn container_axis_type_unknown(
    records: &[Record],
    indices: &BTreeMap<u64, usize>,
    index: usize,
    axis: ContainerAxis,
) -> bool {
    let mut parent = records[index].parent;
    while let Some(taffy) = parent {
        let Some(&parent_index) = indices.get(&u64::from(taffy)) else {
            break;
        };
        let candidate = &records[parent_index];
        if container_type_establishes(candidate.container_type.as_deref(), axis) {
            return false;
        }
        if candidate.container_type_unknown {
            return true;
        }
        parent = candidate.parent;
    }
    false
}

fn text_contains_container_unit(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if !bytes[at].is_ascii_alphabetic() {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_alphabetic() {
            at += 1;
        }
        if ["cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax"]
            .iter()
            .any(|unit| text[start..at].eq_ignore_ascii_case(unit))
        {
            return true;
        }
    }
    false
}

fn numeric_container_length_text(text: &str) -> Option<sm::Length> {
    let text = calc_declaration_value_text(text);
    for (suffix, unit) in [
        ("cqmin", sm::LengthUnit::Cqmin),
        ("cqmax", sm::LengthUnit::Cqmax),
        ("cqw", sm::LengthUnit::Cqw),
        ("cqh", sm::LengthUnit::Cqh),
        ("cqi", sm::LengthUnit::Cqi),
        ("cqb", sm::LengthUnit::Cqb),
    ] {
        if let Some(number) = text.strip_suffix(suffix)
            && let Ok(value) = number.trim().parse::<f64>()
            && value.is_finite()
        {
            return Some(sm::Length { value, unit });
        }
    }
    None
}

fn resolve_container_length(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<f64> {
    if container_query_unit(length.unit) {
        return Some(length.value * bases.unit(length.unit)?);
    }
    if length.unit == sm::LengthUnit::Percent {
        // Percentage bases differ by property and layout state. The existing percentage
        // calculation passes own those cases; do not turn an unknown basis into zero here.
        return None;
    }
    value_length_px(
        &sm::StyleValue::Length {
            value: length.value,
            unit: length.unit,
        },
        env,
        font_size,
        0.0,
    )
}

fn resolve_container_value(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<f64> {
    match value {
        sm::StyleValue::Length { value, unit } => resolve_container_length(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            env,
            font_size,
            bases,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(
            resolve_container_length(preferred, env, font_size, bases)?.clamp(
                resolve_container_length(min, env, font_size, bases)?,
                resolve_container_length(max, env, font_size, bases)?,
            ),
        ),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| resolve_container_value(value, env, font_size, bases)),
        sm::StyleValue::Unresolved {
            text, refinement, ..
        } => refinement
            .as_deref()
            .and_then(|value| resolve_container_value(value, env, font_size, bases))
            .or_else(|| {
                numeric_container_length_text(text)
                    .and_then(|length| resolve_container_length(&length, env, font_size, bases))
            }),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}

fn resolve_container_calc(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<f64> {
    let text = unresolved_calc_text(value)?;
    let parts = parse_calc_length_calc(text, env, font_size, 0.0, Some(bases))?;
    if parts.percent != 0.0 {
        return None;
    }
    parts.total_px(0.0, Some(bases))
}

/// Substitute each container-query track length with its resolved pixel length, keeping
/// fractions, percentages, keywords and other units symbolic for the solver. One
/// unresolvable container length fails the whole track list: a partially substituted
/// template would silently change every track's meaning.
fn resolve_container_tracks(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    bases: ContainerUnitBases,
) -> Option<Vec<sm::GridTrack>> {
    fn substitute(
        track: &sm::GridTrack,
        env: LayoutEnvironment,
        font_size: f64,
        bases: ContainerUnitBases,
    ) -> Option<sm::GridTrack> {
        Some(match track {
            sm::GridTrack::Length(length) if length_has_container_query(length) => {
                sm::GridTrack::Length(sm::Length {
                    value: resolve_container_length(length, env, font_size, bases)?,
                    unit: sm::LengthUnit::Px,
                })
            }
            sm::GridTrack::Length(length) => sm::GridTrack::Length(length.clone()),
            sm::GridTrack::MinMax(minmax) => sm::GridTrack::MinMax(sm::MinMaxTrack {
                min: Box::new(substitute(&minmax.min, env, font_size, bases)?),
                max: Box::new(substitute(&minmax.max, env, font_size, bases)?),
            }),
            sm::GridTrack::Fraction(fraction) => sm::GridTrack::Fraction(fraction.clone()),
            sm::GridTrack::Keyword(keyword) => sm::GridTrack::Keyword(*keyword),
        })
    }
    let sm::StyleValue::Tracks { tracks } = value else {
        return None;
    };
    tracks
        .iter()
        .map(|track| substitute(track, env, font_size, bases))
        .collect()
}

fn container_property_name(property: sm::StyleProperty) -> String {
    serde_json::to_string(&property)
        .unwrap_or_else(|_| "style".to_owned())
        .trim_matches('"')
        .to_owned()
}

fn nonpositive_container_length_allowed(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
    )
}

fn set_resolved_container_length(
    taffy_style: &mut taffy::Style,
    property: sm::StyleProperty,
    px: f64,
    overrides: StyleOverrideFacts,
) {
    use sm::StyleProperty as P;
    let signed = px as f32;
    let positive = if nonpositive_container_length_allowed(property) {
        signed
    } else {
        px.max(0.0) as f32
    };
    match property {
        P::Width => taffy_style.size.width = Dimension::length(positive),
        P::Height => taffy_style.size.height = Dimension::length(positive),
        P::MinWidth => taffy_style.min_size.width = LengthPercentageAuto::length(positive),
        P::MinHeight => taffy_style.min_size.height = LengthPercentageAuto::length(positive),
        P::MaxWidth => taffy_style.max_size.width = LengthPercentageAuto::length(positive),
        P::MaxHeight => taffy_style.max_size.height = LengthPercentageAuto::length(positive),
        P::FlexBasis => taffy_style.flex_basis = Dimension::length(positive),
        P::Top => taffy_style.inset.top = LengthPercentageAuto::length(signed),
        P::Right => taffy_style.inset.right = LengthPercentageAuto::length(signed),
        P::Bottom => taffy_style.inset.bottom = LengthPercentageAuto::length(signed),
        P::Left => taffy_style.inset.left = LengthPercentageAuto::length(signed),
        P::PaddingTop => taffy_style.padding.top = LengthPercentage::length(positive),
        P::PaddingBottom => taffy_style.padding.bottom = LengthPercentage::length(positive),
        P::PaddingStart => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.padding.right = LengthPercentage::length(positive);
            } else {
                taffy_style.padding.left = LengthPercentage::length(positive);
            }
        }
        P::PaddingEnd => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.padding.left = LengthPercentage::length(positive);
            } else {
                taffy_style.padding.right = LengthPercentage::length(positive);
            }
        }
        P::MarginTop => taffy_style.margin.top = LengthPercentageAuto::length(signed),
        P::MarginBottom => taffy_style.margin.bottom = LengthPercentageAuto::length(signed),
        P::MarginStart => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.margin.right = LengthPercentageAuto::length(signed);
            } else {
                taffy_style.margin.left = LengthPercentageAuto::length(signed);
            }
        }
        P::MarginEnd => {
            if taffy_style.direction == Direction::Rtl {
                taffy_style.margin.left = LengthPercentageAuto::length(signed);
            } else {
                taffy_style.margin.right = LengthPercentageAuto::length(signed);
            }
        }
        P::RowGap => taffy_style.gap.height = LengthPercentage::length(positive),
        P::ColumnGap => taffy_style.gap.width = LengthPercentage::length(positive),
        P::Gap => {
            if !overrides.row_gap {
                taffy_style.gap.height = LengthPercentage::length(positive);
            }
            if !overrides.column_gap {
                taffy_style.gap.width = LengthPercentage::length(positive);
            }
        }
        P::BorderWidth => {
            if !overrides.border_top_width {
                taffy_style.border.top = LengthPercentage::length(positive);
            }
            if !overrides.border_right_width {
                taffy_style.border.right = LengthPercentage::length(positive);
            }
            if !overrides.border_bottom_width {
                taffy_style.border.bottom = LengthPercentage::length(positive);
            }
            if !overrides.border_left_width {
                taffy_style.border.left = LengthPercentage::length(positive);
            }
        }
        P::BorderTopWidth => taffy_style.border.top = LengthPercentage::length(positive),
        P::BorderRightWidth => taffy_style.border.right = LengthPercentage::length(positive),
        P::BorderBottomWidth => taffy_style.border.bottom = LengthPercentage::length(positive),
        P::BorderLeftWidth => taffy_style.border.left = LengthPercentage::length(positive),
        P::ColumnWidth => {}
        _ => {}
    }
}

enum ContainerScanUpdate {
    Length(f64),
    Tracks(Vec<sm::GridTrack>),
}

struct ContainerScan {
    updates: Vec<(
        NodeId,
        sm::StyleProperty,
        ContainerScanUpdate,
        StyleOverrideFacts,
    )>,
}

fn record_layout_env(base: LayoutEnvironment, record: &Record) -> LayoutEnvironment {
    let mut env = base;
    env.font = record.font;
    env.zoom = record.effective_zoom;
    env
}

fn scan_container_query_lengths(builder: &Builder<'_>) -> Result<ContainerScan, LayoutError> {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut updates = Vec::new();
    for (index, record) in builder.records.iter().enumerate() {
        if record.unresolved_values.is_empty() {
            continue;
        }
        let bases = container_unit_bases(builder, &indices, index)?;
        let env = record_layout_env(builder.env, record);
        let computed_env = env.without_zoom();
        for (property, value) in &record.unresolved_values {
            if !container_layout_property(*property) || !value_has_container_query(value) {
                continue;
            }
            let update = if grid_track_container_property(*property) {
                // Track substitution keeps computed pixels; grid track conversion below
                // applies the element's zoom together with every other track length.
                resolve_container_tracks(value, computed_env, record.font_size, bases)
                    .map(ContainerScanUpdate::Tracks)
            } else {
                // A substituted stand-alone length is installed directly as a used length,
                // so apply zoom once here. Percentage calc terms are outside this proven subset.
                resolve_container_value(value, computed_env, record.font_size, bases)
                    .or_else(|| {
                        resolve_container_calc(value, computed_env, record.font_size, bases)
                    })
                    .map(|px| px * positive_zoom(env.zoom))
                    .filter(|px| px.is_finite())
                    .map(ContainerScanUpdate::Length)
            };
            if let Some(update) = update {
                updates.push((record.taffy, *property, update, record.overrides));
            }
        }
    }
    Ok(ContainerScan { updates })
}

fn apply_container_scan(
    builder: &mut Builder<'_>,
    scan: ContainerScan,
) -> Result<usize, LayoutError> {
    let mut changed = Vec::new();
    for (taffy, property, update, overrides) in scan.updates {
        let mut taffy_style = builder
            .tree
            .style(taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        let px = match update {
            ContainerScanUpdate::Length(px) => {
                set_resolved_container_length(&mut taffy_style, property, px, overrides);
                Some(px)
            }
            ContainerScanUpdate::Tracks(tracks) => {
                let Some(record) = builder.records.iter().find(|record| record.taffy == taffy)
                else {
                    continue;
                };
                let env = record_layout_env(builder.env, record);
                let value = sm::StyleValue::Tracks { tracks };
                match property {
                    sm::StyleProperty::GridTemplateColumns => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_template_columns = converted;
                    }
                    sm::StyleProperty::GridTemplateRows => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_template_rows = converted;
                    }
                    sm::StyleProperty::GridAutoColumns => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_auto_columns = converted;
                    }
                    sm::StyleProperty::GridAutoRows => {
                        let Some(converted) = grid_tracks(Some(&value), env, record.font_size)
                        else {
                            continue;
                        };
                        taffy_style.grid_auto_rows = converted;
                    }
                    _ => continue,
                }
                None
            }
        };
        builder
            .tree
            .set_style(taffy, taffy_style)
            .map_err(|error| LayoutError(error.to_string()))?;
        changed.push((taffy, property, px));
    }
    let count = changed.len();
    for (taffy, property, px) in changed {
        let Some(record) = builder
            .records
            .iter_mut()
            .find(|record| record.taffy == taffy)
        else {
            continue;
        };
        record.unresolved_values.remove(&property);
        let prefix = format!("{}:", container_property_name(property));
        record
            .unresolved
            .retain(|entry| !entry.starts_with(&prefix));
        let Some(px) = px else {
            continue;
        };
        if property == sm::StyleProperty::ColumnWidth {
            record.column_width = Some(px.max(0.0));
        }
        if property == sm::StyleProperty::ColumnGap
            || (property == sm::StyleProperty::Gap && !record.overrides.column_gap)
        {
            record.column_gap = Some(px.max(0.0));
        }
    }
    Ok(count)
}

fn mark_unproven_container_query_lengths(builder: &mut Builder<'_>) {
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let type_unknown: Vec<_> = (0..builder.records.len())
        .map(|index| {
            container_axis_type_unknown(&builder.records, &indices, index, ContainerAxis::Inline)
                || container_axis_type_unknown(
                    &builder.records,
                    &indices,
                    index,
                    ContainerAxis::Block,
                )
        })
        .collect();
    for index in 0..builder.records.len() {
        let pending: Vec<_> = builder.records[index]
            .unresolved_values
            .iter()
            .filter(|(property, value)| {
                container_layout_property(**property) && value_has_container_query(value)
            })
            .map(|(property, _)| *property)
            .collect();
        if pending.is_empty() {
            continue;
        }
        let suffix = if type_unknown[index] {
            "an ancestor container-type is unresolved"
        } else {
            "the query-container geometry is not proven"
        };
        for property in pending {
            let message = format!(
                "{}: container query length is unresolved because {suffix}",
                container_property_name(property)
            );
            if !builder.records[index].unresolved.contains(&message) {
                builder.records[index].unresolved.push(message);
            }
        }
    }
}

/// Resolve container-query lengths after a first solver pass has produced query-container
/// content boxes. Resolution is iterative because a container's own padding or border can use
/// units relative to an outer container; each successful outer resolution can prove the next
/// nested container's content box. The bounded loop leaves unresolved evidence in place when
/// that proof chain does not converge.
fn resolve_container_query_lengths(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    for _ in 0..8 {
        let scan = scan_container_query_lengths(builder)?;
        if scan.updates.is_empty() {
            break;
        }
        apply_container_scan(builder, scan)?;
        builder.compute_layout(root, available)?;
    }
    mark_unproven_container_query_lengths(builder);
    Ok(())
}

fn calc_length_property_name(property: sm::StyleProperty) -> Option<&'static str> {
    Some(match property {
        sm::StyleProperty::Width => "width",
        sm::StyleProperty::Height => "height",
        sm::StyleProperty::MinWidth => "minWidth",
        sm::StyleProperty::MaxWidth => "maxWidth",
        sm::StyleProperty::MinHeight => "minHeight",
        sm::StyleProperty::MaxHeight => "maxHeight",
        sm::StyleProperty::Top => "top",
        sm::StyleProperty::Right => "right",
        sm::StyleProperty::Bottom => "bottom",
        sm::StyleProperty::Left => "left",
        _ => return None,
    })
}

fn horizontal_calc_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::Width
            | sm::StyleProperty::MinWidth
            | sm::StyleProperty::MaxWidth
            | sm::StyleProperty::Left
            | sm::StyleProperty::Right
    )
}

fn vertical_calc_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::Height
            | sm::StyleProperty::MinHeight
            | sm::StyleProperty::MaxHeight
            | sm::StyleProperty::Top
            | sm::StyleProperty::Bottom
    )
}

fn set_resolved_calc_length(taffy_style: &mut taffy::Style, property: sm::StyleProperty, px: f64) {
    let size_px = px.max(0.0) as f32;
    match property {
        sm::StyleProperty::Width => taffy_style.size.width = Dimension::length(size_px),
        sm::StyleProperty::Height => taffy_style.size.height = Dimension::length(size_px),
        sm::StyleProperty::MinWidth => {
            taffy_style.min_size.width = LengthPercentageAuto::length(size_px)
        }
        sm::StyleProperty::MinHeight => {
            taffy_style.min_size.height = LengthPercentageAuto::length(size_px)
        }
        sm::StyleProperty::MaxWidth => {
            taffy_style.max_size.width = LengthPercentageAuto::length(size_px)
        }
        sm::StyleProperty::MaxHeight => {
            taffy_style.max_size.height = LengthPercentageAuto::length(size_px)
        }
        sm::StyleProperty::Top => taffy_style.inset.top = LengthPercentageAuto::length(px as f32),
        sm::StyleProperty::Right => {
            taffy_style.inset.right = LengthPercentageAuto::length(px as f32)
        }
        sm::StyleProperty::Bottom => {
            taffy_style.inset.bottom = LengthPercentageAuto::length(px as f32)
        }
        sm::StyleProperty::Left => taffy_style.inset.left = LengthPercentageAuto::length(px as f32),
        _ => {}
    }
}

fn absolute_containing_block_index(records: &[Record], index: usize) -> Option<usize> {
    let mut parent = records[index].parent;
    while let Some(taffy) = parent {
        let parent_index = records.iter().position(|record| record.taffy == taffy)?;
        let candidate = &records[parent_index];
        if candidate.positioned || candidate.transformed {
            return Some(parent_index);
        }
        parent = candidate.parent;
    }
    None
}

fn dimension_resolution_is_proven(record: &Record, horizontal: bool) -> bool {
    let prefixes: &[&str] = if horizontal {
        &["width:", "minWidth:", "maxWidth:"]
    } else {
        &["height:", "minHeight:", "maxHeight:"]
    };
    !record
        .unresolved
        .iter()
        .any(|entry| prefixes.iter().any(|prefix| entry.starts_with(prefix)))
}

// Check the original lengths before lowering. A clamp with percentage
// terms can otherwise look like a fixed length in the layout tree.
fn height_basis_uses_percentage(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> bool {
    use sm::StyleProperty as P;
    [
        P::Height,
        P::MinHeight,
        P::MaxHeight,
        P::PaddingTop,
        P::PaddingBottom,
        P::BorderTopWidth,
        P::BorderBottomWidth,
    ]
    .iter()
    .any(|property| values.get(property).is_some_and(length_contains_percentage))
}

// CSS Sizing 3 §3.3. A definite height supplies the content-box basis.
// Use only independent lengths: an earlier layout of an auto-sized ancestor
// may already depend on the child whose percentage we are trying to resolve.
fn independent_content_height(parent: &Record, style: &Style) -> Option<f64> {
    use taffy::style::{ExpandedLengthPercentage, ExpandedLengthPercentageAuto};
    if !matches!(
        parent.display.as_deref(),
        Some("block" | "inline-block" | "flex" | "inline-flex" | "flow-root")
    ) || parent.height_auto != Some(false)
        || parent.percentage_height_basis
        || parent.column_count.is_some()
        || parent.column_width.is_some()
        || parent.unresolved.iter().any(|entry| {
            crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
        })
    {
        return None;
    }
    let limit = |v: LengthPercentageAuto, default| match v.expand() {
        ExpandedLengthPercentageAuto::Auto => Some(default),
        ExpandedLengthPercentageAuto::Length(px) if px.is_finite() => Some(px),
        _ => None,
    };
    let mut height = style.size.height.into_option()?;
    if !height.is_finite() {
        return None;
    }
    height = height
        .min(limit(style.max_size.height, f32::INFINITY)?)
        .max(limit(style.min_size.height, 0.0)?);
    if style.box_sizing == BoxSizing::BorderBox {
        for edge in [
            style.padding.top,
            style.padding.bottom,
            style.border.top,
            style.border.bottom,
        ] {
            let ExpandedLengthPercentage::Length(px) = edge.expand() else {
                return None;
            };
            if !px.is_finite() || px < 0.0 {
                return None;
            }
            height -= px;
        }
    }
    Some(f64::from(height.max(0.0)))
}

fn pending_flow_height(record: &Record) -> Option<&str> {
    if record.unresolved_values.is_empty()
        || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        || record
            .unresolved
            .iter()
            .any(|s| s.starts_with("position:") || s.starts_with("display:"))
    {
        return None;
    }
    let sm::StyleValue::Unresolved { text, reason, .. } =
        record.unresolved_values.get(&sm::StyleProperty::Height)?
    else {
        return None;
    };
    (text.contains('%') && reason == sm::PENDING_CSS_CALCULATION).then_some(text)
}

// Records are built children first. Resolve outer heights first so a nested
// calculation can use a resolved height without a speculative layout pass.
fn resolve_flow_heights(builder: &mut Builder<'_>) -> Result<BTreeMap<u64, f64>, LayoutError> {
    let mut bases = BTreeMap::new();
    if !builder
        .records
        .iter()
        .any(|record| pending_flow_height(record).is_some())
    {
        return Ok(bases);
    }
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(i, r)| (u64::from(r.taffy), i))
        .collect();
    for i in (0..builder.records.len()).rev() {
        let record = &builder.records[i];
        let Some(text) = pending_flow_height(record) else {
            continue;
        };
        let Some(parent) = record
            .parent
            .and_then(|id| indices.get(&u64::from(id)))
            .map(|&idx| &builder.records[idx])
        else {
            continue;
        };
        let style_for = |r: &Record| {
            builder
                .tree
                .style(r.taffy)
                .map_err(|e| LayoutError(e.to_string()))
        };
        let parent_style = style_for(parent)?;
        let indefinite_flex_main_size = parent_style.display == Display::Flex
            && matches!(
                parent_style.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            );
        // A flex/grid ancestor of the parent can stretch or flex the parent away from
        // its specified height. That does not make the specified input circular here:
        // the post-layout check below compares the parent's used content height with
        // this basis and retries with the calculation unresolved if flex negotiation
        // disproved it.
        if parent_style.display == Display::Grid || indefinite_flex_main_size {
            continue;
        }
        let Some(basis) = independent_content_height(parent, parent_style) else {
            continue;
        };
        // Suppressed subtrees have no containing box to compare against.
        let mut cursor = Some(record);
        let mut hidden = false;
        while let Some(ancestor) = cursor {
            if style_for(ancestor)?.display == Display::None {
                hidden = true;
                break;
            }
            cursor = ancestor
                .parent
                .and_then(|id| indices.get(&u64::from(id)))
                .map(|&idx| &builder.records[idx]);
        }
        if hidden {
            continue;
        }
        let env = record_layout_env(builder.env, record);
        let Some(px) = parse_calc_length(text, env, record.font_size, basis) else {
            continue;
        };
        let height = px.max(0.0) as f32;
        if !height.is_finite() {
            continue;
        }
        bases.insert(u64::from(parent.taffy), basis);
        let mut style = style_for(record)?.clone();
        style.size.height = Dimension::length(height);
        builder
            .tree
            .set_style(record.taffy, style)
            .map_err(|e| LayoutError(e.to_string()))?;
        let record = &mut builder.records[i];
        record.height_auto = Some(false);
        record.unresolved_values.remove(&sm::StyleProperty::Height);
        record
            .unresolved
            .retain(|entry| !entry.starts_with("height:"));
    }
    Ok(bases)
}

// CSS Values 4 resolves a length-percentage calc once its percentage basis is definite:
// <https://www.w3.org/TR/css-values-4/#calc-computed-value>. For absolutely positioned boxes the
// containing block is the padding box of the nearest positioned ancestor (CSS Sizing 3 §2.1,
// <https://www.w3.org/TR/css-sizing-3/#containing-block>). That box is independent of the
// out-of-flow child, so a first layout pass proves the basis without turning unknown into zero.
fn resolve_absolute_percentage_calcs(
    builder: &mut Builder<'_>,
    viewport: Size2,
) -> Result<bool, LayoutError> {
    let mut updates = Vec::new();
    for (index, record) in builder.records.iter().enumerate() {
        let absolute = record.position.as_deref() == Some("absolute");
        if record.unresolved_values.is_empty() {
            continue;
        }
        let (basis_width, basis_height) = if !absolute {
            (Some(0.0), Some(0.0))
        } else if let Some(parent_index) = absolute_containing_block_index(&builder.records, index)
        {
            let parent = &builder.records[parent_index];
            let layout = builder
                .tree
                .layout(parent.taffy)
                .map_err(|error| LayoutError(error.to_string()))?;
            let width = f64::from(layout.size.width)
                - f64::from(layout.border.left)
                - f64::from(layout.border.right);
            let height = f64::from(layout.size.height)
                - f64::from(layout.border.top)
                - f64::from(layout.border.bottom);
            (
                (width >= 0.0 && dimension_resolution_is_proven(parent, true)).then_some(width),
                (height >= 0.0 && dimension_resolution_is_proven(parent, false)).then_some(height),
            )
        } else {
            (Some(viewport.width), Some(viewport.height))
        };
        for (property, value) in &record.unresolved_values {
            let horizontal = horizontal_calc_property(*property);
            let vertical = vertical_calc_property(*property);
            if !horizontal && !vertical {
                continue;
            }
            let Some(text) = unresolved_calc_text(value) else {
                continue;
            };
            // min/max can select a constant branch at zero even if the
            // actual expression depends on an unknown percentage basis.
            if !absolute && *property == sm::StyleProperty::Height && text.contains('%') {
                continue;
            }
            let basis = if horizontal {
                basis_width
            } else {
                basis_height
            };
            let Some(basis) = basis.filter(|basis| basis.is_finite()) else {
                continue;
            };
            let record_env = record_layout_env(builder.env, record);
            let Some((px, percent)) =
                parse_calc_length_parts(text, record_env, record.font_size, basis)
            else {
                continue;
            };
            if !absolute && percent != 0.0 {
                continue;
            }
            let resolved = px + percent * basis / 100.0;
            if !resolved.is_finite() {
                continue;
            }
            updates.push((record.taffy, *property, resolved));
        }
    }
    if updates.is_empty() {
        return Ok(false);
    }
    let mut changed = Vec::new();
    for (taffy, property, px) in updates {
        let mut taffy_style = builder
            .tree
            .style(taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        set_resolved_calc_length(&mut taffy_style, property, px);
        builder
            .tree
            .set_style(taffy, taffy_style)
            .map_err(|error| LayoutError(error.to_string()))?;
        changed.push((taffy, property));
    }
    for (taffy, property) in changed {
        if let Some(record) = builder
            .records
            .iter_mut()
            .find(|record| record.taffy == taffy)
        {
            record.unresolved_values.remove(&property);
            if let Some(name) = calc_length_property_name(property) {
                let prefix = format!("{name}:");
                record
                    .unresolved
                    .retain(|entry| !entry.starts_with(&prefix));
            }
        }
    }
    Ok(true)
}

fn absolute_root_box(builder: &Builder<'_>, root: NodeId) -> Result<BoxNode, LayoutError> {
    let mut by_id = BTreeMap::new();
    let mut children: BTreeMap<u64, Vec<NodeId>> = BTreeMap::new();
    for record in &builder.records {
        by_id.insert(u64::from(record.taffy), record);
        if let Some(parent) = record.parent {
            children
                .entry(u64::from(parent))
                .or_default()
                .push(record.taffy);
        }
    }
    let Some(root_record) = by_id.get(&u64::from(root)).copied() else {
        return Err(LayoutError("root layout record missing".to_owned()));
    };
    Ok(absolute_box(
        &by_id,
        &builder.tree,
        root_record,
        0.0,
        0.0,
        &children,
    ))
}

#[derive(Clone, Copy)]
struct BoxGeometry<'a> {
    node: &'a BoxNode,
    participating_bfc: &'a str,
    establishes_bfc: bool,
    float_applies: bool,
}

fn float_applies(fact: &NodeLayoutFacts, parent_display: Option<&str>) -> bool {
    fact.float.is_some()
        && !matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
        && !matches!(
            parent_display,
            Some("flex" | "inline-flex" | "grid" | "inline-grid")
        )
}

fn box_establishes_bfc(
    node: &BoxNode,
    facts: &LayoutFacts,
    root: bool,
    parent_display: Option<&str>,
) -> bool {
    if root {
        return true;
    }
    let Some(fact) = facts.get(&node.id) else {
        return false;
    };
    float_applies(fact, parent_display)
        // CSS Overflow 4 §continue: a line-clamp container is an independent BFC.
        || fact.max_lines.is_some()
        || matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
        || matches!(
            fact.display.as_deref(),
            Some(
                "flow-root"
                    | "inline-block"
                    | "table-cell"
                    | "table-caption"
                    | "flex"
                    | "inline-flex"
                    | "grid"
                    | "inline-grid"
            )
        )
        || fact
            .overflow_x
            .as_deref()
            .is_some_and(|value| value != "visible")
        || fact
            .overflow_y
            .as_deref()
            .is_some_and(|value| value != "visible")
}

fn collect_box_geometry<'a>(
    node: &'a BoxNode,
    facts: &'a LayoutFacts,
    participating_bfc: &'a str,
    root: bool,
    parent_display: Option<&'a str>,
    out: &mut Vec<BoxGeometry<'a>>,
) {
    let establishes = box_establishes_bfc(node, facts, root, parent_display);
    let float_applies = facts
        .get(&node.id)
        .is_some_and(|fact| float_applies(fact, parent_display));
    out.push(BoxGeometry {
        node,
        participating_bfc,
        establishes_bfc: establishes,
        float_applies,
    });
    let child_bfc = if establishes {
        node.id.as_str()
    } else {
        participating_bfc
    };
    let display = facts.get(&node.id).and_then(|fact| fact.display.as_deref());
    for child in &node.children {
        collect_box_geometry(child, facts, child_bfc, false, display, out);
    }
}

/// Margin-box rectangles of floats, translated into each inline container's content
/// coordinate system. Only floats participating in the same block formatting context
/// shorten that container's line boxes (CSS 2.1 §9.4.2, §9.5 and §10.6.7).
fn float_line_constraints(
    root_box: &BoxNode,
    facts: &LayoutFacts,
) -> BTreeMap<String, Vec<FloatRect>> {
    let mut geometry = Vec::new();
    collect_box_geometry(
        root_box,
        facts,
        root_box.id.as_str(),
        true,
        None,
        &mut geometry,
    );
    let floats: Vec<_> = geometry
        .iter()
        .filter_map(|entry| {
            if !entry.float_applies {
                return None;
            }
            let fact = facts.get(&entry.node.id)?;
            let side = fact.float.as_deref()?;
            Some((
                entry.participating_bfc,
                entry.node,
                fact.margin,
                side == "left",
            ))
        })
        .collect();
    let mut out = BTreeMap::<String, Vec<FloatRect>>::new();
    for target in &geometry {
        let target_bfc = if target.establishes_bfc {
            target.node.id.as_str()
        } else {
            target.participating_bfc
        };
        let content_x = target.node.x + target.node.border.left + target.node.padding.left;
        let content_y = target.node.y + target.node.border.top + target.node.padding.top;
        let rects: Vec<FloatRect> = floats
            .iter()
            .filter(|(float_bfc, float_node, _, _)| {
                *float_bfc == target_bfc && float_node.id != target.node.id
            })
            .map(|(_, float_node, margin, left_float)| FloatRect {
                top: float_node.y - margin.top - content_y,
                bottom: float_node.y + float_node.height + margin.bottom - content_y,
                left: float_node.x - margin.left - content_x,
                right: float_node.x + float_node.width + margin.right - content_x,
                left_float: *left_float,
            })
            .collect();
        if !rects.is_empty() {
            out.insert(target.node.id.clone(), rects);
        }
    }
    out
}

fn update_float_line_contexts(
    builder: &mut Builder<'_>,
    constraints: &BTreeMap<String, Vec<FloatRect>>,
) -> Result<Vec<String>, LayoutError> {
    let mut updates = Vec::new();
    for record in &mut builder.records {
        if record.inline_tokens.is_empty() {
            continue;
        }
        let rects = constraints
            .get(&record.model_id)
            .cloned()
            .unwrap_or_default();
        if !rects.is_empty() && record.inline_tokens.iter().any(has_anywhere) {
            record_unresolved(record, "overflow-wrap anywhere with variable float widths");
        }
        let current = builder
            .tree
            .get_node_context(record.taffy)
            .map(|context| context.float_rects.as_slice())
            .unwrap_or(&[]);
        if current != rects.as_slice() {
            updates.push((record.taffy, record.model_id.clone(), rects));
        }
    }
    let updated_ids = updates
        .iter()
        .map(|(_, model_id, _)| model_id.clone())
        .collect::<Vec<_>>();
    for (node, _, rects) in updates {
        if let Some(context) = builder.tree.get_node_context_mut(node) {
            context.float_rects = rects;
        }
        builder
            .tree
            .mark_dirty(node)
            .map_err(|error| LayoutError(error.to_string()))?;
    }
    Ok(updated_ids)
}

fn inline_layout_declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
    location: &sm::Location,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: String::new(),
            location: location.clone(),
        },
    }
}

fn inline_subtree_model(
    mut element: sm::Element,
    inherited: &ComputedStyle,
    overrides: Vec<(sm::StyleProperty, sm::StyleValue)>,
) -> sm::SourceModel {
    let location = element.location.clone();
    let mut style: Vec<sm::StyleDeclaration> = inherited
        .values
        .iter()
        .filter(|(property, _)| crate::style::inherited(**property))
        .map(|(property, value)| inline_layout_declaration(*property, value.clone(), &location))
        .collect();
    style.extend(element.style);
    for (property, value) in overrides {
        style.retain(|declaration| declaration.property != property);
        style.push(inline_layout_declaration(property, value, &location));
    }
    element.style = style;
    sm::SourceModel {
        schema_version: sm::SCHEMA_VERSION,
        extractor: sm::Extractor {
            name: "layout-inline-subtree".to_owned(),
            version: "0".to_owned(),
        },
        files: Vec::new(),
        screens: Vec::new(),
        components: vec![sm::Component {
            id: "inline-subtree".to_owned(),
            name: "Inline subtree".to_owned(),
            location,
            slots: Vec::new(),
            root: sm::Node::Element(element),
        }],
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: None,
        motion: Vec::new(),
        item_schemas: Vec::new(),
        session_reads: Vec::new(),
        session_writes: Vec::new(),
        fetch_reads: Vec::new(),
        tokens: Vec::new(),
        edges: Vec::new(),
        redirect_edges: Vec::new(),
        diagnostics: Vec::new(),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
    }
}

fn apply_resolved_atomic_child_heights(element: &mut sm::Element, items: &[InlineItem]) {
    let visual_children = if element.light_children_are_rendered() {
        element.children.as_mut_slice()
    } else {
        &mut []
    };
    for child in visual_children {
        let sm::Node::Element(child) = child else {
            continue;
        };
        let resolved = items
            .iter()
            .find(|item| item.id == child.id)
            .and_then(|item| {
                item.resolved_percent_height.map(|(border_height, _)| {
                    (border_height, item.content_box, item.vertical_extras)
                })
            });
        if let Some((border_height, content_box, vertical_extras)) = resolved {
            let specified = if content_box {
                (border_height - vertical_extras).max(0.0)
            } else {
                border_height
            };
            child
                .style
                .retain(|declaration| declaration.property != sm::StyleProperty::Height);
            let location = child.location.clone();
            child.style.push(inline_layout_declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Length {
                    value: specified,
                    unit: sm::LengthUnit::Px,
                },
                &location,
            ));
            continue;
        }
    }
}

fn inline_subtree_layout_pass(
    model: &sm::SourceModel,
    input: &LayoutInput,
    width_space: RootWidthSpace,
    width_basis: Option<f64>,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    layout_impl(
        model,
        input,
        measurer,
        &BTreeSet::new(),
        true,
        width_space,
        width_basis,
    )
}

fn mark_atomic_external_positioned_unknown(
    node: &mut BoxNode,
    facts: &LayoutFacts,
    positioned_ancestor_inside: bool,
) {
    let position = facts
        .get(&node.id)
        .and_then(|fact| fact.position.as_deref());
    let external_absolute = position == Some("absolute") && !positioned_ancestor_inside;
    let fixed = position == Some("fixed");
    if external_absolute || fixed {
        let reason = if fixed {
            "position: fixed box inside an atomic inline box uses the viewport containing block, which is not proven"
        } else {
            "position: absolute box inside an atomic inline box uses an external containing block, which is not proven"
        };
        push_unresolved_once(&mut node.unresolved, reason);
    }
    let positioned_inside =
        positioned_ancestor_inside || position.is_some_and(|position| position != "static");
    for child in &mut node.children {
        mark_atomic_external_positioned_unknown(child, facts, positioned_inside);
    }
}

struct AtomicInlineProbeInput<'a> {
    element: &'a sm::Element,
    style: &'a ComputedStyle,
    inherited: &'a ComputedStyle,
    env: LayoutEnvironment,
    display: &'a str,
}

fn inline_atomic_subtree_probe(
    input: AtomicInlineProbeInput<'_>,
    width_basis: Option<f64>,
    fallback_width: Option<f64>,
    outer_height_basis: AtomicOuterHeightBasis,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxNode, LayoutFacts), LayoutError> {
    use sm::StyleProperty as P;
    let AtomicInlineProbeInput {
        element,
        style,
        inherited,
        env,
        display,
    } = input;
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let percent_base = width_basis.unwrap_or(env.width);
    let zoom = positive_zoom(env.zoom);
    let local_zoom = local_zoom_factor(&style.values).0;
    let inherited_zoom = positive_zoom(zoom / positive_zoom(local_zoom));
    let (horizontal_start, horizontal_end, _, _) =
        inline_box_extras_with_percent_basis(style, env, font_size, percent_base);
    let border_box = keyword(&style.values, P::BoxSizing) == Some("border-box");
    let fallback_length = |width: f64| {
        let width = if border_box {
            width + horizontal_start + horizontal_end
        } else {
            width
        };
        Some(sm::StyleValue::Length {
            value: unzoomed_used_length(width.max(0.0), zoom),
            unit: sm::LengthUnit::Px,
        })
    };
    let horizontal_extras = horizontal_start + horizontal_end;
    let horizontal_margins = inline_item_physical_margins(style, env, font_size)
        .map(|(left, right, _, _)| left + right)
        .unwrap_or(0.0);
    // Intrinsic probes report the root border box. CSS Sizing 3 §2.3 sizes
    // fit-content as a content-box size, while the available stretch fit already
    // excludes the atomic box's margins, border and padding.
    let content_width_length = |content_width: f64| {
        let width = if border_box {
            content_width + horizontal_extras
        } else {
            content_width
        };
        Some(sm::StyleValue::Length {
            value: unzoomed_used_length(width.max(0.0), zoom),
            unit: sm::LengthUnit::Px,
        })
    };
    let fit_width = || {
        Some(sm::StyleValue::Keyword {
            value: "fit".to_owned(),
        })
    };
    let input = LayoutInput {
        component: "inline-subtree".to_owned(),
        width: env.width,
        height: env.height,
        root_font_size: Some(env.root_font_size),
        font_scale: Some(env.font_scale),
        zoom: Some(inherited_zoom),
        color_scheme: Some(if env.dark { "dark" } else { "light" }.to_owned()),
    };
    // A percentage vertical size of the atomic root depends on the outer block
    // containing block, not on the viewport-height input of this independent probe.
    // A proven indefinite containing block makes the percentage auto (CSS2 §10.5);
    // a definite flex/grid or specified basis supplies the percentage basis. Only
    // a genuinely unproven basis keeps explicit unresolved evidence.
    let mut vertical_size_reasons = Vec::new();
    let mut vertical_size_overrides = Vec::new();
    for property in [P::Height, P::MinHeight, P::MaxHeight] {
        let typed_value = style
            .values
            .get(&property)
            .filter(|value| length_contains_percentage(value));
        let calc_text = pending_percentage_calc_text(style, property);
        if typed_value.is_none() && calc_text.is_none() {
            continue;
        }
        let resolved = match outer_height_basis {
            AtomicOuterHeightBasis::Definite(basis) => {
                if let Some(value) = typed_value {
                    value_length_px(value, env, font_size, basis)
                } else if let Some(text) = calc_text {
                    // Element-relative font metrics are not established for this
                    // standalone probe. Percent, viewport, px, rem/em and other
                    // metrics-independent terms still resolve exactly.
                    let mut calc_env = env;
                    calc_env.font = FontUnitMetrics::default();
                    parse_calc_length(text, calc_env, font_size, basis)
                } else {
                    None
                }
                .filter(|px| px.is_finite())
            }
            AtomicOuterHeightBasis::Auto | AtomicOuterHeightBasis::Unproven => None,
        };
        if let Some(px) = resolved {
            vertical_size_overrides.push((
                property,
                sm::StyleValue::Length {
                    value: unzoomed_used_length(px.max(0.0), zoom),
                    unit: sm::LengthUnit::Px,
                },
            ));
            continue;
        }
        if typed_value.is_none()
            && calc_text.is_some()
            && matches!(outer_height_basis, AtomicOuterHeightBasis::Definite(_))
        {
            // The basis is proven, but another calc term is not. The unresolved
            // declaration already carries that evidence and never reaches the
            // viewport-backed solver, so do not replace it with a misleading
            // basis error.
            continue;
        }
        let indefinite_value = match property {
            P::Height => sm::StyleValue::Keyword {
                value: "auto".to_owned(),
            },
            // CSS2 §10.7: with an indefinite containing-block height a percentage
            // minimum behaves as its zero initial value and a percentage maximum
            // as `none`.
            P::MinHeight => sm::StyleValue::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            },
            _ => sm::StyleValue::Keyword {
                value: "none".to_owned(),
            },
        };
        vertical_size_overrides.push((property, indefinite_value));
        if outer_height_basis == AtomicOuterHeightBasis::Unproven {
            vertical_size_reasons.push(format!(
                "{}: atomic inline percentage height basis is not proven",
                container_property_name(property)
            ));
        } else if matches!(outer_height_basis, AtomicOuterHeightBasis::Definite(_)) {
            vertical_size_reasons.push(format!(
                "{}: atomic inline percentage height term is not proven",
                container_property_name(property)
            ));
        }
    }
    let pass = |width_override: Option<sm::StyleValue>,
                width_space: RootWidthSpace,
                measurer: &mut dyn TextMeasurer| {
        let mut overrides = vertical_size_overrides.clone();
        if let Some(width) = width_override {
            overrides.push((P::Width, width));
        }
        let model = inline_subtree_model(element.clone(), inherited, overrides);
        inline_subtree_layout_pass(&model, &input, width_space, width_basis, measurer)
    };
    let auto_width = !style.unresolved_values.contains_key(&P::Width)
        && match style.values.get(&P::Width) {
            None => true,
            Some(sm::StyleValue::Keyword { value }) => value == "auto",
            Some(_) => false,
        };
    let mut intrinsic_width_unproven = false;
    let width_override = if auto_width {
        let max_probe = pass(None, RootWidthSpace::MaxContent, measurer).ok();
        let min_probe = pass(None, RootWidthSpace::MinContent, measurer).ok();
        let intrinsic = max_probe.and_then(|(max_tree, _)| {
            min_probe.and_then(|(min_tree, _)| {
                let preferred = (max_tree.root.width - horizontal_extras).max(0.0);
                let preferred_minimum = (min_tree.root.width - horizontal_extras).max(0.0);
                (preferred.is_finite() && preferred_minimum.is_finite())
                    .then_some((preferred_minimum.min(preferred), preferred))
            })
        });
        if let Some((preferred_minimum, preferred)) = intrinsic {
            // CSS 2.1 §10.3.9 and CSS Sizing 3 §2.3 shrink-to-fit:
            // min(max(preferred minimum, available), preferred), with all three
            // values in the content box. This first pass uses the inline formatter's
            // current containing width; the final line pass validates that basis.
            let available =
                (width_basis.unwrap_or(env.width) - horizontal_margins - horizontal_extras)
                    .max(0.0);
            let content_width = preferred.min(preferred_minimum.max(available));
            content_width_length(content_width)
        } else {
            intrinsic_width_unproven = true;
            match (display, fallback_width) {
                ("inline-block", Some(width)) => fallback_length(width),
                _ => fit_width(),
            }
        }
    } else {
        None
    };
    let (tree, mut facts) = pass(width_override, RootWidthSpace::Definite, measurer)?;
    let mut root = tree.root;
    if intrinsic_width_unproven {
        push_unresolved_once(
            &mut root.unresolved,
            "width: atomic inline intrinsic size is not proven",
        );
    }
    for reason in vertical_size_reasons {
        if !root.unresolved.contains(&reason) {
            root.unresolved.push(reason);
        }
    }
    // An out-of-flow descendant whose containing block is outside this independent
    // subtree cannot be placed from the subtree alone. Keep its box unknown rather than
    // translating viewport/outer-ancestor coordinates as if they were local to the
    // atomic box. Descendants contained by a positioned box inside the subtree remain
    // proven by that nested layout.
    let root_positioned = keyword(&style.values, P::Position).is_some_and(|p| p != "static");
    mark_atomic_external_positioned_unknown(&mut root, &facts, root_positioned);
    // The nested root is the same source element as the outer atomic inline item. The
    // outer item fact carries its inline participation; descendant facts carry the
    // formatting context inside the independent atomic box.
    facts.remove(&element.id);
    Ok((root, facts))
}

fn prepare_inline_out_of_flow(builder: &mut Builder<'_>) -> Result<(), LayoutError> {
    struct Job {
        record_index: usize,
        item_index: usize,
        model: sm::SourceModel,
        input: LayoutInput,
    }
    let mut jobs = Vec::new();
    for (record_index, record) in builder.records.iter().enumerate() {
        if !record.inline_items.iter().any(|item| {
            item.subtree
                .as_ref()
                .is_some_and(|subtree| !subtree.out_of_flow.is_empty())
        }) {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let border_left = f64::from(layout.border.left);
        let padding_left = f64::from(layout.padding.left);
        let content_width = (f64::from(layout.size.width)
            - border_left
            - f64::from(layout.border.right)
            - padding_left
            - f64::from(layout.padding.right))
        .max(0.0);
        let container_line_height = record
            .inline_tokens
            .iter()
            .map(|token| token.line_height)
            .fold(0.0f64, f64::max);
        let first_line_indent = builder
            .tree
            .get_node_context(record.taffy)
            .and_then(|context| {
                context
                    .text_indent
                    .as_ref()
                    .and_then(|indent| indent.px(Some(content_width), false))
            })
            .unwrap_or(0.0);
        let bounds = inline_item_bounds_with_items_and_indent(
            &record.inline_tokens,
            &record.inline_items,
            content_width,
            container_line_height,
            record.inline_align.as_deref(),
            record.inline_no_wrap,
            builder
                .tree
                .get_node_context(record.taffy)
                .map(|context| context.float_rects.as_slice())
                .unwrap_or(&[]),
            first_line_indent,
            Some(record.container_strut),
        );
        for (item_index, item) in record.inline_items.iter().enumerate() {
            let Some(subtree) = item.subtree.as_ref() else {
                continue;
            };
            if subtree.out_of_flow.is_empty() || subtree.root.is_some() {
                continue;
            }
            let Some((left, top, right, bottom)) = bounds.get(item_index).copied().flatten() else {
                continue;
            };
            let border_width = (right - left).max(0.0);
            let border_height = (bottom - top).max(0.0);
            let horizontal_extras = item.horizontal_start + item.horizontal_end;
            let vertical_extras = item.vertical_start + item.vertical_end;
            let width = if subtree.content_box {
                (border_width - horizontal_extras).max(0.0)
            } else {
                border_width
            };
            let height = if subtree.content_box {
                (border_height - vertical_extras).max(0.0)
            } else {
                border_height
            };
            let mut element = subtree.element.clone();
            element.children = subtree.out_of_flow.clone();
            let model = inline_subtree_model(
                element,
                &subtree.inherited,
                vec![
                    (
                        sm::StyleProperty::Width,
                        sm::StyleValue::Length {
                            value: unzoomed_used_length(width, subtree.env.zoom),
                            unit: sm::LengthUnit::Px,
                        },
                    ),
                    (
                        sm::StyleProperty::Height,
                        sm::StyleValue::Length {
                            value: unzoomed_used_length(height, subtree.env.zoom),
                            unit: sm::LengthUnit::Px,
                        },
                    ),
                ],
            );
            let input = LayoutInput {
                component: "inline-subtree".to_owned(),
                width: subtree.env.width,
                height: subtree.env.height,
                root_font_size: Some(subtree.env.root_font_size),
                font_scale: Some(subtree.env.font_scale),
                zoom: Some(subtree.inherited_zoom),
                color_scheme: Some(if subtree.env.dark { "dark" } else { "light" }.to_owned()),
            };
            jobs.push(Job {
                record_index,
                item_index,
                model,
                input,
            });
        }
    }
    for job in jobs {
        let (tree, facts) =
            layout_model_with_facts(&job.model, &job.input, &mut *builder.measurer)?;
        // Extracted floats are removed from the inline contents before the atomic box is
        // measured. That is sound only while they do not increase the box's automatic or
        // min-height bottom; otherwise the independent formatting context would have been
        // taller (CSS 2.1 §10.6.7) and the measured size used for the subtree was wrong.
        let float_overflows = tree.root.children.iter().any(|child| {
            facts.get(&child.id).is_some_and(|fact| {
                fact.float.is_some()
                    && child.y + child.height + fact.margin.bottom
                        > tree.root.y + tree.root.height + 0.01
            })
        });
        if let Some(item) = builder
            .records
            .get_mut(job.record_index)
            .and_then(|record| record.inline_items.get_mut(job.item_index))
            && let Some(subtree) = item.subtree.as_mut()
        {
            if float_overflows {
                let reason =
                    "float: float height inside an atomic inline box is not proven".to_owned();
                if !item.unresolved.contains(&reason) {
                    item.unresolved.push(reason);
                }
            }
            subtree.root = Some(Box::new(tree.root));
        }
        builder.inline_facts.extend(facts);
    }
    Ok(())
}

fn record_unresolved(record: &mut Record, reason: &str) {
    if !record.unresolved.iter().any(|entry| entry == reason) {
        record.unresolved.push(reason.to_owned());
    }
}

fn layout_content_width(layout: &taffy::Layout) -> f64 {
    (f64::from(layout.size.width)
        - f64::from(layout.border.left)
        - f64::from(layout.border.right)
        - f64::from(layout.padding.left)
        - f64::from(layout.padding.right))
    .max(0.0)
}

fn layout_content_height(layout: &taffy::Layout) -> f64 {
    (f64::from(layout.size.height)
        - f64::from(layout.border.top)
        - f64::from(layout.border.bottom)
        - f64::from(layout.padding.top)
        - f64::from(layout.padding.bottom))
    .max(0.0)
}

#[derive(Clone, Copy)]
struct MulticolChildMeasure {
    height: f64,
    margin_top: f64,
    margin_bottom: f64,
}

impl MulticolChildMeasure {
    fn from_layout(layout: &taffy::Layout) -> Self {
        Self {
            height: f64::from(layout.size.height),
            margin_top: f64::from(layout.margin.top),
            margin_bottom: f64::from(layout.margin.bottom),
        }
    }

    fn from_box(child: &BoxNode, facts: &MulticolRecordFacts) -> Self {
        Self {
            height: child.height,
            margin_top: facts.margin.top,
            margin_bottom: facts.margin.bottom,
        }
    }
}

fn multicol_vertical_gap(previous_bottom: f64, next_top: f64) -> f64 {
    // The supported margin subset is non-negative, so sibling margins collapse to the larger one.
    previous_bottom.max(next_top)
}

fn multicol_single_column_height(measures: &[MulticolChildMeasure]) -> f64 {
    let mut height = 0.0;
    let mut previous_bottom = 0.0;
    for (index, item) in measures.iter().enumerate() {
        if index == 0 {
            height += item.margin_top.max(0.0);
        } else {
            height += multicol_vertical_gap(previous_bottom, item.margin_top);
        }
        height += item.height;
        previous_bottom = item.margin_bottom;
    }
    height
}

/// Distribute unbreakable boxes in flow order. Margins between boxes in one column count as
/// ordinary adjoining sibling margins; margins adjoining a column break are truncated. The first
/// box's top margin is inside the multicol container, but a top margin at the start of a later
/// column is truncated (CSS Fragmentation 3 §4.1, measured against Chrome).
fn distribute_whole_boxes(
    measures: &[MulticolChildMeasure],
    column_count: usize,
    limit: f64,
) -> (Vec<(usize, f64)>, f64, bool) {
    let mut assignments = Vec::with_capacity(measures.len());
    let mut column = 0usize;
    let mut column_bottom = 0.0;
    let mut maximum = 0.0f64;
    let mut overflowed = false;
    let mut has_item = false;
    let mut previous_bottom = 0.0;
    for (index, item) in measures.iter().enumerate() {
        let mut item_y = if has_item {
            column_bottom + multicol_vertical_gap(previous_bottom, item.margin_top)
        } else if index == 0 {
            item.margin_top.max(0.0)
        } else {
            0.0
        };
        let mut next_bottom = item_y + item.height;
        if next_bottom > limit + 0.0001 {
            if has_item && column + 1 < column_count {
                column += 1;
                item_y = 0.0;
                next_bottom = item.height;
            } else {
                overflowed = true;
            }
        }
        if next_bottom > limit + 0.0001 {
            overflowed = true;
        }
        assignments.push((column, item_y));
        column_bottom = next_bottom;
        maximum = maximum.max(column_bottom);
        previous_bottom = item.margin_bottom;
        has_item = true;
    }
    (assignments, maximum, overflowed)
}

fn balanced_whole_box_limit(measures: &[MulticolChildMeasure], column_count: usize) -> f64 {
    let mut low = measures
        .iter()
        .enumerate()
        .map(|(index, item)| {
            item.height
                + if index == 0 {
                    item.margin_top.max(0.0)
                } else {
                    0.0
                }
        })
        .fold(0.0f64, f64::max);
    let mut high = multicol_single_column_height(measures).max(low);
    for _ in 0..48 {
        let middle = (low + high) / 2.0;
        let (_, _, overflowed) = distribute_whole_boxes(measures, column_count, middle);
        if overflowed {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

fn multicol_child_support_reason(child: &Record) -> Option<String> {
    if child.kind.starts_with("anonymous") {
        return Some(
            "multicol unresolved: text or anonymous content would fragment across columns"
                .to_owned(),
        );
    }
    if child.column_span.as_deref() == Some("all") {
        return Some(
            "multicol unresolved: column-span all is not representable without fragmentation"
                .to_owned(),
        );
    }
    if child.column_count.is_some() || child.column_width.is_some() {
        return Some("multicol unresolved: nested multi-column layout".to_owned());
    }
    if child.float.is_some() || child.positioned {
        return Some(
            "multicol unresolved: only static in-flow non-floating children are proven".to_owned(),
        );
    }
    if !matches!(
        child.display.as_deref(),
        None | Some("block" | "flow-root" | "list-item")
    ) {
        return Some(
            "multicol unresolved: only in-flow block-level children are proven".to_owned(),
        );
    }
    if child.width_auto.is_none() {
        return Some("multicol unresolved: child inline size is unknown".to_owned());
    }
    let avoid = matches!(
        child.break_inside.as_deref(),
        Some("avoid" | "avoid-column")
    );
    let monolithic = child.tag.as_deref().is_some_and(replaced_element_tag);
    if !(avoid || monolithic) {
        return Some(
            "multicol unresolved: breakable block content would fragment across columns".to_owned(),
        );
    }
    None
}

fn multicol_support_reason(
    builder: &Builder<'_>,
    container: &Record,
    children: &[Record],
) -> Option<String> {
    if children.is_empty() {
        return None;
    }
    let auto_height = container.height_auto == Some(true);
    if matches!(container.column_fill.as_deref(), Some("auto")) && auto_height {
        return Some(
            "multicol unresolved: column-fill auto without a definite column height".to_owned(),
        );
    }
    if matches!(
        container.display.as_deref(),
        Some("flex" | "inline-flex" | "grid" | "inline-grid" | "inline" | "contents" | "none")
    ) {
        return Some("multicol unresolved: container is not a proven block container".to_owned());
    }
    if container.width_auto.is_none() || container.height_auto.is_none() {
        return Some("multicol unresolved: container size is unknown".to_owned());
    }
    if container.float.is_some() || container.positioned {
        return Some(
            "multicol unresolved: shrink-to-fit or positioned containers are not proven".to_owned(),
        );
    }
    for child in children {
        if let Some(reason) = multicol_child_support_reason(child) {
            return Some(reason);
        }
        if let Ok(layout) = builder.tree.layout(child.taffy)
            && (layout.margin.top < 0.0 || layout.margin.bottom < 0.0)
        {
            return Some(
                "multicol unresolved: negative vertical child margins are not proven".to_owned(),
            );
        }
    }
    None
}

fn multicol_children(builder: &Builder<'_>, container: NodeId) -> Vec<Record> {
    builder
        .records
        .iter()
        .filter(|record| record.parent == Some(container))
        .cloned()
        .collect()
}

fn multicol_layout_input(
    builder: &Builder<'_>,
    container: &Record,
) -> Option<(usize, f64, f64, Vec<Record>)> {
    let layout = builder.tree.layout(container.taffy).ok()?;
    let gap = container.column_gap.unwrap_or(16.0).max(0.0);
    let (count, width) = multicol_column_count_width(
        layout_content_width(layout),
        container.column_count,
        container.column_width,
        gap,
    )?;
    let children = multicol_children(builder, container.taffy);
    Some((count, width, gap, children))
}

fn constrain_multicol_widths(builder: &mut Builder<'_>) -> Result<bool, LayoutError> {
    let containers: Vec<NodeId> = builder
        .records
        .iter()
        .filter(|record| record.column_count.is_some() || record.column_width.is_some())
        .map(|record| record.taffy)
        .collect();
    let mut changed = false;
    for container_id in containers {
        let Some(container_index) = builder
            .records
            .iter()
            .position(|record| record.taffy == container_id)
        else {
            continue;
        };
        let container = builder.records[container_index].clone();
        let Some((column_count, column_width, _gap, children)) =
            multicol_layout_input(builder, &container)
        else {
            continue;
        };
        if column_count <= 1 || children.is_empty() {
            continue;
        }
        if let Some(reason) = multicol_support_reason(builder, &container, &children) {
            record_unresolved(&mut builder.records[container_index], &reason);
            for child in children {
                if let Some(index) = builder
                    .records
                    .iter()
                    .position(|record| record.taffy == child.taffy)
                {
                    let child_reason =
                        multicol_child_support_reason(&child).unwrap_or_else(|| reason.clone());
                    record_unresolved(&mut builder.records[index], &child_reason);
                }
            }
            continue;
        }
        for child in children {
            match child.width_auto {
                Some(true) => {}
                Some(false) => continue,
                None => {
                    if let Some(index) = builder
                        .records
                        .iter()
                        .position(|record| record.taffy == child.taffy)
                    {
                        record_unresolved(
                            &mut builder.records[index],
                            "multicol unresolved: child inline size is unknown",
                        );
                    }
                    continue;
                }
            }
            let Ok(layout) = builder.tree.layout(child.taffy) else {
                continue;
            };
            let margin_width = f64::from(layout.margin.left) + f64::from(layout.margin.right);
            let border_box_width = (column_width - margin_width).max(0.0);
            let inside_width = if child.border_box {
                border_box_width
            } else {
                (border_box_width
                    - f64::from(layout.padding.left)
                    - f64::from(layout.padding.right)
                    - f64::from(layout.border.left)
                    - f64::from(layout.border.right))
                .max(0.0)
            };
            let mut style = builder
                .tree
                .style(child.taffy)
                .cloned()
                .map_err(|error| LayoutError(error.to_string()))?;
            let next = Dimension::length(inside_width as f32);
            if style.size.width != next {
                style.size.width = next;
                builder
                    .tree
                    .set_style(child.taffy, style)
                    .map_err(|error| LayoutError(error.to_string()))?;
                changed = true;
            }
        }
    }
    Ok(changed)
}

fn constrain_multicol_heights(builder: &mut Builder<'_>) -> Result<bool, LayoutError> {
    let containers: Vec<NodeId> = builder
        .records
        .iter()
        .filter(|record| record.column_count.is_some() || record.column_width.is_some())
        .map(|record| record.taffy)
        .collect();
    let mut changed = false;
    for container_id in containers {
        let Some(container_index) = builder
            .records
            .iter()
            .position(|record| record.taffy == container_id)
        else {
            continue;
        };
        let container = builder.records[container_index].clone();
        let Some((column_count, _column_width, _gap, children)) =
            multicol_layout_input(builder, &container)
        else {
            continue;
        };
        if column_count <= 1 || children.is_empty() {
            continue;
        }
        if multicol_support_reason(builder, &container, &children).is_some() {
            continue;
        }
        let measures: Vec<MulticolChildMeasure> = children
            .iter()
            .filter_map(|child| builder.tree.layout(child.taffy).ok())
            .map(MulticolChildMeasure::from_layout)
            .collect();
        if measures.len() != children.len() {
            continue;
        }
        let fill_auto = matches!(container.column_fill.as_deref(), Some("auto"));
        let Ok(container_layout) = builder.tree.layout(container.taffy) else {
            continue;
        };
        let height_limit = if fill_auto || container.height_auto == Some(false) {
            layout_content_height(container_layout)
        } else {
            balanced_whole_box_limit(&measures, column_count)
        };
        let (_assignments, used_height, overflowed) =
            distribute_whole_boxes(&measures, column_count, height_limit);
        if overflowed {
            let reason = "multicol unresolved: whole boxes do not fit the definite column height";
            record_unresolved(&mut builder.records[container_index], reason);
            continue;
        }
        if container.height_auto != Some(true) {
            continue;
        }
        let vertical_extras = if container.border_box {
            f64::from(container_layout.padding.top)
                + f64::from(container_layout.padding.bottom)
                + f64::from(container_layout.border.top)
                + f64::from(container_layout.border.bottom)
        } else {
            0.0
        };
        let css_height = used_height + vertical_extras;
        let mut style = builder
            .tree
            .style(container.taffy)
            .cloned()
            .map_err(|error| LayoutError(error.to_string()))?;
        let next = Dimension::length(css_height as f32);
        if style.size.height != next {
            style.size.height = next;
            builder
                .tree
                .set_style(container.taffy, style)
                .map_err(|error| LayoutError(error.to_string()))?;
            changed = true;
        }
    }
    Ok(changed)
}

pub fn layout_model(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<BoxTree, LayoutError> {
    layout_model_with_facts(model, input, measurer).map(|(tree, _)| tree)
}

/// [`layout_model`] plus the per-node [`LayoutFacts`] of the same layout.
pub fn layout_model_with_facts(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    layout_impl(
        model,
        input,
        measurer,
        &BTreeSet::new(),
        true,
        RootWidthSpace::Definite,
        None,
    )
}

/// Lay out auto-width grids with proven horizontal inline-size containment.
/// The caller supplies only active containment with independent query evidence.
/// Unsupported or non-converging boundaries retain ordinary layout and no proof.
pub fn layout_model_with_inline_containment(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    match layout_impl(
        model,
        input,
        measurer,
        ids,
        true,
        RootWidthSpace::Definite,
        None,
    ) {
        Err(_) if !ids.is_empty() => layout_model_with_facts(model, input, measurer),
        result => result,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RootWidthSpace {
    Definite,
    MinContent,
    MaxContent,
}

fn layout_impl(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    resolve_flow: bool,
    root_width_space: RootWidthSpace,
    width_basis: Option<f64>,
) -> Result<(BoxTree, LayoutFacts), LayoutError> {
    let component = model
        .components
        .iter()
        .find(|component| component.id == input.component)
        .ok_or_else(|| LayoutError(format!("component not found: {}", input.component)))?;
    let root_font_size = input
        .root_font_size
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style.root_font_size.as_ref().and_then(|length| {
                    if length.unit == sm::LengthUnit::Px {
                        Some(length.value)
                    } else {
                        None
                    }
                })
            })
        })
        .unwrap_or(16.0);
    let dark = input
        .color_scheme
        .as_deref()
        .map(|scheme| scheme == "dark")
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style
                    .color_scheme
                    .map(|scheme| matches!(scheme, sm::ColorScheme::Dark))
            })
        })
        .unwrap_or(false);
    let mut env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        root_font_size,
        font_scale: input.font_scale.unwrap_or(1.0),
        zoom: input.zoom.unwrap_or(1.0),
        dark,
        font: FontUnitMetrics::default(),
    };
    let component_root_element = match &component.root {
        sm::Node::Element(element) => Some(element),
        _ => None,
    };
    let root_is = |tag: &str| {
        component_root_element.is_some_and(|element| element.tag.eq_ignore_ascii_case(tag))
    };

    let mut document_values = ComputedStyle::default();
    if let Some(document) = &model.document_style {
        // Document-shell declarations provide the missing ancestry of a component.
        // A full document already contains those elements, so applying their zoom
        // again here would scale the same element twice. The remaining inherited
        // document values stay available to components without their own shell.
        let component_has_root = root_is("html");
        let component_has_body = root_is("body")
            || (component_has_root
                && component_root_element.is_some_and(|html| {
                    html.children.iter().any(|child| {
                        matches!(
                            child,
                            sm::Node::Element(element) if element.tag.eq_ignore_ascii_case("body")
                        )
                    })
                }));
        if let Some(root) = &document.root {
            let mut root_values = compute_style(&root.style, &document_values, env);
            if !component_has_root {
                env = apply_element_zoom(&mut root_values, env);
            }
            document_values = root_values;
        }
        if let Some(body) = &document.body {
            let mut body_values = compute_style(&body.style, &document_values, env);
            if !component_has_body {
                env = apply_element_zoom(&mut body_values, env);
            }
            document_values = body_values;
        }
    }
    let mut writing_mode_evidence = BTreeMap::new();
    collect_writing_mode_evidence(&component.root, None, &mut writing_mode_evidence);
    let mut scrollbar_gutter_risks = BTreeMap::new();
    collect_scrollbar_gutter_risks(&component.root, &mut scrollbar_gutter_risks);
    let mut builder = Builder {
        env,
        tree: TaffyTree::new(),
        records: Vec::new(),
        measurer,
        table_columns: None,
        tables: Vec::new(),
        table_roles: BTreeMap::new(),
        table_caption_bottom: BTreeSet::new(),
        child_item_context: ItemContext::Flow,
        root_line_height: None,
        root_element_seen: false,
        inline_facts: LayoutFacts::new(),
        boundaries: Vec::new(),
        contained: BTreeSet::new(),
        writing_mode_evidence,
        scrollbar_gutter_risks,
    };
    builder.tree.disable_rounding();
    let layout_width = width_basis.unwrap_or(input.width);
    let roots = builder.build_node(&component.root, &document_values, None);
    let Some(root) = roots.first().copied() else {
        return Err(LayoutError(
            "component expands to no layout nodes".to_owned(),
        ));
    };
    let mut root_style = builder
        .tree
        .style(root)
        .cloned()
        .map_err(|error| LayoutError(error.to_string()))?;
    if root_width_space == RootWidthSpace::Definite && root_style.size.width == Dimension::auto() {
        root_style.size.width = Dimension::length(layout_width as f32);
    }
    builder
        .tree
        .set_style(root, root_style)
        .map_err(|error| LayoutError(error.to_string()))?;
    let available = Size {
        width: match root_width_space {
            RootWidthSpace::Definite => AvailableSpace::Definite(layout_width as f32),
            RootWidthSpace::MinContent => AvailableSpace::MinContent,
            RootWidthSpace::MaxContent => AvailableSpace::MaxContent,
        },
        height: AvailableSpace::Definite(input.height as f32),
    };
    let bases = if resolve_flow {
        resolve_flow_heights(&mut builder)?
    } else {
        BTreeMap::new()
    };
    builder.prepare_containment(ids)?;
    builder.prepare_table_columns()?;
    builder.compute_layout(root, available)?;
    if !builder.tables.is_empty() {
        let plans = builder.tables.clone();
        apply_table_widths(&mut builder.tree, &plans)?;
        builder.compute_layout(root, available)?;
    }
    resolve_container_query_lengths(&mut builder, root, available)?;
    if resolve_absolute_percentage_calcs(
        &mut builder,
        Size2 {
            width: input.width,
            height: input.height,
        },
    )? {
        builder.compute_layout(root, available)?;
    }
    let mut unconverged_float_lines = Vec::new();
    for pass in 0..8 {
        let preliminary = absolute_root_box(&builder, root)?;
        let preliminary_facts = layout_facts(&builder);
        let constraints = float_line_constraints(&preliminary, &preliminary_facts);
        let updated = update_float_line_contexts(&mut builder, &constraints)?;
        if updated.is_empty() {
            unconverged_float_lines.clear();
            break;
        }
        builder.compute_layout(root, available)?;
        unconverged_float_lines = if pass == 7 { updated } else { Vec::new() };
    }
    if !unconverged_float_lines.is_empty() {
        for record in &mut builder.records {
            if unconverged_float_lines
                .iter()
                .any(|id| id == &record.model_id)
            {
                let reason = "float: line-box constraints did not converge".to_owned();
                if !record.unresolved.contains(&reason) {
                    record.unresolved.push(reason);
                }
            }
        }
    }
    if constrain_multicol_widths(&mut builder)? {
        builder.compute_layout(root, available)?;
    }
    if constrain_multicol_heights(&mut builder)? {
        builder.compute_layout(root, available)?;
    }
    reflow_percentage_caps(&mut builder, root, available)?;
    reflow_ratio_items(&mut builder, root, available)?;
    replay_inline_atomic_contexts(&mut builder, root, available)?;
    resolve_inline_atomic_percentage_heights(&mut builder)?;
    // Flex negotiation, intrinsic sizing or a later constraint can change
    // the used height. Discard the entire dependent layout in that case.
    // The retry leaves all in-flow percentage calculations unresolved.
    for (id, basis) in bases {
        let layout = builder
            .tree
            .layout(NodeId::from(id))
            .map_err(|error| LayoutError(error.to_string()))?;
        let actual = layout_content_height(layout);
        if (actual - basis).abs() > 0.0001 || !actual.is_finite() {
            drop(builder);
            return layout_impl(
                model,
                input,
                measurer,
                ids,
                false,
                root_width_space,
                width_basis,
            );
        }
    }
    prepare_inline_out_of_flow(&mut builder)?;
    let mut root_box = absolute_root_box(&builder, root)?;
    let multicol = multicol_facts(&builder);
    apply_multicol_postprocess(&mut root_box, &multicol);
    apply_svg_geometry(&mut root_box, &component.root);
    let facts = layout_facts(&builder);
    Ok((
        BoxTree {
            component: input.component.clone(),
            viewport: Size2 {
                width: input.width,
                height: input.height,
            },
            root: root_box,
        },
        facts,
    ))
}

#[derive(Clone, Debug)]
struct MulticolRecordFacts {
    column_count: Option<f64>,
    column_width: Option<f64>,
    column_fill: Option<String>,
    column_gap: Option<f64>,
    height_auto: Option<bool>,
    margin: EdgeSizes,
}

fn multicol_facts(builder: &Builder<'_>) -> BTreeMap<String, MulticolRecordFacts> {
    let mut out = BTreeMap::new();
    for record in &builder.records {
        let margin = builder
            .tree
            .layout(record.taffy)
            .map(|layout| EdgeSizes {
                left: f64::from(layout.margin.left),
                top: f64::from(layout.margin.top),
                right: f64::from(layout.margin.right),
                bottom: f64::from(layout.margin.bottom),
            })
            .unwrap_or_default();
        out.insert(
            record.model_id.clone(),
            MulticolRecordFacts {
                column_count: record.column_count,
                column_width: record.column_width,
                column_fill: record.column_fill.clone(),
                column_gap: record.column_gap,
                height_auto: record.height_auto,
                margin,
            },
        );
    }
    out
}

fn translate_tree(node: &mut BoxNode, dx: f64, dy: f64) {
    node.x += dx;
    node.y += dy;
    for child in &mut node.children {
        translate_tree(child, dx, dy);
    }
}

/// Move whole, unfragmented in-flow block boxes into the multicol column boxes. This is
/// deliberately narrower than CSS multicol: line fragmentation, spanners, nested multicol,
/// floats and breakable blocks stay unresolved rather than approximated.
fn apply_multicol_postprocess(node: &mut BoxNode, facts: &BTreeMap<String, MulticolRecordFacts>) {
    for child in &mut node.children {
        apply_multicol_postprocess(child, facts);
    }
    let Some(container_facts) = facts.get(&node.id) else {
        return;
    };
    if node
        .unresolved
        .iter()
        .any(|entry| entry.contains("multicol unresolved"))
    {
        return;
    }
    let gap = container_facts.column_gap.unwrap_or(16.0).max(0.0);
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    let Some((column_count, column_width)) = multicol_column_count_width(
        content_width,
        container_facts.column_count,
        container_facts.column_width,
        gap,
    ) else {
        return;
    };
    if column_count <= 1 || node.children.len() <= 1 {
        return;
    }
    let default_measure = |child: &BoxNode| MulticolChildMeasure {
        height: child.height,
        margin_top: 0.0,
        margin_bottom: 0.0,
    };
    let measures: Vec<MulticolChildMeasure> = node
        .children
        .iter()
        .map(|child| {
            facts.get(&child.id).map_or_else(
                || default_measure(child),
                |facts| MulticolChildMeasure::from_box(child, facts),
            )
        })
        .collect();
    let content_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.padding.top
        - node.padding.bottom)
        .max(0.0);
    let fill_auto = matches!(container_facts.column_fill.as_deref(), Some("auto"));
    let limit = if fill_auto || container_facts.height_auto == Some(false) {
        content_height
    } else {
        balanced_whole_box_limit(&measures, column_count)
    };
    let (assignments, _used_height, overflowed) =
        distribute_whole_boxes(&measures, column_count, limit);
    if overflowed {
        push_unresolved_once(
            &mut node.unresolved,
            "multicol unresolved: whole boxes do not fit the definite column height",
        );
        return;
    }
    let content_x = node.x + node.border.left + node.padding.left;
    let content_y = node.y + node.border.top + node.padding.top;
    let default_facts = MulticolRecordFacts {
        column_count: None,
        column_width: None,
        column_fill: None,
        column_gap: None,
        height_auto: None,
        margin: EdgeSizes::default(),
    };
    for (index, child) in node.children.iter_mut().enumerate() {
        let child_facts = facts.get(&child.id).unwrap_or(&default_facts);
        let (column, column_y) = assignments[index];
        let target_x = content_x + column as f64 * (column_width + gap) + child_facts.margin.left;
        let target_y = content_y + column_y;
        translate_tree(child, target_x - child.x, target_y - child.y);
    }
}

/// CSS Overflow 4 §block-ellipsis: the ellipsis goes at the end of the last line box
/// before the clamp point, after that line's content.
fn block_ellipsis_anchor(
    fragments: &[TextLineFragment],
    limit: usize,
    line_end: f64,
) -> Option<BlockEllipsisAnchor> {
    let line = limit.checked_sub(1)?;
    let last = fragments
        .iter()
        .filter(|fragment| fragment.line == line)
        .max_by(|a, b| (a.x + a.width).total_cmp(&(b.x + b.width)))?;
    let x = last.x + last.width;
    Some(BlockEllipsisAnchor {
        line,
        x,
        y: last.y,
        height: last.height,
        baseline: last.baseline,
        available: (line_end - x).max(0.0),
        style: last.style.clone(),
    })
}

/// A line-clamp container with block-level boxes: CSS Overflow 4 §max-lines counts the
/// line boxes of nested blocks in the same block formatting context (Chrome 158 agrees),
/// but this engine clamps only one inline formatting context so far.
const LINE_CLAMP_BLOCK_CHILDREN: &str =
    "maxLines: line clamping across block-level descendants is not laid out yet";
/// An inline-level line-clamp container (`-webkit-inline-box` computes to
/// `inline-block`; Chrome 158 clamps it like a block) is laid out inside its parent's
/// inline formatting context, where this engine does not clamp yet.
const LINE_CLAMP_ATOMIC_INLINE: &str =
    "maxLines: line clamping inside an atomic inline box is not laid out yet";
/// A clamped leaf whose text was not tokenized into line boxes.
const LINE_CLAMP_UNTOKENIZED: &str = "maxLines: the clamped text has no measured line boxes";

/// The line limit of a line-clamp container. `max-lines` applies to block containers
/// only (CSS Overflow 4 §max-lines, §continue), so flex, grid and table boxes ignore it.
fn line_clamp_lines(style: &ComputedStyle, display: Option<&str>) -> Option<usize> {
    if matches!(
        display,
        Some(
            "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "table"
                | "inline-table"
                | "table-row"
                | "table-row-group"
                | "table-header-group"
                | "table-footer-group"
                | "contents"
                | "none"
                | "inline"
        )
    ) {
        return None;
    }
    let lines = number(&style.values, sm::StyleProperty::MaxLines)?;
    (lines.is_finite() && lines >= 1.0 && lines.fract() == 0.0).then_some(lines as usize)
}

/// CSS Overflow 4 §block-ellipsis (inherited): only `ellipsis` inserts an ellipsis.
fn block_ellipsis(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::BlockEllipsis) == Some("ellipsis")
}

/// The automatic block size of an inline formatting context whose line boxes after the
/// `max_lines`th are suppressed: content after the clamp point does not count
/// (CSS Overflow 4 §line-clamp-containers). With `max_lines` or fewer line boxes there
/// is no clamp point and nothing changes.
fn clamped_lines_height(lines: &[InlineLine], max_lines: Option<usize>) -> f64 {
    let shown = max_lines.map_or(lines.len(), |limit| limit.min(lines.len()));
    lines[..shown]
        .iter()
        .map(|line| line.y + line.line_height)
        .fold(0.0f64, f64::max)
}

fn layout_facts(builder: &Builder<'_>) -> LayoutFacts {
    let mut facts = builder.inline_facts.clone();
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    for (record_index, record) in builder.records.iter().enumerate() {
        let margin = builder
            .tree
            .layout(record.taffy)
            .map(|layout| EdgeSizes {
                left: f64::from(layout.margin.left),
                top: f64::from(layout.margin.top),
                right: f64::from(layout.margin.right),
                bottom: f64::from(layout.margin.bottom),
            })
            .unwrap_or_default();
        facts
            .entry(record.model_id.clone())
            .or_insert_with(|| NodeLayoutFacts {
                display: record.display.clone(),
                position: record.position.clone(),
                float: record.float.clone(),
                overflow_x: record.overflow_x.clone(),
                overflow_y: record.overflow_y.clone(),
                moved: record.transformed
                    || record.translate_x.is_some()
                    || record.translate_y.is_some(),
                margin,
                effective_zoom: Some(record.effective_zoom),
                inline_item: None,
                max_lines: record.max_lines,
                pretty_wrapped: record.inline_tokens.first().is_some_and(|t| t.pretty)
                    && record.column_count.is_none()
                    && record.column_width.is_none()
                    && !record.inline_no_wrap
                    && builder
                        .tree
                        .get_node_context(record.taffy)
                        .is_some_and(|leaf| leaf.float_rects.is_empty()),
                inline_size_contained: builder.contained.contains(&record.model_id),
                inline_size_input_proven: container_type_establishes(
                    record.container_type.as_deref(),
                    ContainerAxis::Inline,
                ) && container_display_supports_size_containment(
                    record.display.as_deref(),
                ) && container_dimension_proven(
                    record,
                    ContainerAxis::Inline,
                ) && container_axis_input_independent(
                    builder,
                    &indices,
                    record_index,
                    ContainerAxis::Inline,
                    0,
                ),
                textarea_style: if record.tag.as_deref() == Some("textarea") {
                    builder
                        .tree
                        .get_node_context(record.taffy)
                        .map(|leaf| leaf.style.clone())
                } else {
                    None
                },
            });
        for item in &record.inline_items {
            if let Some(subtree) = &item.subtree {
                for (id, fact) in &subtree.facts {
                    facts.entry(id.clone()).or_insert_with(|| fact.clone());
                }
            }
            facts
                .entry(item.id.clone())
                .or_insert_with(|| NodeLayoutFacts {
                    display: Some(item.display.clone()),
                    position: item.position.clone(),
                    float: None,
                    overflow_x: None,
                    overflow_y: None,
                    moved: false,
                    margin: EdgeSizes::default(),
                    effective_zoom: Some(item.effective_zoom),
                    inline_item: Some(item.atomic),
                    max_lines: None,
                    pretty_wrapped: false,
                    inline_size_contained: false,
                    inline_size_input_proven: false,
                    textarea_style: None,
                });
        }
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::{DeterministicTextMeasurer, FontMetrics};

    fn test_text_style() -> TextStyle {
        TextStyle {
            font: TextFont {
                family: "test".to_owned(),
                size: 10.0,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
                variant_numeric: None,
            },
            line_height: Some(12.0),
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        }
    }

    fn token(item: Option<usize>, width: f64, space: bool) -> InlineToken {
        InlineToken {
            tab: None,
            segments: vec![InlineSegment {
                item,
                node_id: None,
                list_marker: false,
                text: "x".to_owned(),
                width,
                height: 10.0,
                ascent: 8.0,
                layout_ascent: 8.0,
                layout_descent: 2.0,
                style: test_text_style(),
                break_widths: Vec::new(),
            }],
            width,
            line_height: 12.0,
            space,
            preserved_space: false,
            pretty: false,
            balance: false,
            unsupported_word_break: false,
            hard_break: false,
            replaced: None,
        }
    }

    fn location() -> sm::Location {
        sm::Location {
            file: "test.html".to_owned(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    }

    fn element(id: &str, tag: &str, children: Vec<sm::Node>) -> sm::Element {
        sm::Element {
            prop_sources: Vec::new(),
            id: id.to_owned(),
            tag: tag.to_owned(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            children,
            shadow_root: None,
            location: location(),
        }
    }

    fn text(id: &str, value: &str) -> sm::Node {
        sm::Node::Text(sm::Text {
            id: id.to_owned(),
            parts: vec![sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }],
            location: location(),
        })
    }

    fn declaration(property: sm::StyleProperty, value: sm::StyleValue) -> sm::StyleDeclaration {
        sm::StyleDeclaration {
            important: None,
            property,
            value,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: String::new(),
                location: location(),
            },
        }
    }

    fn font_declaration(
        value: sm::StyleValue,
        specified_px: f64,
        computed_px: f64,
    ) -> sm::StyleDeclaration {
        let mut declaration = declaration(sm::StyleProperty::FontSize, value);
        declaration.font_size_evidence = Some(sm::FontSizeEvidence {
            specified_px,
            computed_px,
            absolutely_sized: false,
        });
        declaration
    }

    fn keyword(value: &str) -> sm::StyleValue {
        sm::StyleValue::Keyword {
            value: value.to_owned(),
        }
    }

    fn px(value: f64) -> sm::StyleValue {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        }
    }

    fn length(value: f64, unit: sm::LengthUnit) -> sm::StyleValue {
        sm::StyleValue::Length { value, unit }
    }

    fn displayed(mut element: sm::Element, display: &str) -> sm::Element {
        element
            .style
            .push(declaration(sm::StyleProperty::Display, keyword(display)));
        element
    }

    fn table_cell(id: &str, tag: &str, value: &str) -> sm::Element {
        displayed(
            element(id, tag, vec![text(&format!("{id}-text"), value)]),
            "table-cell",
        )
    }

    fn table_row(id: &str, cells: Vec<sm::Element>) -> sm::Element {
        displayed(
            element(id, "tr", cells.into_iter().map(sm::Node::Element).collect()),
            "table-row",
        )
    }

    fn table_group(id: &str, tag: &str, display: &str, rows: Vec<sm::Element>) -> sm::Element {
        displayed(
            element(id, tag, rows.into_iter().map(sm::Node::Element).collect()),
            display,
        )
    }

    fn test_model(root: sm::Element) -> sm::SourceModel {
        sm::SourceModel {
            schema_version: sm::SCHEMA_VERSION,
            extractor: sm::Extractor {
                name: "layout-test".to_owned(),
                version: "0".to_owned(),
            },
            files: Vec::new(),
            screens: Vec::new(),
            components: vec![sm::Component {
                id: "component".to_owned(),
                name: "Component".to_owned(),
                location: location(),
                slots: Vec::new(),
                root: sm::Node::Element(root),
            }],
            document_style: None,
            document_ancestry: Vec::new(),
            built_css_cascade: None,
            motion: Vec::new(),
            item_schemas: Vec::new(),
            session_reads: vec![],
            session_writes: vec![],
            fetch_reads: vec![],
            tokens: Vec::new(),
            edges: Vec::new(),
            redirect_edges: Vec::new(),
            diagnostics: Vec::new(),
            mock_values: Vec::new(),
            viewport_values: Vec::new(),
            environment: None,
            executed_document: None,
        }
    }

    fn layout_test_tree(root: sm::Element) -> BoxTree {
        let mut measurer = DeterministicTextMeasurer::default();
        layout_test_tree_with_measurer(root, &mut measurer)
    }

    fn layout_test_tree_with_measurer(
        root: sm::Element,
        measurer: &mut dyn TextMeasurer,
    ) -> BoxTree {
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        layout_model(&model, &input, measurer).expect("layout test model")
    }

    fn flatten_boxes<'n>(node: &'n BoxNode, out: &mut Vec<&'n BoxNode>) {
        out.push(node);
        for child in &node.children {
            flatten_boxes(child, out);
        }
    }

    fn box_by_id<'n>(tree: &'n BoxTree, id: &str) -> &'n BoxNode {
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        boxes
            .into_iter()
            .find(|node| node.id == id)
            .unwrap_or_else(|| panic!("missing box {id}"))
    }

    fn list_marker(position_inside: bool, text_value: &str, size_px: f64) -> sm::ListMarker {
        sm::ListMarker {
            position: if position_inside {
                sm::ListMarkerPosition::Inside
            } else {
                sm::ListMarkerPosition::Outside
            },
            content: sm::ListMarkerContent::Text {
                text: text_value.to_owned(),
                counter_style: None,
            },
            font: sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
                family: keyword("sans-serif"),
                size: px(size_px),
                weight: sm::StyleValue::Number { value: 400.0 },
                style: keyword("normal"),
                letter_spacing: keyword("normal"),
                line_height: keyword("normal"),
                white_space: keyword("pre"),
                text_transform: keyword("none"),
                variant_numeric: keyword("tabular-nums"),
            })),
            color: None,
            location: location(),
        }
    }

    /// Metrics measured from the platform Arial face used by the reference browser.
    /// The widths only need to be deterministic in these tests; vertical metrics and
    /// browser rounding are the evidence under test.
    struct ArialEvidenceMeasurer;

    impl ArialEvidenceMeasurer {
        fn raw_vertical(size: f64) -> (f64, f64, f64) {
            (
                size * (14.484375 / 16.0),
                size * (3.390625 / 16.0),
                size * (0.5234375 / 16.0),
            )
        }

        fn vertical(size: f64) -> (f64, f64, f64) {
            let (ascent, descent, gap) = Self::raw_vertical(size);
            let ascent = ascent.round();
            let descent = descent.round();
            let normal = ascent + descent + gap.round();
            (ascent, descent, normal)
        }

        fn shaped(size: f64) -> (f64, f64) {
            let (ascent, descent, normal) = Self::vertical(size);
            inline_leading_metrics(ascent, descent, normal)
        }
    }

    impl TextMeasurer for ArialEvidenceMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let size = style.font.size.max(0.0);
            let width = text
                .chars()
                .map(|ch| {
                    size * match ch {
                        '•' => 0.3501,
                        ' ' | '.' => 0.2778,
                        '0'..='9' => 0.5556,
                        _ => 0.5,
                    }
                })
                .sum();
            let (_, _, normal) = Self::vertical(size);
            let height = style.line_height.unwrap_or(normal).max(size);
            let (ascent, _) = Self::shaped(size);
            TextMeasure {
                width,
                height,
                ascent,
            }
        }

        fn shaped_font_metrics(&mut self, _text: &str, style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::shaped(style.font.size.max(0.0)))
        }

        fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
            let (ascent, descent, _) = Self::raw_vertical(style.font.size.max(0.0));
            Some((ascent, descent))
        }

        fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
            FontMetrics {
                normal_line_height: Some(Self::vertical(style.font.size.max(0.0)).2),
                ..FontMetrics::default()
            }
        }
    }

    fn symbolic_list_marker(position_inside: bool, kind: &str, size_px: f64) -> sm::ListMarker {
        let mut marker = list_marker(position_inside, "• ", size_px);
        marker.content = sm::ListMarkerContent::Text {
            text: "• ".to_owned(),
            counter_style: Some(kind.to_owned()),
        };
        marker
    }

    fn symbolic_marked_li(
        id: &str,
        children: Vec<sm::Node>,
        inside: bool,
        kind: &str,
        size_px: f64,
    ) -> sm::Element {
        let mut li = element(id, "li", children);
        li.marker = Some(Box::new(symbolic_list_marker(inside, kind, size_px)));
        li
    }

    fn marked_li(
        id: &str,
        children: Vec<sm::Node>,
        inside: bool,
        marker_text: &str,
    ) -> sm::Element {
        let mut li = element(id, "li", children);
        li.marker = Some(Box::new(list_marker(inside, marker_text, 16.0)));
        li
    }

    fn first_line_baseline(node: &BoxNode) -> f64 {
        node.y
            + node
                .text_lines
                .iter()
                .map(|fragment| fragment.baseline)
                .fold(f64::NEG_INFINITY, f64::max)
    }

    fn tree_has_box(tree: &BoxTree, id: &str) -> bool {
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        boxes.into_iter().any(|node| node.id == id)
    }

    fn shadow_host(shadow_root: sm::ShadowRoot) -> sm::Element {
        let mut light = element("light-child", "div", Vec::new());
        light
            .style
            .push(declaration(sm::StyleProperty::Width, px(20.0)));
        light
            .style
            .push(declaration(sm::StyleProperty::Height, px(20.0)));
        let mut host = element("shadow-host", "div", vec![sm::Node::Element(light)]);
        host.shadow_root = Some(shadow_root);
        element("layout-root", "div", vec![sm::Node::Element(host)])
    }

    fn shadow_root(
        projection: sm::ShadowRootProjection,
        children: Option<Vec<sm::Node>>,
        slots: Option<Vec<sm::ShadowSlot>>,
        style_sheets: Option<Vec<sm::ShadowStyleSheet>>,
    ) -> sm::ShadowRoot {
        sm::ShadowRoot {
            version: 1,
            mode: sm::ShadowRootMode::Open,
            slot_assignment: sm::ShadowSlotAssignment::Named,
            projection,
            omitted_cause: None,
            reason: None,
            children,
            slots,
            style_sheets,
        }
    }

    #[test]
    fn unresolved_shadow_host_does_not_layout_light_children() {
        let mut root = shadow_root(sm::ShadowRootProjection::Omitted, None, None, None);
        root.mode = sm::ShadowRootMode::Closed;
        root.omitted_cause = Some(sm::ShadowRootOmission::Closed);
        let tree = layout_test_tree(shadow_host(root));
        assert!(!tree_has_box(&tree, "light-child"));
        assert!(
            box_by_id(&tree, "shadow-host")
                .unresolved
                .iter()
                .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
        );
    }

    #[test]
    fn exact_default_slot_shadow_host_lays_out_light_children() {
        let root = shadow_root(
            sm::ShadowRootProjection::DefaultSlot,
            Some(vec![sm::Node::Element(element(
                "shadow-slot",
                "slot",
                Vec::new(),
            ))]),
            Some(vec![sm::ShadowSlot {
                slot: "shadow-slot".to_owned(),
                name: String::new(),
                assigned: vec![sm::ShadowAssignedNode {
                    kind: sm::ShadowAssignedNodeKind::Element,
                    node: Some("light-child".to_owned()),
                }],
            }]),
            Some(Vec::new()),
        );
        let tree = layout_test_tree(shadow_host(root));
        assert!(tree_has_box(&tree, "light-child"));
        assert!(
            !box_by_id(&tree, "shadow-host")
                .unresolved
                .iter()
                .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
        );
    }

    #[test]
    fn empty_shadow_tree_suppresses_light_children_but_scoped_sheets_stay_unknown() {
        let empty = shadow_root(
            sm::ShadowRootProjection::Represented,
            Some(Vec::new()),
            Some(Vec::new()),
            Some(Vec::new()),
        );
        let tree = layout_test_tree(shadow_host(empty));
        assert!(!tree_has_box(&tree, "light-child"));
        assert!(
            !box_by_id(&tree, "shadow-host")
                .unresolved
                .iter()
                .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
        );

        let sheeted = shadow_root(
            sm::ShadowRootProjection::Represented,
            Some(Vec::new()),
            Some(Vec::new()),
            Some(vec![sm::ShadowStyleSheet {
                kind: sm::ShadowStyleSheetKind::Adopted,
                owner: None,
                href: None,
                media: None,
                disabled: false,
                status: sm::ShadowStyleSheetStatus::Readable,
                css_text: Some(":host { display: block; }".to_owned()),
                reason: None,
            }]),
        );
        let tree = layout_test_tree(shadow_host(sheeted));
        assert!(!tree_has_box(&tree, "light-child"));
        assert!(
            box_by_id(&tree, "shadow-host")
                .unresolved
                .iter()
                .any(|reason| reason == SHADOW_ROOT_UNKNOWN)
        );
    }

    fn select_fixture(id: &str) -> sm::Element {
        element(
            id,
            "select",
            vec![
                sm::Node::Element(element(
                    "short-option",
                    "option",
                    vec![text("short-text", "A")],
                )),
                sm::Node::Element(element(
                    "long-option",
                    "option",
                    vec![text("long-text", "Long language")],
                )),
            ],
        )
    }

    #[test]
    fn outside_list_marker_becomes_a_box_and_keeps_first_line_baseline() {
        let li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        let marker = box_by_id(&tree, "item::marker");
        assert_eq!(marker.kind, "list-marker");
        assert_eq!(marker.text_lines.len(), 1);
        assert_eq!(marker.text_lines[0].text, "1. ");
        assert!(!item.text_lines.iter().any(|fragment| fragment.list_marker));
        let expected_width = 2.0 * 16.0 * 0.52 + 16.0 * 0.28;
        assert!((marker.width - expected_width).abs() < 0.001);
        assert!((marker.x + marker.width - item.x).abs() < 0.001);
        let content_baseline = first_line_baseline(item);
        let marker_baseline = marker.y + marker.text_lines[0].baseline;
        assert!((marker_baseline - content_baseline).abs() < 0.001);
    }

    #[test]
    fn inside_list_marker_takes_inline_width_before_content() {
        let li = marked_li("item", vec![text("item-text", "alpha")], true, "1. ");
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        let marker = box_by_id(&tree, "item::marker");
        let expected_width = 2.0 * 16.0 * 0.52 + 16.0 * 0.28;
        assert!((marker.width - expected_width).abs() < 0.001);
        assert!((marker.x - item.x).abs() < 0.001);
        assert_eq!(item.text_lines.len(), 1);
        assert!((item.text_lines[0].x - expected_width).abs() < 0.001);
    }

    #[test]
    fn larger_outside_marker_font_raises_the_first_line() {
        let mut li = marked_li("item", vec![text("item-text", "alpha")], false, "1. ");
        li.marker = Some(Box::new(list_marker(false, "1. ", 32.0)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        // An outside marker is aligned on the line baseline. Its ascent can raise that
        // baseline, but its descent does not deepen the host line box; the marker box may
        // overflow below the list item instead.
        let host_descent = 16.0 * 1.2 * 0.2;
        let marker_ascent = 32.0 * 1.2 * 0.8;
        assert!((item.height - (marker_ascent + host_descent)).abs() < 0.001);
        let marker = box_by_id(&tree, "item::marker");
        assert!((marker.height - 32.0 * 1.2).abs() < 0.001);
        let content_baseline = first_line_baseline(item);
        let marker_baseline = marker.y + marker.text_lines[0].baseline;
        assert!((marker_baseline - content_baseline).abs() < 0.001);
    }

    #[test]
    fn symbolic_outside_marker_uses_counter_style_shape_geometry() {
        let li = symbolic_marked_li(
            "item",
            vec![text("item-text", "alpha")],
            false,
            "disc",
            25.0,
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        let marker = box_by_id(&tree, "item::marker");
        assert!((marker.width - 10.0).abs() < 0.001);
        assert!((item.x - marker.x - 24.0).abs() < 0.001);
        let symbol = marker.text_lines[0]
            .marker_symbol
            .as_ref()
            .expect("symbolic marker shape");
        assert_eq!(symbol.kind, "disc");
        assert!((symbol.x - 1.0).abs() < 0.001);
        assert!((symbol.y - 12.0).abs() < 0.001);
        assert!((symbol.width - 8.0).abs() < 0.001);
        assert!((symbol.height - 8.0).abs() < 0.001);
    }

    #[test]
    fn symbolic_inside_marker_advances_by_shape_padding_and_font_size() {
        let li = symbolic_marked_li(
            "item",
            vec![text("item-text", "alpha")],
            true,
            "square",
            25.0,
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        let marker = box_by_id(&tree, "item::marker");
        assert!((marker.width - 10.0).abs() < 0.001);
        assert!((item.x - marker.x - 1.0).abs() < 0.001);
        assert_eq!(item.text_lines.len(), 1);
        // The inside symbol margins are -1px before the box and 1em after it.
        assert!((item.text_lines[0].x - 34.0).abs() < 0.001);
        let symbol = marker.text_lines[0]
            .marker_symbol
            .as_ref()
            .expect("symbolic marker shape");
        assert_eq!(symbol.kind, "square");
    }

    #[test]
    fn zoom_scales_symbolic_marker_padding_and_inside_advance() {
        let plain_inside = symbolic_marked_li(
            "plain-inside",
            vec![text("plain-inside-text", "alpha")],
            true,
            "square",
            25.0,
        );
        let mut zoomed_inside = symbolic_marked_li(
            "zoomed-inside",
            vec![text("zoomed-inside-text", "alpha")],
            true,
            "square",
            25.0,
        );
        zoomed_inside.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ));
        let plain_outside = symbolic_marked_li(
            "plain-outside",
            vec![text("plain-outside-text", "alpha")],
            false,
            "square",
            25.0,
        );
        let mut zoomed_outside = symbolic_marked_li(
            "zoomed-outside",
            vec![text("zoomed-outside-text", "alpha")],
            false,
            "square",
            25.0,
        );
        zoomed_outside.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ));
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                sm::Node::Element(plain_inside),
                sm::Node::Element(zoomed_inside),
                sm::Node::Element(plain_outside),
                sm::Node::Element(zoomed_outside),
            ],
        ));
        let plain_item = box_by_id(&tree, "plain-inside");
        let zoomed_item = box_by_id(&tree, "zoomed-inside");
        let plain_marker = box_by_id(&tree, "plain-inside::marker");
        let zoomed_marker = box_by_id(&tree, "zoomed-inside::marker");
        assert!((zoomed_marker.width - plain_marker.width * 2.0).abs() < 0.001);
        assert!((zoomed_item.text_lines[0].x - plain_item.text_lines[0].x * 2.0).abs() < 0.001);
        let plain_symbol = plain_marker.text_lines[0]
            .marker_symbol
            .as_ref()
            .expect("plain symbolic marker");
        let zoomed_symbol = zoomed_marker.text_lines[0]
            .marker_symbol
            .as_ref()
            .expect("zoomed symbolic marker");
        assert!((zoomed_symbol.x - plain_symbol.x * 2.0).abs() < 0.001);
        assert!((zoomed_symbol.width - plain_symbol.width * 2.0).abs() < 0.001);

        let plain_item = box_by_id(&tree, "plain-outside");
        let zoomed_item = box_by_id(&tree, "zoomed-outside");
        let plain_marker = box_by_id(&tree, "plain-outside::marker");
        let zoomed_marker = box_by_id(&tree, "zoomed-outside::marker");
        let plain_gap = plain_item.x - plain_marker.x;
        let zoomed_gap = zoomed_item.x - zoomed_marker.x;
        assert!((zoomed_gap - plain_gap * 2.0).abs() < 0.001);
    }

    #[test]
    fn circle_marker_is_symbolic_but_literal_marker_text_is_not() {
        let li = symbolic_marked_li(
            "item",
            vec![text("item-text", "alpha")],
            false,
            "circle",
            20.0,
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        assert_eq!(
            box_by_id(&tree, "item::marker").text_lines[0]
                .marker_symbol
                .as_ref()
                .map(|symbol| symbol.kind.as_str()),
            Some("circle")
        );

        let li = marked_li("literal", vec![text("literal-text", "alpha")], false, "• ");
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let marker = box_by_id(&tree, "literal::marker");
        assert!(marker.text_lines[0].marker_symbol.is_none());
        assert!(marker.width > 7.0);
    }

    #[test]
    fn symbolic_marker_geometry_matches_browser_reference_values() {
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(symbolic_marked_li(
                    "outside",
                    vec![text("outside-text", "alpha")],
                    false,
                    "disc",
                    16.0,
                )),
                sm::Node::Element(symbolic_marked_li(
                    "inside-big",
                    vec![text("inside-big-text", "alpha")],
                    true,
                    "square",
                    32.0,
                )),
                sm::Node::Element(symbolic_marked_li(
                    "outside-big",
                    vec![text("outside-big-text", "alpha")],
                    false,
                    "circle",
                    32.0,
                )),
            ],
        );
        let mut measurer = ArialEvidenceMeasurer;
        let tree = layout_test_tree_with_measurer(root, &mut measurer);

        let item = box_by_id(&tree, "outside");
        let marker = box_by_id(&tree, "outside::marker");
        assert!((item.height - 18.0).abs() < 0.001);
        assert!((marker.width - 7.0).abs() < 0.001);
        assert!((marker.height - 18.0).abs() < 0.001);
        assert!((item.x - marker.x - 17.0).abs() < 0.001);
        assert!((marker.y - item.y).abs() < 0.001);
        assert!((first_line_baseline(item) - (item.y + 14.0)).abs() < 0.001);
        let symbol = marker.text_lines[0].marker_symbol.as_ref().unwrap();
        assert!((symbol.y - 7.0).abs() < 0.001);
        assert!((symbol.width - 5.0).abs() < 0.001);

        let item = box_by_id(&tree, "inside-big");
        let marker = box_by_id(&tree, "inside-big::marker");
        assert!((item.height - 37.0).abs() < 0.001);
        assert!((marker.width - 12.0).abs() < 0.001);
        assert!((marker.height - 36.0).abs() < 0.001);
        assert!((item.x - marker.x - 1.0).abs() < 0.001);
        assert!((marker.y - item.y).abs() < 0.001);
        assert!((first_line_baseline(item) - (item.y + 29.0)).abs() < 0.001);

        let item = box_by_id(&tree, "outside-big");
        let marker = box_by_id(&tree, "outside-big::marker");
        assert!((item.height - 33.0).abs() < 0.001);
        assert!((marker.width - 12.0).abs() < 0.001);
        assert!((marker.height - 37.0).abs() < 0.001);
        assert!((item.x - marker.x - 27.0).abs() < 0.001);
        assert!((marker.y - item.y).abs() < 0.001);
        assert!((first_line_baseline(item) - (item.y + 29.0)).abs() < 0.001);
    }

    #[test]
    fn empty_list_item_still_lays_out_an_outside_marker_line() {
        let li = marked_li("item", Vec::new(), false, "1. ");
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let item = box_by_id(&tree, "item");
        assert!((item.height - 16.0 * 1.2).abs() < 0.001);
        assert_eq!(box_by_id(&tree, "item::marker").kind, "list-marker");
    }

    #[test]
    fn marker_participates_in_the_first_anonymous_line_before_block_children() {
        let li = marked_li(
            "item",
            vec![
                text("item-text", "alpha"),
                sm::Node::Element(element("nested", "div", vec![text("nested-text", "beta")])),
            ],
            false,
            "1. ",
        );
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(li)]));
        let marker = box_by_id(&tree, "item::marker");
        let nested = box_by_id(&tree, "nested");
        assert!(marker.y < nested.y);
        let item = box_by_id(&tree, "item");
        assert!(!item.text_lines.iter().any(|fragment| fragment.list_marker));
    }

    #[test]
    fn zoom_scales_non_percentage_used_lengths_and_multiplies_through_nested_boxes() {
        let mut zoomed = element("zoomed", "div", Vec::new());
        for (property, value) in [
            (
                sm::StyleProperty::Zoom,
                sm::StyleValue::Number { value: 2.0 },
            ),
            (sm::StyleProperty::Width, px(100.0)),
            (sm::StyleProperty::Height, px(30.0)),
            (sm::StyleProperty::PaddingStart, px(10.0)),
            (sm::StyleProperty::PaddingEnd, px(10.0)),
            (sm::StyleProperty::PaddingTop, px(10.0)),
            (sm::StyleProperty::PaddingBottom, px(10.0)),
            (sm::StyleProperty::MarginStart, px(5.0)),
            (sm::StyleProperty::BorderWidth, px(1.0)),
        ] {
            zoomed.style.push(declaration(property, value));
        }
        let mut percent = element("percent-child", "div", Vec::new());
        percent.style.push(declaration(
            sm::StyleProperty::Width,
            length(50.0, sm::LengthUnit::Percent),
        ));
        percent
            .style
            .push(declaration(sm::StyleProperty::Height, px(10.0)));
        let mut em = element("em-child", "div", Vec::new());
        em.style.push(font_declaration(px(20.0), 20.0, 20.0));
        em.style.push(declaration(
            sm::StyleProperty::Width,
            length(2.0, sm::LengthUnit::Em),
        ));
        em.style.push(declaration(
            sm::StyleProperty::Height,
            length(1.0, sm::LengthUnit::Em),
        ));
        let mut nested = element("nested-zoom", "div", Vec::new());
        nested.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 1.5 },
        ));
        nested
            .style
            .push(declaration(sm::StyleProperty::Width, px(40.0)));
        nested
            .style
            .push(declaration(sm::StyleProperty::Height, px(10.0)));
        zoomed.children = vec![
            sm::Node::Element(percent),
            sm::Node::Element(em),
            sm::Node::Element(nested),
        ];
        let root = element("zoom-root", "div", vec![sm::Node::Element(zoomed)]);
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (tree, facts) =
            layout_model_with_facts(&model, &input, &mut measurer).expect("zoom layout test model");
        let zoomed = box_by_id(&tree, "zoomed");
        assert!((zoomed.x - 10.0).abs() < 0.001, "{zoomed:?}");
        assert!((zoomed.width - 244.0).abs() < 0.001, "{zoomed:?}");
        assert!((zoomed.height - 104.0).abs() < 0.001, "{zoomed:?}");
        let percent = box_by_id(&tree, "percent-child");
        assert!((percent.x - 32.0).abs() < 0.001, "{percent:?}");
        assert!((percent.width - 100.0).abs() < 0.001, "{percent:?}");
        assert!((percent.height - 20.0).abs() < 0.001, "{percent:?}");
        let em = box_by_id(&tree, "em-child");
        assert!((em.width - 80.0).abs() < 0.001, "{em:?}");
        assert!((em.height - 40.0).abs() < 0.001, "{em:?}");
        let nested = box_by_id(&tree, "nested-zoom");
        assert!((nested.width - 120.0).abs() < 0.001, "{nested:?}");
        assert!((nested.height - 30.0).abs() < 0.001, "{nested:?}");
        for (id, expected) in [
            ("zoomed", 2.0),
            ("percent-child", 2.0),
            ("em-child", 2.0),
            ("nested-zoom", 3.0),
        ] {
            let actual = facts
                .get(id)
                .and_then(|fact| fact.effective_zoom)
                .unwrap_or(1.0);
            assert!((actual - expected).abs() < 0.001, "{id}: {actual}");
        }
    }

    fn zoom_document_style(root_zoom: f64, body_zoom: f64) -> sm::DocumentStyle {
        let element_style = |zoom| sm::DocumentElementStyle {
            style: vec![declaration(
                sm::StyleProperty::Zoom,
                sm::StyleValue::Number { value: zoom },
            )],
        };
        sm::DocumentStyle {
            root: Some(element_style(root_zoom)),
            body: Some(element_style(body_zoom)),
            ..Default::default()
        }
    }

    fn zoom_layout(model: &sm::SourceModel) -> (BoxTree, LayoutFacts) {
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        layout_model_with_facts(model, &input, &mut measurer).expect("document zoom layout")
    }

    #[test]
    fn document_shell_zoom_supplies_missing_component_ancestors_once() {
        let mut content = element("document-zoom-content", "div", Vec::new());
        content
            .style
            .push(declaration(sm::StyleProperty::Width, px(100.0)));
        let root = element(
            "document-zoom-root",
            "div",
            vec![sm::Node::Element(content)],
        );
        let mut model = test_model(root);
        model.document_style = Some(zoom_document_style(2.0, 1.5));
        let (tree, facts) = zoom_layout(&model);
        let content = box_by_id(&tree, "document-zoom-content");
        assert!((content.width - 300.0).abs() < 0.001, "{content:?}");
        let zoom = facts
            .get("document-zoom-content")
            .and_then(|fact| fact.effective_zoom)
            .expect("content zoom fact");
        assert!((zoom - 3.0).abs() < 0.001, "{zoom}");
    }

    #[test]
    fn document_shell_zoom_does_not_apply_twice_inside_a_full_document() {
        let mut content = element("full-document-zoom-content", "div", Vec::new());
        content
            .style
            .push(declaration(sm::StyleProperty::Width, px(100.0)));
        let mut body = element(
            "full-document-zoom-body",
            "body",
            vec![sm::Node::Element(content)],
        );
        body.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 1.5 },
        ));
        let mut html = element(
            "full-document-zoom-html",
            "html",
            vec![sm::Node::Element(body)],
        );
        html.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ));
        let mut model = test_model(html);
        model.document_style = Some(zoom_document_style(2.0, 1.5));
        let (tree, facts) = zoom_layout(&model);
        let content = box_by_id(&tree, "full-document-zoom-content");
        assert!((content.width - 300.0).abs() < 0.001, "{content:?}");
        let zoom = facts
            .get("full-document-zoom-content")
            .and_then(|fact| fact.effective_zoom)
            .expect("content zoom fact");
        assert!((zoom - 3.0).abs() < 0.001, "{zoom}");
    }

    #[test]
    fn zoom_scales_text_and_normal_line_height_without_scaling_the_inherited_font_twice() {
        let mut zoomed = element("zoomed-text", "div", vec![text("zoomed-text-run", "hello")]);
        zoomed.style.push(declaration(
            sm::StyleProperty::Zoom,
            sm::StyleValue::Number { value: 2.0 },
        ));
        zoomed.style.push(font_declaration(px(10.0), 10.0, 10.0));
        zoomed
            .style
            .push(declaration(sm::StyleProperty::Width, px(100.0)));
        let root = element("text-root", "div", vec![sm::Node::Element(zoomed)]);
        let tree = layout_test_tree(root);
        let zoomed = box_by_id(&tree, "zoomed-text");
        assert!((zoomed.width - 200.0).abs() < 0.001, "{zoomed:?}");
        let line = zoomed.text_lines.first().expect("zoomed text line");
        assert!((line.style.font.size - 20.0).abs() < 0.001, "{line:?}");
        assert!((line.height - 24.0).abs() < 0.001, "{line:?}");
    }

    #[test]
    fn zoom_scales_replaced_element_attribute_and_natural_sizes() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let zoomed = |element: &mut sm::Element| {
            element.style.push(declaration(
                sm::StyleProperty::Zoom,
                sm::StyleValue::Number { value: 2.0 },
            ));
        };
        let mut attributed = element("zoomed-attribute-image", "img", Vec::new());
        attributed.props.insert("width".to_owned(), literal("11"));
        attributed.props.insert("height".to_owned(), literal("7"));
        zoomed(&mut attributed);
        let mut natural = element("zoomed-natural-image", "img", Vec::new());
        natural
            .props
            .insert("intrinsicWidth".to_owned(), literal("13"));
        natural
            .props
            .insert("intrinsicHeight".to_owned(), literal("5"));
        zoomed(&mut natural);
        let mut block_image = element("zoomed-block-image", "img", Vec::new());
        block_image.props.insert("width".to_owned(), literal("11"));
        block_image.props.insert("height".to_owned(), literal("7"));
        block_image
            .style
            .push(declaration(sm::StyleProperty::Display, keyword("block")));
        zoomed(&mut block_image);
        let mut canvas = element("zoomed-canvas", "canvas", Vec::new());
        canvas
            .style
            .push(declaration(sm::StyleProperty::Display, keyword("block")));
        zoomed(&mut canvas);
        let root = element(
            "replaced-zoom-root",
            "div",
            vec![
                sm::Node::Element(attributed),
                sm::Node::Element(natural),
                sm::Node::Element(block_image),
                sm::Node::Element(canvas),
            ],
        );
        let tree = layout_test_tree(root);
        let attributed = box_by_id(&tree, "zoomed-attribute-image");
        assert!((attributed.width - 22.0).abs() < 0.001, "{attributed:?}");
        assert!((attributed.height - 14.0).abs() < 0.001, "{attributed:?}");
        let natural = box_by_id(&tree, "zoomed-natural-image");
        assert!((natural.width - 26.0).abs() < 0.001, "{natural:?}");
        assert!((natural.height - 10.0).abs() < 0.001, "{natural:?}");
        let block_image = box_by_id(&tree, "zoomed-block-image");
        assert!((block_image.width - 22.0).abs() < 0.001, "{block_image:?}");
        assert!((block_image.height - 14.0).abs() < 0.001, "{block_image:?}");
        let canvas = box_by_id(&tree, "zoomed-canvas");
        assert!((canvas.width - 600.0).abs() < 0.001, "{canvas:?}");
        assert!((canvas.height - 300.0).abs() < 0.001, "{canvas:?}");
    }

    #[test]
    fn zero_border_width_does_not_expand_the_border_box() {
        let sized = |id: &str, border_width: f64| {
            let mut element = element(id, "div", Vec::new());
            element
                .style
                .push(declaration(sm::StyleProperty::Width, px(10.0)));
            element
                .style
                .push(declaration(sm::StyleProperty::Height, px(10.0)));
            element.style.push(declaration(
                sm::StyleProperty::BorderWidth,
                px(border_width),
            ));
            sm::Node::Element(element)
        };
        let root = element(
            "border-root",
            "div",
            vec![sized("zero-border", 0.0), sized("visible-border", 3.0)],
        );
        let tree = layout_test_tree(root);
        let zero = box_by_id(&tree, "zero-border");
        assert_eq!(zero.width, 10.0);
        assert_eq!(zero.height, 10.0);
        assert_eq!(zero.border.left, 0.0);
        assert_eq!(zero.border.right, 0.0);
        assert_eq!(zero.border.top, 0.0);
        assert_eq!(zero.border.bottom, 0.0);
        let visible = box_by_id(&tree, "visible-border");
        assert_eq!(visible.width, 16.0);
        assert_eq!(visible.height, 16.0);
        assert_eq!(visible.border.left, 3.0);
    }

    #[test]
    fn display_contents_children_participate_in_parent_flex_layout() {
        let mut first = element("contents-first", "div", Vec::new());
        first
            .style
            .push(declaration(sm::StyleProperty::Width, px(20.0)));
        first
            .style
            .push(declaration(sm::StyleProperty::Height, px(10.0)));
        let mut second = element("contents-second", "div", Vec::new());
        second
            .style
            .push(declaration(sm::StyleProperty::Width, px(30.0)));
        second
            .style
            .push(declaration(sm::StyleProperty::Height, px(10.0)));
        let wrapper = displayed(
            element(
                "contents-wrapper",
                "div",
                vec![sm::Node::Element(first), sm::Node::Element(second)],
            ),
            "contents",
        );
        let root = displayed(
            element("root", "div", vec![sm::Node::Element(wrapper)]),
            "flex",
        );
        let tree = layout_test_tree(root);
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        assert!(
            !boxes.iter().any(|node| node.id == "contents-wrapper"),
            "{tree:#?}"
        );
        let first = box_by_id(&tree, "contents-first");
        let second = box_by_id(&tree, "contents-second");
        assert!(
            (second.x - first.x - 20.0).abs() < 0.001,
            "{first:?} {second:?}"
        );
        assert!((first.width - 20.0).abs() < 0.001, "{first:?}");
        assert!((second.width - 30.0).abs() < 0.001, "{second:?}");
    }

    #[test]
    fn font_relative_lengths_resolve_from_measurer_metrics() {
        let mut wide = element("ch-width", "div", Vec::new());
        wide.style.push(declaration(
            sm::StyleProperty::Width,
            length(10.0, sm::LengthUnit::Ch),
        ));
        wide.style.push(declaration(
            sm::StyleProperty::Height,
            length(2.0, sm::LengthUnit::Lh),
        ));
        let mut water = element("ic-width", "div", Vec::new());
        water.style.push(declaration(
            sm::StyleProperty::Width,
            length(3.0, sm::LengthUnit::Ic),
        ));
        water
            .style
            .push(declaration(sm::StyleProperty::Height, px(1.0)));
        let mut root = element(
            "root",
            "div",
            vec![sm::Node::Element(wide), sm::Node::Element(water)],
        );
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(root);
        let ch = box_by_id(&tree, "ch-width");
        assert!((ch.width - 52.0).abs() < 0.001, "{ch:?}");
        assert!((ch.height - 24.0).abs() < 0.001, "{ch:?}");
        let ic = box_by_id(&tree, "ic-width");
        assert!((ic.width - 30.0).abs() < 0.001, "{ic:?}");
    }

    #[test]
    fn root_line_height_unit_uses_the_root_computed_line_height() {
        let mut child = element("rlh-width", "div", Vec::new());
        child.style.push(declaration(
            sm::StyleProperty::Width,
            length(2.0, sm::LengthUnit::Rlh),
        ));
        child
            .style
            .push(declaration(sm::StyleProperty::Height, px(1.0)));
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        root.style
            .push(declaration(sm::StyleProperty::LineHeight, px(15.0)));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "rlh-width");
        assert!((child.width - 30.0).abs() < 0.001, "{child:?}");
    }

    #[test]
    fn percentless_font_calc_resolves_after_layout() {
        let mut child = element("calc-ch", "div", Vec::new());
        child.style.extend([
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(2ch + 4px)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::Height, px(1.0)),
        ]);
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "calc-ch");
        assert!((child.width - 14.4).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn percentless_font_viewport_calc_resolves_for_normal_flow_height() {
        let mut child = element("calc-vh-em", "div", Vec::new());
        child.style.push(declaration(
            sm::StyleProperty::Height,
            sm::StyleValue::Unresolved {
                reason: "test unresolved calc".to_owned(),
                text: "calc(-3em + 100vh)".to_owned(),
                refinement: None,
            },
        ));
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "calc-vh-em");
        assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn percentless_font_viewport_calc_survives_flex_row_relayout() {
        let mut child = element("calc-vh-em-flex", "div", Vec::new());
        child.style.extend([
            declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(-3em + 100vh)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::FlexBasis, keyword("auto")),
        ]);
        let mut sibling = element("tall-sibling", "div", Vec::new());
        sibling.style.extend([
            declaration(sm::StyleProperty::Width, px(10.0)),
            declaration(sm::StyleProperty::Height, px(490.0)),
        ]);
        let mut root = element(
            "root",
            "div",
            vec![sm::Node::Element(child), sm::Node::Element(sibling)],
        );
        root.style
            .push(declaration(sm::StyleProperty::Display, keyword("flex")));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "calc-vh-em-flex");
        assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn percentless_calc_height_is_a_definite_percentage_basis_for_children() {
        let mut inner = element("inner-percent", "div", Vec::new());
        inner.style.push(declaration(
            sm::StyleProperty::Height,
            sm::StyleValue::Length {
                value: 100.0,
                unit: sm::LengthUnit::Percent,
            },
        ));
        let mut child = element("calc-vh-em-parent", "div", vec![sm::Node::Element(inner)]);
        child.style.push(declaration(
            sm::StyleProperty::Height,
            sm::StyleValue::Unresolved {
                reason: "test unresolved calc".to_owned(),
                text: "calc(-3em + 100vh)".to_owned(),
                refinement: None,
            },
        ));
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "calc-vh-em-parent");
        let inner = box_by_id(&tree, "inner-percent");
        assert!((child.height - 452.0).abs() < 0.001, "{child:?}");
        assert!((inner.height - 452.0).abs() < 0.001, "{inner:?}");
    }

    fn cq_calc(text: &str) -> sm::StyleValue {
        sm::StyleValue::Unresolved {
            reason: "test unresolved calc".to_owned(),
            text: text.to_owned(),
            refinement: None,
        }
    }

    fn sized_container(
        id: &str,
        container_type: &str,
        width: f64,
        height: f64,
        children: Vec<sm::Node>,
    ) -> sm::Element {
        let mut container = element(id, "div", children);
        container.style.extend([
            declaration(sm::StyleProperty::ContainerType, keyword(container_type)),
            declaration(sm::StyleProperty::Width, px(width)),
            declaration(sm::StyleProperty::Height, px(height)),
        ]);
        container
    }

    fn writing_mode(mut element: sm::Element, value: &str) -> sm::Element {
        element.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "writing-mode".into(),
            syntax: sm::StyleSyntax::Stylesheet,
            text: format!("writing-mode:{value}"),
            affects_paint: false,
            affects_layout: true,
            location: location(),
        });
        element
    }

    #[test]
    fn size_container_establishes_both_axes() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 10.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn inline_size_container_covers_only_the_inline_axis() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
        ]);
        let container = sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // The inline axis uses the container content width; the block axis finds no
        // eligible container and uses the small-viewport height (500 / 100).
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn logical_container_units_follow_the_same_axes() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
            declaration(P::Height, length(50.0, sm::LengthUnit::Cqb)),
        ]);
        let container = sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // cqi uses the inline-size container; cqb uses the small-viewport fallback.
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 250.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_query_length_falls_back_to_small_viewport_without_container() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(25.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(10.0, sm::LengthUnit::Cqh)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // The 500x500 test viewport gives 5px per small-viewport unit on both axes.
        assert!((child.width - 125.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn nested_containers_use_the_nearest_ancestor() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
        ]);
        let inner = sized_container(
            "cq-inner",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let outer = sized_container(
            "cq-outer",
            "size",
            400.0,
            300.0,
            vec![sm::Node::Element(inner)],
        );
        let root = element("root", "div", vec![sm::Node::Element(outer)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 50.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_units_use_the_content_box_not_the_border_box() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let mut container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        container.style.extend([
            declaration(P::PaddingStart, px(10.0)),
            declaration(P::PaddingEnd, px(10.0)),
            declaration(P::BorderLeftWidth, px(5.0)),
            declaration(P::BorderRightWidth, px(5.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // Content width stays the declared 200 (content-box sizing); the border box is
        // 230, so a border-box basis would give 115 instead.
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn classic_scrollbar_gutters_keep_container_units_unproven() {
        use sm::StyleProperty as P;
        let case = |overflow_x: Option<&str>,
                    overflow_y: Option<&str>,
                    scrollbar_width: Option<&str>| {
            let mut child = element("cq-child", "div", Vec::new());
            child.style.extend([
                declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
                declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
            ]);
            let mut container = sized_container(
                "cq-container",
                "size",
                200.0,
                100.0,
                vec![sm::Node::Element(child)],
            );
            for (property, value) in [(P::OverflowX, overflow_x), (P::OverflowY, overflow_y)] {
                if let Some(value) = value {
                    container.style.push(declaration(property, keyword(value)));
                }
            }
            if let Some(value) = scrollbar_width {
                container.unmodeled_style.push(sm::UnmodeledStyle {
                    substituted_value: None,
                    css_property: "scrollbar-width".into(),
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: format!("scrollbar-width:{value}"),
                    affects_paint: false,
                    affects_layout: true,
                    location: location(),
                });
            }
            let root = element("root", "div", vec![sm::Node::Element(container)]);
            let input = LayoutInput {
                component: "component".to_owned(),
                width: 500.0,
                height: 500.0,
                root_font_size: Some(16.0),
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let mut measurer = DeterministicTextMeasurer::default();
            let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
                .expect("layout test model");
            (
                box_by_id(&tree, "cq-child").clone(),
                facts["cq-container"].inline_size_input_proven,
            )
        };

        let (vertical_scroll, proven) = case(None, Some("scroll"), None);
        assert!(
            vertical_scroll
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("width:"))
                && !proven,
            "a vertical classic scrollbar can reduce the inline content box: {vertical_scroll:?}"
        );
        let (horizontal_scroll, _) = case(Some("scroll"), Some("clip"), None);
        assert!(
            horizontal_scroll.unresolved.iter().any(|entry| {
                entry.starts_with("height:")
                    && entry.contains("the query-container geometry is not proven")
            }) && !horizontal_scroll
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("width:")),
            "a horizontal classic scrollbar risks the block axis, not the inline axis: {horizontal_scroll:?}"
        );
        let (hidden, proven) = case(None, Some("hidden"), None);
        assert!(
            (hidden.width - 100.0).abs() < 0.001
                && !hidden
                    .unresolved
                    .iter()
                    .any(|entry| entry.starts_with("width:"))
                && proven,
            "overflow-y:hidden has no automatic vertical gutter; its cross-axis conversion can still risk cqh: {hidden:?}"
        );
        let (no_scrollbar, proven) = case(None, Some("scroll"), Some("none"));
        assert!(
            (no_scrollbar.width - 100.0).abs() < 0.001
                && no_scrollbar.unresolved.is_empty()
                && proven,
            "scrollbar-width:none proves the gutter absent: {no_scrollbar:?}"
        );
    }

    #[test]
    fn container_calc_mixing_cq_and_px_resolves() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, cq_calc("calc(10cqw + 4px)")),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 24.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_calc_falls_back_to_small_viewport_inside_calc() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, cq_calc("calc(10cqw + 4px)")),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 54.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn unresolved_container_type_ancestor_keeps_length_unresolved() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let mut container = element("cq-maybe", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(
                P::ContainerType,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved container-type".to_owned(),
                    text: "var(--container-type)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(P::Width, px(200.0)),
            declaration(P::Height, px(100.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!(
            child
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("width:")
                    && entry.contains("container-type is unresolved")),
            "{child:?}"
        );
        assert!((child.width - 100.0).abs() > 0.001, "{child:?}");
    }

    #[test]
    fn size_container_auto_block_size_keeps_cqh_unresolved() {
        use sm::StyleProperty as P;
        let mut probe = element("cq-probe", "div", Vec::new());
        probe.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
        ]);
        let mut content = element("cq-content", "div", Vec::new());
        content.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(80.0)),
        ]);
        let mut container = element(
            "cq-container",
            "div",
            vec![sm::Node::Element(content), sm::Node::Element(probe)],
        );
        container.style.extend([
            declaration(P::ContainerType, keyword("size")),
            declaration(P::Width, px(200.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let probe = box_by_id(&tree, "cq-probe");
        // Without size containment the auto block size would be 80 and 50cqh would be 40.
        // Chrome sizes the contained box as empty instead. dui does not implement that
        // phase yet, so the length must remain unknown rather than use the uncontained 80.
        assert!((probe.height - 40.0).abs() > 0.001, "{probe:?}");
        assert!(
            probe.unresolved.iter().any(|entry| {
                entry.starts_with("height:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "{probe:?}"
        );
    }

    #[test]
    fn inline_size_container_shrink_to_fit_flex_item_keeps_cqw_unresolved() {
        use sm::StyleProperty as P;
        let mut probe = element("cq-probe", "div", Vec::new());
        probe.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut content = element("cq-content", "div", Vec::new());
        content.style.extend([
            declaration(P::Width, px(160.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = element(
            "cq-container",
            "div",
            vec![sm::Node::Element(content), sm::Node::Element(probe)],
        );
        container
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let mut flex = displayed(
            element("cq-flex", "div", vec![sm::Node::Element(container)]),
            "flex",
        );
        flex.style.extend([
            declaration(P::Width, px(400.0)),
            declaration(P::Height, px(100.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(flex)]);
        let tree = layout_test_tree(root);
        let probe = box_by_id(&tree, "cq-probe");
        // The uncontained shrink-to-fit width is 160, which would incorrectly give 80.
        // Inline-size containment sizes the flex item's inline axis as empty in Chrome.
        assert!((probe.width - 80.0).abs() > 0.001, "{probe:?}");
        assert!(
            probe.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "{probe:?}"
        );
    }

    #[test]
    fn definite_query_container_size_still_resolves_exactly() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(50.0, sm::LengthUnit::Cqh)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            311.0,
            137.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 155.5).abs() < 0.001, "{child:?}");
        assert!((child.height - 68.5).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_query_units_use_the_unscaled_container_size_once() {
        use sm::StyleProperty as P;
        let mut inherited_zoom_child = element("cq-inherited-zoom-child", "div", Vec::new());
        inherited_zoom_child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut nested_zoom_child = element("cq-nested-zoom-child", "div", Vec::new());
        nested_zoom_child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
            declaration(P::Zoom, sm::StyleValue::Number { value: 2.0 }),
        ]);
        let mut container = sized_container(
            "cq-zoomed-container",
            "size",
            100.0,
            100.0,
            vec![
                sm::Node::Element(inherited_zoom_child),
                sm::Node::Element(nested_zoom_child),
            ],
        );
        container
            .style
            .push(declaration(P::Zoom, sm::StyleValue::Number { value: 2.0 }));
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let inherited = box_by_id(&tree, "cq-inherited-zoom-child");
        assert!((inherited.width - 100.0).abs() < 0.001, "{inherited:?}");
        assert!((inherited.height - 20.0).abs() < 0.001, "{inherited:?}");
        assert!(inherited.unresolved.is_empty(), "{inherited:?}");
        let nested = box_by_id(&tree, "cq-nested-zoom-child");
        assert!((nested.width - 200.0).abs() < 0.001, "{nested:?}");
        assert!((nested.height - 40.0).abs() < 0.001, "{nested:?}");
        assert!(nested.unresolved.is_empty(), "{nested:?}");
    }

    #[test]
    fn fill_available_inline_size_container_resolves_cqw() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = element("cq-container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // The auto-width block container fills the 500px test viewport.
        assert!((child.width - 250.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn percentage_inline_size_container_resolves_when_its_basis_is_definite() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = element("cq-container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::ContainerType, keyword("inline-size")),
            declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
        ]);
        let mut parent = element("cq-parent", "div", vec![sm::Node::Element(container)]);
        parent.style.extend([
            declaration(P::Width, px(400.0)),
            declaration(P::Height, px(100.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(parent)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 200.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn grid_item_percentage_width_does_not_use_a_content_sized_area() {
        use sm::StyleProperty as P;
        let mut probe = element("cq-probe", "div", Vec::new());
        probe.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut content = element("cq-content", "div", Vec::new());
        content.style.extend([
            declaration(P::Width, px(160.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = element(
            "cq-container",
            "div",
            vec![sm::Node::Element(content), sm::Node::Element(probe)],
        );
        container.style.extend([
            declaration(P::ContainerType, keyword("inline-size")),
            declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
        ]);
        let mut grid = displayed(
            element("cq-grid", "div", vec![sm::Node::Element(container)]),
            "grid",
        );
        grid.style.extend([
            declaration(P::Width, px(500.0)),
            declaration(
                P::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)],
                },
            ),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(grid)]);
        let tree = layout_test_tree(root);
        let probe = box_by_id(&tree, "cq-probe");
        assert!(
            probe.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "{probe:?}"
        );
    }

    #[test]
    fn applied_inline_containment_proves_the_final_grid_width_for_cqw() {
        use sm::StyleProperty as P;
        let mut probe = element("cq-probe", "div", Vec::new());
        probe.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut wide = element("cq-wide", "div", Vec::new());
        wide.style.extend([
            declaration(P::Width, px(400.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = displayed(
            element(
                "contained",
                "div",
                vec![sm::Node::Element(wide), sm::Node::Element(probe)],
            ),
            "grid",
        );
        container
            .style
            .push(declaration(P::ContainerType, keyword("inline-size")));
        let mut root = displayed(
            element("root", "div", vec![sm::Node::Element(container)]),
            "grid",
        );
        root.style.extend([
            declaration(P::Width, px(500.0)),
            declaration(P::GridTemplateColumns, fixed_grid_tracks(&[300.0, 40.0])),
        ]);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let (tree, facts) = layout_model_with_inline_containment(
            &test_model(root),
            &input,
            &mut DeterministicTextMeasurer::default(),
            &BTreeSet::from(["contained".to_owned()]),
        )
        .expect("contained layout");
        assert!(facts["contained"].inline_size_contained);
        let container = box_by_id(&tree, "contained");
        let probe = box_by_id(&tree, "cq-probe");
        assert!((container.width - 300.0).abs() < 0.001, "{container:?}");
        assert!((probe.width - 150.0).abs() < 0.001, "{probe:?}");
        assert!(probe.unresolved.is_empty(), "{probe:?}");
    }

    #[test]
    fn table_display_container_keeps_container_units_unproven() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let container = displayed(
            sized_container(
                "cq-container",
                "inline-size",
                200.0,
                100.0,
                vec![sm::Node::Element(child)],
            ),
            "table",
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
            .expect("layout test model");
        let child_box = box_by_id(&tree, "cq-child");
        assert!(
            child_box.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "size containment does not apply to a table box: {child_box:?}"
        );
        assert!(
            !facts["cq-container"].inline_size_input_proven,
            "a table box must not supply proven inline-size evidence: {facts:?}"
        );
    }

    #[test]
    fn unknown_display_container_keeps_container_units_unproven() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(10.0)),
        ]);
        let container = displayed(
            sized_container(
                "cq-container",
                "inline-size",
                200.0,
                100.0,
                vec![sm::Node::Element(child)],
            ),
            "bogus",
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (tree, facts) = layout_model_with_facts(&test_model(root), &input, &mut measurer)
            .expect("layout test model");
        let child_box = box_by_id(&tree, "cq-child");
        assert!(
            child_box.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "an unrecognized display keyword cannot prove the query container's box type: {child_box:?}"
        );
        assert!(
            !facts["cq-container"].inline_size_input_proven,
            "an unrecognized display keyword must not supply proven inline-size evidence: {facts:?}"
        );
    }

    #[test]
    fn writing_mode_evidence_keeps_container_unit_axes_unproven() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        container.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "writing-mode".into(),
            syntax: sm::StyleSyntax::Stylesheet,
            text: "writing-mode:vertical-rl".into(),
            affects_paint: false,
            affects_layout: true,
            location: location(),
        });
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!(
            child.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "vertical writing-mode evidence must not leave 50cqi at the horizontal 100px result: {child:?}"
        );
    }

    #[test]
    fn horizontal_writing_mode_evidence_still_resolves_container_units() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = sized_container(
            "cq-container",
            "inline-size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        container.unmodeled_style.push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "writing-mode".into(),
            syntax: sm::StyleSyntax::Stylesheet,
            text: "writing-mode:horizontal-tb".into(),
            affects_paint: false,
            affects_layout: true,
            location: location(),
        });
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn display_contents_writing_mode_still_reaches_the_query_container() {
        use sm::StyleProperty as P;
        let case = |outer_mode: &str, inner_mode: Option<&str>| {
            let mut child = element("cq-child", "div", Vec::new());
            child.style.extend([
                declaration(P::Width, length(50.0, sm::LengthUnit::Cqi)),
                declaration(P::Height, px(10.0)),
            ]);
            let container = sized_container(
                "cq-container",
                "inline-size",
                200.0,
                100.0,
                vec![sm::Node::Element(child)],
            );
            let mut inner = displayed(
                element("inner", "div", vec![sm::Node::Element(container)]),
                "contents",
            );
            if let Some(mode) = inner_mode {
                inner = writing_mode(inner, mode);
            }
            let outer = writing_mode(
                displayed(
                    element("outer", "div", vec![sm::Node::Element(inner)]),
                    "contents",
                ),
                outer_mode,
            );
            let root = element("root", "div", vec![sm::Node::Element(outer)]);
            box_by_id(&layout_test_tree(root), "cq-child").clone()
        };

        let inherited_vertical = case("vertical-rl", None);
        assert!(
            inherited_vertical.unresolved.iter().any(|entry| {
                entry.starts_with("width:")
                    && entry.contains("the query-container geometry is not proven")
            }),
            "writing-mode inherits through a display:contents ancestor: {inherited_vertical:?}"
        );
        let overridden_horizontal = case("vertical-rl", Some("horizontal-tb"));
        assert!(
            (overridden_horizontal.width - 100.0).abs() < 0.001
                && overridden_horizontal.unresolved.is_empty(),
            "a nearer horizontal writing mode overrides the vertical ancestor: {overridden_horizontal:?}"
        );
    }

    #[test]
    fn cqmin_and_cqmax_use_the_smaller_and_larger_axis() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(10.0, sm::LengthUnit::Cqmin)),
            declaration(P::Height, length(10.0, sm::LengthUnit::Cqmax)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // cqi basis is 2.0, cqb basis is 1.0: cqmin uses 1.0, cqmax uses 2.0.
        assert!((child.width - 10.0).abs() < 0.001, "{child:?}");
        assert!((child.height - 20.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_units_resolve_iteratively_across_nested_containers() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let mut middle = element("cq-middle", "div", vec![sm::Node::Element(child)]);
        middle.style.extend([
            declaration(P::ContainerType, keyword("size")),
            declaration(P::Width, length(50.0, sm::LengthUnit::Cqw)),
            declaration(P::Height, px(100.0)),
        ]);
        let outer = sized_container(
            "cq-outer",
            "size",
            400.0,
            300.0,
            vec![sm::Node::Element(middle)],
        );
        let root = element("root", "div", vec![sm::Node::Element(outer)]);
        let tree = layout_test_tree(root);
        let middle = box_by_id(&tree, "cq-middle");
        let child = box_by_id(&tree, "cq-child");
        // The middle container is 200 wide (50cqw of 400); the child is half of that.
        assert!((middle.width - 200.0).abs() < 0.001, "{middle:?}");
        assert!((child.width - 100.0).abs() < 0.001, "{child:?}");
        assert!(middle.unresolved.is_empty(), "{middle:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn container_units_resolve_padding_gap_margin_and_inset() {
        use sm::StyleProperty as P;
        let mut first = element("cq-first", "div", Vec::new());
        first.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut second = element("cq-second", "div", Vec::new());
        second.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
            declaration(P::MarginStart, length(5.0, sm::LengthUnit::Cqw)),
        ]);
        let mut wrapper = displayed(
            element(
                "cq-wrapper",
                "div",
                vec![sm::Node::Element(first), sm::Node::Element(second)],
            ),
            "flex",
        );
        wrapper.style.extend([
            declaration(P::ColumnGap, length(10.0, sm::LengthUnit::Cqw)),
            declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Cqw)),
            declaration(P::Width, px(200.0)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            400.0,
            100.0,
            vec![sm::Node::Element(wrapper)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let wrapper_box = box_by_id(&tree, "cq-wrapper");
        let first = box_by_id(&tree, "cq-first");
        let second = box_by_id(&tree, "cq-second");
        // 10cqw of 400 is 40 padding; the gap is another 40 and the margin 20.
        assert!(
            (wrapper_box.padding.left - 40.0).abs() < 0.001,
            "{wrapper_box:?}"
        );
        assert!((first.x - 40.0).abs() < 0.001, "{first:?}");
        assert!(
            (second.x - first.x - 10.0 - 40.0 - 20.0).abs() < 0.001,
            "{first:?} {second:?}"
        );
        assert!(wrapper_box.unresolved.is_empty(), "{wrapper_box:?}");

        let mut positioned = element("cq-positioned", "div", Vec::new());
        positioned.style.extend([
            declaration(P::Position, keyword("absolute")),
            declaration(P::Left, length(10.0, sm::LengthUnit::Cqw)),
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(positioned)],
        );
        container
            .style
            .push(declaration(P::Position, keyword("relative")));
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let positioned = box_by_id(&tree, "cq-positioned");
        assert!((positioned.x - 20.0).abs() < 0.001, "{positioned:?}");
        assert!(positioned.unresolved.is_empty(), "{positioned:?}");
    }

    #[test]
    fn border_radius_in_container_units_is_paint_only_for_layout() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
            declaration(P::BorderRadius, length(5.0, sm::LengthUnit::Cqh)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // Radii paint without moving or sizing the box; the unit never disturbs geometry.
        assert_eq!((child.width, child.height), (10.0, 10.0));
        assert!(
            !child
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("borderRadius:")),
            "{child:?}"
        );
    }

    #[test]
    fn container_units_resolve_grid_tracks() {
        use sm::StyleProperty as P;
        let mut first = element("cq-first", "div", Vec::new());
        first.style.push(declaration(P::Height, px(10.0)));
        let mut second = element("cq-second", "div", Vec::new());
        second.style.push(declaration(P::Height, px(10.0)));
        let mut grid = displayed(
            element(
                "cq-grid",
                "div",
                vec![sm::Node::Element(first), sm::Node::Element(second)],
            ),
            "grid",
        );
        grid.style.push(declaration(
            P::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![
                    sm::GridTrack::Length(sm::Length {
                        value: 10.0,
                        unit: sm::LengthUnit::Cqw,
                    }),
                    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                ],
            },
        ));
        let container = sized_container(
            "cq-container",
            "size",
            400.0,
            100.0,
            vec![sm::Node::Element(grid)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let first = box_by_id(&tree, "cq-first");
        let second = box_by_id(&tree, "cq-second");
        // 10cqw of 400 is a 40px first column; the fraction track takes the rest.
        assert!((first.width - 40.0).abs() < 0.001, "{first:?}");
        assert!((second.x - 40.0).abs() < 0.001, "{second:?}");
        let grid = box_by_id(&tree, "cq-grid");
        assert!(
            !grid
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("gridTemplateColumns:")),
            "{grid:?}"
        );
    }

    #[test]
    fn container_calc_with_clamp_and_min_max_resolves() {
        use sm::StyleProperty as P;
        let mut child = element("cq-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Width, cq_calc("calc(min(80cqw, 150px) + 4px)")),
            declaration(P::Height, length(1.0, sm::LengthUnit::Px)),
        ]);
        let container = sized_container(
            "cq-container",
            "size",
            200.0,
            100.0,
            vec![sm::Node::Element(child)],
        );
        let root = element("root", "div", vec![sm::Node::Element(container)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "cq-child");
        // min(160, 150) is 150 plus 4px.
        assert!((child.width - 154.0).abs() < 0.001, "{child:?}");
        assert!(child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn ratio_free_control_does_not_take_height_from_width_in_a_flex_column() {
        use sm::StyleProperty as P;
        for width in [180.0, 420.0] {
            let mut pane = element("pane", "div", Vec::new());
            pane.style.extend([
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                declaration(P::MinHeight, px(0.0)),
                declaration(P::OverflowY, keyword("auto")),
            ]);
            let mut control = displayed(element("control", "textarea", Vec::new()), "flex");
            control.style.extend([
                declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
                declaration(P::PaddingTop, px(8.0)),
                declaration(P::PaddingBottom, px(8.0)),
                declaration(P::BoxSizing, keyword("border-box")),
                declaration(P::MinHeight, px(48.0)),
            ]);
            let mut composer = displayed(
                element("composer", "div", vec![sm::Node::Element(control)]),
                "flex",
            );
            composer
                .style
                .push(declaration(P::Direction, keyword("column")));
            let mut outer = displayed(
                element(
                    "outer",
                    "div",
                    vec![sm::Node::Element(pane), sm::Node::Element(composer)],
                ),
                "flex",
            );
            outer.style.extend([
                declaration(P::Width, px(width)),
                declaration(P::Height, px(320.0)),
                declaration(P::Direction, keyword("column")),
            ]);
            let tree = layout_test_tree(outer);
            let field = box_by_id(&tree, "control");
            assert_eq!((field.width, field.height), (width, 48.0));
            assert_eq!(box_by_id(&tree, "pane").height, 272.0);
        }
    }

    #[test]
    fn replaced_measurement_transfers_only_real_ratios() {
        use sm::StyleProperty as P;
        for (tag, width, height, axis, expected) in [
            ("canvas", 0, 30, P::Width, (120.0, 30.0)),
            ("canvas", 40, 0, P::Height, (40.0, 120.0)),
            ("canvas", 40, 20, P::Width, (120.0, 60.0)),
            ("canvas", 40, 20, P::Height, (240.0, 120.0)),
        ] {
            let mut item = displayed(element("item", tag, vec![]), "block");
            for (name, value) in [("width", width), ("height", height)] {
                item.props.insert(
                    name.into(),
                    sm::Expr::Literal {
                        value: serde_json::json!(value),
                    },
                );
            }
            item.style.push(declaration(axis, px(120.0)));
            let mut outer = displayed(
                element("outer", "div", vec![sm::Node::Element(item)]),
                "flex",
            );
            outer
                .style
                .push(declaration(P::AlignItems, keyword("start")));
            let tree = layout_test_tree(outer);
            let node = box_by_id(&tree, "item");
            assert_eq!(
                (node.width, node.height),
                expected,
                "{axis:?} {width} x {height}"
            );
        }
    }

    #[test]
    fn percentless_calc_min_height_sizes_a_replaced_input() {
        let mut input = element("calc-input", "input", Vec::new());
        input.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::FontSize, px(16.0)),
            declaration(
                sm::StyleProperty::MinHeight,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(1.5em + .5rem + calc(1px * 2))".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(input)]);
        let tree = layout_test_tree(root);
        let input_box = box_by_id(&tree, "calc-input");
        assert!((input_box.height - 34.0).abs() < 0.001, "{input_box:?}");
        assert!(input_box.unresolved.is_empty(), "{input_box:?}");
    }

    #[test]
    fn percent_width_replaced_input_keeps_proven_width_with_calc_min_height() {
        let mut input = element("exact-input", "input", Vec::new());
        input.props.insert(
            "type".to_owned(),
            sm::Expr::Literal {
                value: serde_json::Value::String("email".to_owned()),
            },
        );
        input.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
            declaration(
                sm::StyleProperty::Width,
                length(100.0, sm::LengthUnit::Percent),
            ),
            declaration(
                sm::StyleProperty::FontSize,
                length(0.875, sm::LengthUnit::Rem),
            ),
            declaration(
                sm::StyleProperty::LineHeight,
                sm::StyleValue::Number { value: 1.5 },
            ),
            declaration(
                sm::StyleProperty::PaddingTop,
                length(0.25, sm::LengthUnit::Rem),
            ),
            declaration(
                sm::StyleProperty::PaddingBottom,
                length(0.25, sm::LengthUnit::Rem),
            ),
            declaration(
                sm::StyleProperty::PaddingStart,
                length(0.5, sm::LengthUnit::Rem),
            ),
            declaration(
                sm::StyleProperty::PaddingEnd,
                length(0.5, sm::LengthUnit::Rem),
            ),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
            declaration(sm::StyleProperty::Appearance, keyword("none")),
            declaration(sm::StyleProperty::MarginTop, px(0.0)),
            declaration(sm::StyleProperty::MarginBottom, px(0.0)),
            declaration(
                sm::StyleProperty::MinHeight,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(1.5em + .5rem + calc(1px * 2))".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let mut parent = element("parent", "div", vec![sm::Node::Element(input)]);
        parent.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(
                sm::StyleProperty::Width,
                length(83.33333333, sm::LengthUnit::Percent),
            ),
            declaration(sm::StyleProperty::FlexBasis, keyword("auto")),
        ]);
        let mut row = element("row", "div", vec![sm::Node::Element(parent)]);
        row.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Width, px(1065.1875)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(row)]);
        let tree = layout_test_tree(root);
        let input_box = box_by_id(&tree, "exact-input");
        assert!((input_box.width - 887.65625).abs() < 0.01, "{input_box:?}");
        assert!((input_box.height - 31.0).abs() < 0.01, "{input_box:?}");
        assert!(input_box.unresolved.is_empty(), "{input_box:?}");
    }

    #[test]
    fn percent_font_calc_stays_unresolved_for_normal_flow() {
        let mut child = element("calc-percent", "div", Vec::new());
        child.style.extend([
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(100% - 2ch)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::Height, px(1.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "calc-percent");
        assert!(!child.unresolved.is_empty(), "{child:?}");
    }

    #[test]
    fn unknown_font_metrics_stay_unknown() {
        let mut child = element("unknown-ex", "div", Vec::new());
        child.style.push(declaration(
            sm::StyleProperty::Width,
            length(4.0, sm::LengthUnit::Ex),
        ));
        child.style.push(declaration(
            sm::StyleProperty::Height,
            length(4.0, sm::LengthUnit::Cap),
        ));
        let root = element("root", "div", vec![sm::Node::Element(child)]);
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "unknown-ex");
        assert!(
            child
                .unresolved
                .iter()
                .any(|entry| entry == "width: font metric ex is unknown"),
            "{child:?}"
        );
        assert!(
            child
                .unresolved
                .iter()
                .any(|entry| entry == "height: font metric cap is unknown"),
            "{child:?}"
        );
    }

    #[test]
    fn font_size_ch_uses_parent_metrics_and_computes_to_absolute_length() {
        let mut grandchild = element("grandchild", "div", vec![text("grandchild-text", "x")]);
        grandchild
            .style
            .push(declaration(sm::StyleProperty::FontSize, keyword("inherit")));
        let mut child = element("child", "div", vec![sm::Node::Element(grandchild)]);
        child.style.push(declaration(
            sm::StyleProperty::FontSize,
            length(2.0, sm::LengthUnit::Ch),
        ));
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(root);
        let grandchild = box_by_id(&tree, "grandchild");
        let size = grandchild.text_lines[0].style.font.size;
        assert!((size - 10.4).abs() < 0.001, "{grandchild:?}");
    }

    #[test]
    fn font_size_evidence_separates_text_metrics_from_em_resolution() {
        let mut badge = element(
            "badge",
            "div",
            vec![
                sm::Node::Element(element("badge-child", "div", vec![text("badge-text", "x")])),
                sm::Node::Element(element(
                    "unitless-child",
                    "div",
                    vec![text("unitless-text", "x")],
                )),
            ],
        );
        badge.style.push(font_declaration(
            length(0.65, sm::LengthUnit::Em),
            4.875,
            6.0,
        ));
        badge.style.push(declaration(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Number { value: 1.0 },
        ));
        let child = match &mut badge.children[0] {
            sm::Node::Element(child) => child,
            _ => panic!("child element"),
        };
        child.style.push(declaration(
            sm::StyleProperty::Width,
            length(2.0, sm::LengthUnit::Em),
        ));
        child.style.push(declaration(
            sm::StyleProperty::LineHeight,
            length(0.5, sm::LengthUnit::Em),
        ));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(badge)]));
        let child_box = box_by_id(&tree, "badge-child");
        assert!(
            (child_box.width - 9.75).abs() < 0.001,
            "width: 2em uses the unclamped specified 4.875px: {child_box:?}"
        );
        let line = child_box
            .text_lines
            .first()
            .unwrap_or_else(|| panic!("badge child text line: {child_box:?}"));
        assert!(
            (line.style.font.size - 6.0).abs() < 0.001,
            "text metrics use the clamped computed size: {line:?}"
        );
        assert!(
            (line.style.line_height.unwrap_or_default() - 2.4375).abs() < 0.001,
            "length line-height uses the unclamped specified size: {line:?}"
        );
        let unitless_box = box_by_id(&tree, "unitless-child");
        let unitless_line = unitless_box
            .text_lines
            .first()
            .unwrap_or_else(|| panic!("unitless child text line: {unitless_box:?}"));
        assert!(
            (unitless_line.style.font.size - 6.0).abs() < 0.001,
            "inherited text metrics keep the clamped computed size: {unitless_line:?}"
        );
        assert!(
            (unitless_line.style.line_height.unwrap_or_default() - 6.0).abs() < 0.001,
            "unitless line-height uses the clamped computed size: {unitless_line:?}"
        );
    }

    #[test]
    fn normal_line_height_under_font_size_evidence_uses_the_clamped_computed_size() {
        let mut clamped = element("clamped", "div", vec![text("clamped-text", "Ag")]);
        clamped.style.push(font_declaration(
            length(0.65, sm::LengthUnit::Em),
            4.875,
            6.0,
        ));
        clamped.style.push(declaration(
            sm::StyleProperty::LineHeight,
            keyword("normal"),
        ));
        let mut reference = element("reference", "div", vec![text("reference-text", "Ag")]);
        reference.style.push(declaration(
            sm::StyleProperty::FontSize,
            length(6.0, sm::LengthUnit::Px),
        ));
        reference.style.push(declaration(
            sm::StyleProperty::LineHeight,
            keyword("normal"),
        ));
        let mut unclamped = element("unclamped", "div", vec![text("unclamped-text", "Ag")]);
        unclamped.style.push(declaration(
            sm::StyleProperty::FontSize,
            length(4.875, sm::LengthUnit::Px),
        ));
        unclamped.style.push(declaration(
            sm::StyleProperty::LineHeight,
            keyword("normal"),
        ));
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                sm::Node::Element(clamped),
                sm::Node::Element(reference),
                sm::Node::Element(unclamped),
            ],
        ));
        let clamped_box = box_by_id(&tree, "clamped");
        let reference_box = box_by_id(&tree, "reference");
        let unclamped_box = box_by_id(&tree, "unclamped");
        assert!(
            (clamped_box.height - reference_box.height).abs() < 0.001,
            "normal line-height follows the clamped 6px font: {clamped_box:?} vs {reference_box:?}"
        );
        assert!(
            (clamped_box.height - unclamped_box.height).abs() > 0.001,
            "the clamped box must not use the unclamped 4.875px metrics: {clamped_box:?} vs {unclamped_box:?}"
        );
    }

    #[test]
    fn calc_parser_resolves_font_relative_units_with_element_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics {
                ch: Some(5.2),
                ex: None,
                cap: None,
                ic: Some(10.0),
                lh: Some(12.0),
                rlh: Some(15.0),
            },
        };
        let px = parse_calc_length("calc(10ch + 2px)", env, 10.0, 0.0).expect("calc");
        assert!((px - 54.0).abs() < 0.001);
        assert_eq!(parse_calc_length("calc(1ex + 2px)", env, 10.0, 0.0), None);
    }

    #[test]
    fn closed_select_is_a_leaf_without_option_boxes() {
        let mut select = select_fixture("language-select");
        select
            .style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let mut root = element("root", "div", vec![sm::Node::Element(select)]);
        root.style
            .push(declaration(sm::StyleProperty::Direction, keyword("row")));
        let tree = layout_test_tree(root);
        let select_box = box_by_id(&tree, "language-select");
        assert!(select_box.children.is_empty(), "{select_box:?}");
        assert!(select_box.width > 60.0, "{select_box:?}");
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        assert!(
            !boxes
                .iter()
                .any(|node| node.tag.as_deref() == Some("option"))
        );
    }

    fn empty_control(tag: &str, sizing: &str) -> sm::Element {
        let mut control = element("control", tag, vec![]);
        control.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-block")),
            declaration(sm::StyleProperty::BoxSizing, keyword(sizing)),
            declaration(sm::StyleProperty::Width, px(84.0)),
            declaration(sm::StyleProperty::Height, px(26.0)),
            declaration(sm::StyleProperty::PaddingStart, px(4.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
        ]);
        control
    }

    #[test]
    fn empty_inline_controls_occupy_space_between_text_runs() {
        for tag in ["input", "textarea"] {
            let control = empty_control(tag, "border-box");
            let tree = layout_test_tree(element(
                "root",
                "div",
                vec![
                    text("before", "A"),
                    sm::Node::Element(control),
                    text("after", "B"),
                ],
            ));
            let node = box_by_id(&tree, "control");
            assert_eq!((node.width, node.height), (84.0, 26.0), "{node:?}");
            let root = box_by_id(&tree, "root");
            assert!(root.height >= node.height);
            let lines = &root.text_lines;
            assert_eq!(lines.len(), 2, "{lines:?}");
            assert_eq!((lines[0].text.as_str(), lines[1].text.as_str()), ("A", "B"));
            assert!(
                node.x > 0.0 && lines[1].x >= node.x + node.width - 0.01,
                "{root:?}"
            );
        }
    }

    #[test]
    fn empty_inline_controls_keep_standalone_content_size_and_wrap_as_one_box() {
        for standalone in [true, false] {
            let mut children = Vec::new();
            if !standalone {
                children.push(text("before", "Start "));
            }
            children.push(sm::Node::Element(empty_control("input", "content-box")));
            let mut root = element("root", "div", children);
            root.style
                .push(declaration(sm::StyleProperty::Width, px(90.0)));
            let tree = layout_test_tree(root);
            let node = box_by_id(&tree, "control");
            assert_eq!((node.width, node.height), (88.0, 28.0), "{node:?}");
            assert_eq!(node.x, 0.0, "{node:?}");
            assert_eq!(node.y >= 16.0, !standalone, "{node:?}");
        }
    }

    #[test]
    fn empty_inline_controls_preserve_unknown_and_hidden_sizes() {
        for tag in ["input", "textarea"] {
            let auto = element("auto", tag, vec![]);
            let mut unknown = element("unknown", tag, vec![]);
            unknown.style.extend([
                declaration(sm::StyleProperty::PaddingStart, px(4.0)),
                declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
                declaration(
                    sm::StyleProperty::Width,
                    sm::StyleValue::Unresolved {
                        reason: "unresolved width".to_owned(),
                        text: "var(--size)".to_owned(),
                        refinement: None,
                    },
                ),
                declaration(sm::StyleProperty::Height, px(26.0)),
            ]);
            let mut hidden = empty_control(tag, "border-box");
            hidden.style[0] = declaration(sm::StyleProperty::Display, keyword("none"));
            let tree = layout_test_tree(element(
                "root",
                "div",
                vec![
                    sm::Node::Element(auto),
                    sm::Node::Element(unknown),
                    sm::Node::Element(hidden),
                ],
            ));
            for id in ["auto", "unknown"] {
                let node = box_by_id(&tree, id);
                assert_eq!((node.width, node.height), (0.0, 0.0), "{node:?}");
                assert!(
                    node.unresolved
                        .iter()
                        .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN)),
                    "{node:?}"
                );
            }
            let hidden = box_by_id(&tree, "control");
            assert_eq!((hidden.width, hidden.height), (0.0, 0.0));
        }
    }

    #[test]
    fn empty_inline_controls_require_proven_display_and_keep_textarea_content() {
        let mut unknown = empty_control("input", "border-box");
        unknown.style[0] = declaration(
            sm::StyleProperty::Display,
            sm::StyleValue::Unresolved {
                reason: "runtime class".to_owned(),
                text: "var(--display)".to_owned(),
                refinement: None,
            },
        );
        let textarea = element("populated", "textarea", vec![text("value", "Memo")]);
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![sm::Node::Element(unknown), sm::Node::Element(textarea)],
        ));
        let control = box_by_id(&tree, "control");
        assert_eq!((control.width, control.height), (0.0, 0.0), "{control:?}");
        assert!(
            control
                .unresolved
                .iter()
                .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN))
        );
        let populated = box_by_id(&tree, "populated");
        assert!(
            populated.width > 0.0 && populated.height > 0.0,
            "{populated:?}"
        );
        let root = box_by_id(&tree, "root");
        assert!(
            root.text_lines
                .iter()
                .any(|line| line.text == "Memo" && line.node_id.as_deref() == Some("value")),
            "{root:?}"
        );
    }

    #[test]
    fn inline_closed_select_is_atomic_and_hides_option_text() {
        let mut select = select_fixture("language-select");
        select
            .style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let mut root = element(
            "root",
            "div",
            vec![
                text("before", "before "),
                sm::Node::Element(select),
                text("after", " after"),
            ],
        );
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(root);
        let select_box = box_by_id(&tree, "language-select");
        assert!(select_box.children.is_empty(), "{select_box:?}");
        assert!(select_box.width > 60.0, "{select_box:?}");
        let root_box = box_by_id(&tree, "root");
        let painted = root_box
            .text_lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<String>();
        assert!(!painted.contains('\u{feff}'), "{painted:?}");
        assert!(!painted.contains("Long language"), "{painted:?}");
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        assert!(
            !boxes
                .iter()
                .any(|node| node.tag.as_deref() == Some("option"))
        );
    }

    #[test]
    fn normal_white_space_collapses_markup_formatting() {
        assert_eq!(
            collapse_white_space("\n            2D Screen Map\n          ", "normal"),
            "2D Screen Map"
        );
        assert_eq!(collapse_white_space("a  b\n c", "normal"), "a b c");
        assert_eq!(collapse_white_space("a  b\n c", "pre"), "a  b\n c");
    }

    #[test]
    fn inline_space_inside_an_inline_element_contributes_to_its_bounds() {
        let tokens = vec![
            token(Some(1), 10.0, false),
            token(Some(0), 4.0, true),
            token(Some(0), 5.0, false),
            token(Some(0), 4.0, true),
            token(Some(2), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 3, 200.0, 12.0, None, false, &[]);
        let (x, _, right, _) = bounds[0].expect("separator bounds");
        assert_eq!(right - x, 13.0);
    }

    #[test]
    fn inline_leaf_measurement_preserves_boundary_spaces() {
        assert_eq!(collapse_leaf_white_space(" · ", "normal", true), " · ");
        assert_eq!(
            collapse_leaf_white_space("  a  b  ", "normal", true),
            " a b "
        );
        assert_eq!(collapse_leaf_white_space(" · ", "normal", false), "·");
        assert_eq!(collapse_leaf_white_space("\n  a  \n", "normal", true), "a");
    }

    #[test]
    fn fit_content_uses_the_available_width_and_reflows_auto_column_height() {
        use sm::StyleProperty as P;
        let column = |id: &str, child: sm::Element| {
            let mut node = displayed(element(id, "div", vec![sm::Node::Element(child)]), "flex");
            node.style.extend([
                declaration(P::Direction, keyword("column")),
                declaration(P::BoxSizing, keyword("border-box")),
                declaration(P::MinWidth, px(0.0)),
            ]);
            node
        };
        for (width, label) in [
            (120.0, "longer words for wrapping in a box"),
            (
                180.0,
                "a compact text sample that fills the parent over two lines",
            ),
        ] {
            let mut leaf = element("label", "div", vec![text("copy", label)]);
            leaf.style.extend([
                declaration(P::BoxSizing, keyword("border-box")),
                declaration(P::Width, keyword("fit")),
                declaration(P::MaxWidth, length(100., sm::LengthUnit::Percent)),
                declaration(P::FontSize, px(10.)),
                declaration(P::LineHeight, px(14.)),
            ]);
            let mut bubble = column("bubble", leaf);
            bubble.style.extend([
                declaration(P::Width, keyword("fit")),
                declaration(P::MaxWidth, length(70., sm::LengthUnit::Percent)),
                declaration(P::AlignSelf, keyword("end")),
            ]);
            let mut outer = column("outer", column("row", bubble));
            outer.style.extend([
                declaration(P::Width, px(width)),
                declaration(P::AlignItems, keyword("end")),
            ]);
            let tree = layout_test_tree(outer);
            let row = box_by_id(&tree, "row");
            let bubble = box_by_id(&tree, "bubble");
            let label = box_by_id(&tree, "label");
            assert!(
                (label.width - width * 0.7).abs() < 0.01,
                "{} {}",
                label.width,
                width
            );
            assert!(label.height >= 28.);
            assert_eq!(bubble.height, label.height);
            assert_eq!(row.height, bubble.height);
            assert_eq!(tree.root.height, row.height);
        }
    }

    #[test]
    fn intrinsic_size_keywords_measure_content_widths() {
        use sm::StyleProperty as P;
        // CSS Sizing 3 §4.1: max-content takes the preferred width without any
        // soft wrapping, min-content takes the smallest width that avoids
        // overflow with every soft wrap opportunity taken. A long spaced text
        // must therefore be wider and single-line under max-content, narrower
        // and multi-line under min-content.
        let mut widths = Vec::new();
        for size_keyword in ["max-content", "min-content"] {
            let mut leaf = element(
                "label",
                "div",
                vec![text("copy", "several separated words in one text run")],
            );
            leaf.style.extend([
                declaration(P::BoxSizing, keyword("border-box")),
                declaration(P::Width, keyword(size_keyword)),
                declaration(P::FontSize, px(10.)),
                declaration(P::LineHeight, px(14.)),
            ]);
            let mut outer = element("outer", "div", vec![sm::Node::Element(leaf)]);
            outer.style.extend([
                declaration(P::Display, keyword("flex")),
                declaration(P::Width, px(400.0)),
            ]);
            let tree = layout_test_tree(outer);
            let label = box_by_id(&tree, "label");
            widths.push((size_keyword, label.width, label.height));
        }
        let [(_, max_width, max_height), (_, min_width, min_height)] = widths[..] else {
            panic!("missing measurements")
        };
        assert!(
            max_width > min_width,
            "max-content {max_width} must exceed min-content {min_width}"
        );
        assert!(
            max_height <= 14.5,
            "max-content text stays on one line, got height {max_height}"
        );
        assert!(
            min_height > max_height,
            "min-content wraps into more lines: min {min_height} max {max_height}"
        );
    }

    #[test]
    fn non_breaking_spaces_survive_collapse_and_pretty_respects_hard_breaks() {
        for space in ['\u{00a0}', '\u{202f}', '\u{2007}'] {
            assert!(!wrapping_space(space));
            for mode in ["normal", "pre-line"] {
                assert_eq!(
                    collapse_white_space(&format!("  A{space}{space}B{space}  "), mode),
                    format!("A{space}{space}B{space}")
                );
            }
        }
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 0.0, false),
            token(None, 20.0, false),
        ];
        tokens[5].hard_break = true;
        for t in &mut tokens {
            t.pretty = true;
        }
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(
            lines.iter().map(|l| l.width).collect::<Vec<_>>(),
            vec![66.0, 20.0]
        );
    }

    #[test]
    fn pretty_wrap_moves_whole_words_and_preserves_their_measured_runs() {
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(Some(0), 20.0, false),
            token(None, 6.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.pretty = true;
        }
        tokens[4].segments[0].node_id = Some("word".to_owned());
        tokens[4].segments[0].layout_ascent = 20.0;
        tokens[4].line_height = 22.0;
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (43.0, 46.0));
        assert_eq!(
            (lines[0].line_height, lines[1].y, lines[1].line_height),
            (12.0, 12.0, 22.0)
        );
        assert_eq!(
            lines[1]
                .entries
                .iter()
                .filter_map(|e| e.token)
                .collect::<Vec<_>>(),
            vec![4, 5, 6]
        );
        let fragments = inline_text_fragments(&tokens, 70.0, 12.0, None, false, &[]);
        let word = fragments
            .iter()
            .find(|f| f.node_id.as_deref() == Some("word"))
            .expect("word");
        assert_eq!((word.line, word.x, word.y), (1, 0.0, 12.0));
        assert_eq!(
            measure_inline_tokens(&tokens, Some(70.0), false, false, 12.0, &[]),
            (46.0, 34.0)
        );
        assert_eq!(
            layout_inline_tokens(&tokens, Some(70.0), true, 12.0, &[]).len(),
            1
        );

        // The removed line break restores the actual separating space.
        // A wider space can make the candidate overflow.
        tokens[5].width = 32.0;
        let unchanged = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!((unchanged[0].width, unchanged[1].width), (66.0, 20.0));
    }

    #[test]
    fn balance_wrap_equalizes_lines_without_changing_their_count() {
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.balance = true;
        }
        // Greedy wrapping at 70px leaves 66/20; balancing narrows the measure
        // until both lines carry two words each.
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (43.0, 43.0));
        assert_eq!(
            measure_inline_tokens(&tokens, Some(70.0), false, false, 12.0, &[]),
            (43.0, 24.0)
        );
    }

    #[test]
    fn balance_wrap_keeps_greedy_lines_when_a_word_cannot_move() {
        let mut tokens = vec![
            token(None, 60.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.balance = true;
        }
        // The first word alone nearly fills the line; no narrower measure keeps
        // two words together, so the greedy 60/20 split is the balanced result.
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (60.0, 20.0));
    }

    #[test]
    fn line_break_strategy_balance_rewraps_direct_text_end_to_end() {
        let mut root = sized_text_root("root", "aaaa bbbb cccc dddd", 75.0);
        root.style.push(declaration(
            sm::StyleProperty::LineBreakStrategy,
            keyword("balance"),
        ));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["aaaa bbbb", "cccc dddd"]
        );
    }

    #[test]
    fn line_break_strategy_greedy_keeps_first_fit_lines() {
        let mut root = sized_text_root("root", "aaaa bbbb cccc dddd", 75.0);
        root.style.push(declaration(
            sm::StyleProperty::LineBreakStrategy,
            keyword("greedy"),
        ));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["aaaa bbbb cccc", "dddd"]
        );
    }

    fn native_text_control(id: &str, tag: &str, display: &str) -> sm::Element {
        let mut control = element(id, tag, vec![]);
        control.style.extend([
            declaration(sm::StyleProperty::Display, keyword(display)),
            declaration(sm::StyleProperty::Appearance, keyword("auto")),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
        ]);
        control
    }

    fn string_prop(control: &mut sm::Element, name: &str, value: &str) {
        control.props.insert(
            name.to_owned(),
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            },
        );
    }

    #[test]
    fn form_control_intrinsic_size_is_per_axis() {
        let mut input = native_text_control("input", "input", "block");
        string_prop(&mut input, "rows", "4");
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", "4");
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        for control in [&input, &area] {
            let style = compute_style(&control.style, &inherited, env);
            let size = form_control_intrinsic_size(control, &style, env, &mut measurer);
            assert_eq!(
                size.width,
                Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned())
            );
            let expected = if control.tag == "input" { 12.0 } else { 48.0 };
            assert_eq!(size.height, Ok(expected), "{}", control.tag);
        }
    }

    #[test]
    fn textarea_rows_follow_html_nonnegative_integer_parsing() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        for (raw, expected) in [
            ("  +3 trailing", 36.0),
            ("0", 24.0),
            ("-2", 24.0),
            ("abc", 24.0),
        ] {
            let mut area = native_text_control("area", "textarea", "block");
            string_prop(&mut area, "rows", raw);
            let style = compute_style(&area.style, &inherited, env);
            let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
            assert_eq!(size.height, Ok(expected), "{raw}");
        }
    }

    #[test]
    fn unproven_line_height_stays_on_the_height_axis() {
        let input = native_text_control("input", "input", "block");
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let mut style = compute_style(&input.style, &inherited, env);
        style.unresolved_values.insert(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Keyword {
                value: "var(--line-height)".to_owned(),
            },
        );
        let size = form_control_intrinsic_size(&input, &style, env, &mut measurer);
        assert_eq!(
            size.width,
            Err(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN.to_owned())
        );
        assert_eq!(
            size.height,
            Err("line-height is not a proven length".to_owned())
        );
    }

    #[test]
    fn overflowing_textarea_rows_stay_unknown() {
        // A hundreds-of-digits rows count is a syntactically valid integer, but it lies
        // beyond exact finite representation. Rounding it into f64 would silently invent
        // geometry, so the count is unproven and the rows-derived height stays unknown.
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", &"9".repeat(400));
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let style = compute_style(&area.style, &inherited, env);
        let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows count is not proven".to_owned())
        );

        // An exactly representable rows count is proven, but the rows-times-line-height
        // product can still overflow f64. That geometry must stay unknown rather than
        // escaping as an infinite height.
        let mut huge = native_text_control("huge", "textarea", "block");
        string_prop(&mut huge, "rows", "9007199254740991");
        huge.style
            .push(declaration(sm::StyleProperty::LineHeight, px(1e294)));
        let style = compute_style(&huge.style, &inherited, env);
        let size = form_control_intrinsic_size(&huge, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows height is not finite".to_owned())
        );
    }

    #[test]
    fn dynamic_textarea_rows_do_not_fall_back_to_the_default() {
        let mut area = native_text_control("area", "textarea", "block");
        area.props
            .insert("rows".to_owned(), sm::Expr::ViewportWidth);
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let inherited = ComputedStyle::default();
        let mut measurer = DeterministicTextMeasurer::default();
        let style = compute_style(&area.style, &inherited, env);
        let size = form_control_intrinsic_size(&area, &style, env, &mut measurer);
        assert_eq!(
            size.height,
            Err("textarea rows count is not proven".to_owned())
        );
    }

    #[test]
    fn native_control_height_is_intrinsic_while_width_stays_unproven() {
        let mut input = native_text_control("input", "input", "block");
        input.style.extend([
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ]);
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", "2");
        area.style.extend([
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ]);
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![sm::Node::Element(input), sm::Node::Element(area)],
        ));
        for (id, height) in [("input", 30.0), ("area", 42.0)] {
            let node = box_by_id(&tree, id);
            assert!(
                (node.height - height).abs() < 0.01,
                "{id}: {} != {height}: {node:?}",
                node.height
            );
            assert!(
                node.unresolved.iter().any(|reason| reason
                    == &format!(
                        "{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}"
                    )),
                "{id}: {node:?}"
            );
            assert!(
                !node
                    .unresolved
                    .iter()
                    .any(|reason| reason.contains("height:")),
                "{id}: {node:?}"
            );
        }
    }

    #[test]
    fn native_control_height_adds_extras_for_border_box_too() {
        let mut area = native_text_control("area", "textarea", "block");
        string_prop(&mut area, "rows", "2");
        area.style.extend([
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(area)]));
        let node = box_by_id(&tree, "area");
        assert!((node.height - 42.0).abs() < 0.01, "{node:?}");
        assert!(
            node.unresolved.iter().any(|reason| reason
                == &format!(
                    "{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}"
                )),
            "{node:?}"
        );
    }

    #[test]
    fn native_inline_control_height_is_intrinsic_while_width_stays_unproven() {
        let mut area = native_text_control("area", "textarea", "inline-block");
        string_prop(&mut area, "rows", "4");
        area.style.extend([
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ]);
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![text("before", "A"), sm::Node::Element(area)],
        ));
        let node = box_by_id(&tree, "area");
        assert!((node.height - 66.0).abs() < 0.01, "{node:?}");
        assert!(
            node.unresolved.iter().any(|reason| reason
                == &format!(
                    "{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}"
                )),
            "{node:?}"
        );
    }

    #[test]
    fn definite_control_axes_do_not_inherit_the_other_axis_unknown() {
        let mut exact = native_text_control("exact", "textarea", "block");
        exact.style.extend([
            declaration(sm::StyleProperty::Width, px(50.0)),
            declaration(sm::StyleProperty::Height, px(22.0)),
        ]);
        let mut wide = native_text_control("wide", "textarea", "block");
        wide.style
            .push(declaration(sm::StyleProperty::Width, px(50.0)));
        let mut tall = native_text_control("tall", "textarea", "block");
        tall.style
            .push(declaration(sm::StyleProperty::Height, px(22.0)));
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                sm::Node::Element(exact),
                sm::Node::Element(wide),
                sm::Node::Element(tall),
            ],
        ));
        let exact = box_by_id(&tree, "exact");
        assert_eq!((exact.width, exact.height), (50.0, 22.0), "{exact:?}");
        assert!(exact.unresolved.is_empty(), "{exact:?}");
        let wide = box_by_id(&tree, "wide");
        assert_eq!(wide.width, 50.0, "{wide:?}");
        assert!((wide.height - 24.0).abs() < 0.01, "{wide:?}");
        assert!(
            !wide
                .unresolved
                .iter()
                .any(|reason| reason.contains(CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN)),
            "{wide:?}"
        );
        let tall = box_by_id(&tree, "tall");
        assert_eq!(tall.height, 22.0, "{tall:?}");
        assert!(
            tall.unresolved.iter().any(|reason| reason
                == &format!(
                    "{REPLACED_SIZE_UNKNOWN}: width: {CONTROL_AVERAGE_CHAR_WIDTH_UNPROVEN}"
                )),
            "{tall:?}"
        );
        assert!(
            !tall
                .unresolved
                .iter()
                .any(|reason| reason.contains("height:")),
            "{tall:?}"
        );
    }

    #[test]
    fn field_sizing_content_sizes_input_to_its_value_text() {
        let mut input = element("control", "input", Vec::new());
        input.props.insert(
            "value".to_owned(),
            sm::Expr::Literal {
                value: serde_json::Value::String("hello".to_owned()),
            },
        );
        input.style.extend([
            declaration(sm::StyleProperty::Appearance, keyword("auto")),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(14.0)),
            declaration(sm::StyleProperty::FieldSizing, keyword("content")),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(input)]));
        let node = box_by_id(&tree, "control");
        // Deterministic measurer: 5 ASCII glyphs at 0.52em each.
        assert!((node.width - 26.0).abs() < 0.01, "{node:?}");
        assert!((node.height - 14.0).abs() < 0.01, "{node:?}");
        assert!(node.unresolved.is_empty(), "{node:?}");
    }

    #[test]
    fn field_sizing_content_sizes_textarea_to_its_text() {
        let mut control = element("control", "textarea", vec![text("value", "hello world")]);
        control.style.extend([
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(14.0)),
            declaration(sm::StyleProperty::FieldSizing, keyword("content")),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
        let node = box_by_id(&tree, "control");
        // Eleven glyphs at 0.52em with a collapsed 0.28em separating space.
        assert!((node.width - 54.8).abs() < 0.01, "{node:?}");
        assert!((node.height - 14.0).abs() < 0.01, "{node:?}");
        assert!(node.unresolved.is_empty(), "{node:?}");
    }

    #[test]
    fn field_sizing_content_measures_hard_lines_of_a_block_textarea() {
        let mut control = element("control", "textarea", vec![text("value", "hello\nworld")]);
        control.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(14.0)),
            declaration(sm::StyleProperty::WhiteSpace, keyword("pre-line")),
            declaration(sm::StyleProperty::FieldSizing, keyword("content")),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
        let node = box_by_id(&tree, "control");
        // A block-level control still stretches in width; its height is the two
        // measured hard lines rather than the fixed rows of the UA control.
        assert!((node.height - 28.0).abs() < 0.01, "{node:?}");
        assert!(node.unresolved.is_empty(), "{node:?}");
    }

    #[test]
    fn field_sizing_fixed_and_empty_content_keep_the_unknown_size_path() {
        for sizing in ["fixed", "content"] {
            let mut control = element("control", "textarea", Vec::new());
            control.style.extend([
                declaration(sm::StyleProperty::FontSize, px(10.0)),
                declaration(sm::StyleProperty::FieldSizing, keyword(sizing)),
            ]);
            let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(control)]));
            let node = box_by_id(&tree, "control");
            assert_eq!((node.width, node.height), (0.0, 0.0), "{node:?}");
            assert!(
                node.unresolved
                    .iter()
                    .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
                "{sizing} {node:?}"
            );
        }
    }

    #[test]
    fn input_without_field_sizing_stays_on_the_unknown_size_path() {
        let mut input = element("control", "input", Vec::new());
        input.props.insert(
            "value".to_owned(),
            sm::Expr::Literal {
                value: serde_json::Value::String("hello".to_owned()),
            },
        );
        input
            .style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(input)]));
        let node = box_by_id(&tree, "control");
        assert_eq!((node.width, node.height), (0.0, 0.0), "{node:?}");
        assert!(
            node.unresolved
                .iter()
                .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
            "{node:?}"
        );
    }

    #[test]
    fn mixed_inline_tokens_wrap_at_soft_spaces() {
        let tokens = vec![
            token(None, 30.0, false),
            token(None, 5.0, true),
            token(Some(0), 30.0, false),
        ];
        let (width, height) = measure_inline_tokens(&tokens, Some(35.0), false, false, 12.0, &[]);
        assert_eq!(width, 30.0);
        assert_eq!(height, 24.0);
    }

    fn sized_text_root(id: &str, value: &str, width: f64) -> sm::Element {
        let mut root = element(id, "div", vec![text("copy", value)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(width)));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        root
    }

    #[test]
    fn text_transform_uppercase_changes_measured_and_rendered_text() {
        let mut root = sized_text_root("root", "aa bb", 100.0);
        root.style.push(declaration(
            sm::StyleProperty::TextTransform,
            keyword("uppercase"),
        ));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "AA BB");
    }

    #[test]
    fn text_line_fragments_wrap_at_soft_spaces() {
        let tree = layout_test_tree(sized_text_root("root", "aa bb cc", 20.0));
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["aa", "bb", "cc"]
        );
        assert_eq!(
            lines.iter().map(|line| line.line).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn text_line_fragments_apply_center_alignment() {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style
            .push(declaration(sm::StyleProperty::TextAlign, keyword("center")));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 1);
        assert!((lines[0].x - 44.8).abs() < 0.01, "{:?}", lines[0]);
    }

    #[test]
    fn text_line_fragments_use_flex_item_alignment_for_direct_text() {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style.push(declaration(
            sm::StyleProperty::Display,
            keyword("inline-flex"),
        ));
        root.style.push(declaration(
            sm::StyleProperty::JustifyContent,
            keyword("center"),
        ));
        root.style.push(declaration(
            sm::StyleProperty::AlignItems,
            keyword("center"),
        ));
        root.style
            .push(declaration(sm::StyleProperty::Height, px(40.0)));
        root.style
            .push(declaration(sm::StyleProperty::LineHeight, px(20.0)));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 1);
        assert!((lines[0].x - 44.8).abs() < 0.01, "{:?}", lines[0]);
        assert!((lines[0].y - 10.0).abs() < 0.01, "{:?}", lines[0]);
    }

    #[test]
    fn text_line_fragments_apply_right_alignment() {
        let mut root = sized_text_root("root", "aa", 100.0);
        root.style
            .push(declaration(sm::StyleProperty::TextAlign, keyword("right")));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 1);
        assert!((lines[0].x - 89.6).abs() < 0.01, "{:?}", lines[0]);
    }

    #[test]
    fn webkit_text_align_values_align_inline_content_as_physical_alignments() {
        for (value, expected_x) in [
            ("-webkit-left", 0.0),
            ("-webkit-center", 44.8),
            ("-webkit-right", 89.6),
        ] {
            let mut root = sized_text_root("root", "aa", 100.0);
            root.style
                .push(declaration(sm::StyleProperty::TextAlign, keyword(value)));
            let tree = layout_test_tree(root);
            let lines = &box_by_id(&tree, "root").text_lines;
            assert_eq!(lines.len(), 1);
            assert!(
                (lines[0].x - expected_x).abs() < 0.01,
                "{value} line x: {:?}",
                lines[0]
            );
        }
    }

    #[test]
    fn webkit_center_aligns_an_overconstrained_block_child() {
        let mut child = element("child", "div", Vec::new());
        child
            .style
            .push(declaration(sm::StyleProperty::Width, px(200.0)));
        child
            .style
            .push(declaration(sm::StyleProperty::Height, px(20.0)));
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(500.0)));
        root.style.push(declaration(
            sm::StyleProperty::TextAlign,
            keyword("-webkit-center"),
        ));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "child");
        assert!((child.x - 150.0).abs() < 0.01, "{child:?}");
    }

    #[test]
    fn webkit_right_aligns_an_overconstrained_block_child() {
        let mut child = element("child", "div", Vec::new());
        child
            .style
            .push(declaration(sm::StyleProperty::Width, px(200.0)));
        child
            .style
            .push(declaration(sm::StyleProperty::Height, px(20.0)));
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(500.0)));
        root.style.push(declaration(
            sm::StyleProperty::TextAlign,
            keyword("-webkit-right"),
        ));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "child");
        assert!((child.x - 300.0).abs() < 0.01, "{child:?}");
    }

    #[test]
    fn the_innermost_webkit_alignment_wins_for_nested_blocks() {
        let mut grandchild = element("grandchild", "div", Vec::new());
        grandchild
            .style
            .push(declaration(sm::StyleProperty::Width, px(200.0)));
        grandchild
            .style
            .push(declaration(sm::StyleProperty::Height, px(20.0)));
        let mut inner = element("inner", "div", vec![sm::Node::Element(grandchild)]);
        inner
            .style
            .push(declaration(sm::StyleProperty::Width, px(400.0)));
        inner.style.push(declaration(
            sm::StyleProperty::TextAlign,
            keyword("-webkit-right"),
        ));
        let mut outer = element("outer", "div", vec![sm::Node::Element(inner)]);
        outer
            .style
            .push(declaration(sm::StyleProperty::Width, px(500.0)));
        outer.style.push(declaration(
            sm::StyleProperty::TextAlign,
            keyword("-webkit-center"),
        ));
        let tree = layout_test_tree(outer);
        let inner = box_by_id(&tree, "inner");
        let grandchild = box_by_id(&tree, "grandchild");
        assert!((inner.x - 50.0).abs() < 0.01, "{inner:?}");
        assert!((grandchild.x - 250.0).abs() < 0.01, "{grandchild:?}");
    }

    #[test]
    fn webkit_alignment_does_not_realign_a_child_with_an_auto_end_margin() {
        let mut child = element("child", "div", Vec::new());
        child
            .style
            .push(declaration(sm::StyleProperty::Width, px(200.0)));
        child
            .style
            .push(declaration(sm::StyleProperty::Height, px(20.0)));
        child
            .style
            .push(declaration(sm::StyleProperty::MarginEnd, keyword("auto")));
        let mut root = element("root", "div", vec![sm::Node::Element(child)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(500.0)));
        root.style.push(declaration(
            sm::StyleProperty::TextAlign,
            keyword("-webkit-center"),
        ));
        let tree = layout_test_tree(root);
        let child = box_by_id(&tree, "child");
        assert!((child.x - 0.0).abs() < 0.01, "{child:?}");
    }

    #[test]
    fn inherited_word_break_uses_the_remaining_line_width() {
        let layout = |width, white_space, reset| {
            let mut root = sized_text_root("root", "ab ", width);
            let mut child = element("child", "span", vec![text("label", "cdefg")]);
            root.style.push(declaration(
                sm::StyleProperty::WhiteSpace,
                keyword(white_space),
            ));
            root.style.push(declaration(
                sm::StyleProperty::WordBreak,
                keyword("break-all"),
            ));
            if reset {
                child
                    .style
                    .push(declaration(sm::StyleProperty::WordBreak, keyword("normal")));
            }
            root.children.push(sm::Node::Element(child));
            let tree = layout_test_tree(root);
            let lines = &box_by_id(&tree, "root").text_lines;
            let mut output = Vec::<String>::new();
            for fragment in lines {
                if output.len() <= fragment.line {
                    output.push(String::new());
                }
                output.last_mut().expect("line").push_str(&fragment.text);
            }
            output
        };
        // The whole word fits an empty line. Only break-all fills the first line.
        assert_eq!(layout(30.0, "pre-wrap", false), ["ab cde", "fg"]);
        assert_eq!(layout(60.0, "pre-wrap", false), ["ab cdefg"]);
        assert_eq!(layout(30.0, "pre-wrap", true), ["ab ", "cdefg"]);
        for mode in ["nowrap", "pre"] {
            assert_eq!(layout(30.0, mode, false), ["ab cdefg"]);
        }
    }

    #[test]
    fn break_word_preserves_long_identifiers_in_narrow_lines() {
        let label = "Ab9_".repeat(4096);
        let mut root = sized_text_root("root", &label, 21.0);
        root.style.push(declaration(
            sm::StyleProperty::OverflowWrap,
            keyword("break-word"),
        ));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 4096);
        assert!(
            lines
                .iter()
                .enumerate()
                .all(|(index, line)| line.line == index
                    && line.text == "Ab9_"
                    && line.width <= 21.0
                    && line.node_id.as_deref() == Some("copy"))
        );
    }

    #[test]
    fn word_break_on_plain_text_is_not_emergency_wrapping() {
        let layout = |property, value| {
            let mut root = sized_text_root("root", "ab cdefg", 30.0);
            root.style.push(declaration(property, keyword(value)));
            let tree = layout_test_tree(root);
            box_by_id(&tree, "root")
                .text_lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            layout(sm::StyleProperty::WordBreak, "break-all"),
            ["ab cde", "fg"]
        );
        assert_eq!(
            layout(sm::StyleProperty::OverflowWrap, "break-word"),
            ["ab", "cdefg"]
        );
    }

    #[test]
    fn deprecated_word_break_break_word_wraps_like_overflow_wrap_anywhere() {
        let lines = |property, value, width| {
            let mut root = sized_text_root("root", "ab cdefghij", width);
            root.style.push(declaration(property, keyword(value)));
            root.style.push(declaration(
                sm::StyleProperty::OverflowWrap,
                keyword("normal"),
            ));
            let tree = layout_test_tree(root);
            box_by_id(&tree, "root")
                .text_lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>()
        };
        for width in [12.0, 30.0, 45.0] {
            let mut anywhere = sized_text_root("root", "ab cdefghij", width);
            anywhere.style.push(declaration(
                sm::StyleProperty::OverflowWrap,
                keyword("anywhere"),
            ));
            let tree = layout_test_tree(anywhere);
            let expected = box_by_id(&tree, "root")
                .text_lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>();
            assert_eq!(
                lines(sm::StyleProperty::WordBreak, "break-word", width),
                expected
            );
        }
        // An explicit `overflow-wrap: normal` alone keeps the long word whole.
        assert_eq!(
            lines(sm::StyleProperty::WordBreak, "normal", 30.0),
            ["ab", "cdefghij"]
        );
        assert_ne!(
            lines(sm::StyleProperty::WordBreak, "break-word", 30.0),
            ["ab", "cdefghij"]
        );
    }

    #[test]
    fn anywhere_has_its_own_minimum_but_uses_emergency_line_breaks() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let mut style = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let label = "abcdefghij";
        for rule in ["normal", "break-word", "anywhere"] {
            style
                .values
                .insert(sm::StyleProperty::OverflowWrap, keyword(rule));
            let (_, tokens) = inline_content_for(&[text("id", label)], &style, env, &mut measurer);
            let measure =
                |limit, min, nowrap| measure_inline_tokens(&tokens, limit, min, nowrap, 12.0, &[]);
            let (max, height) = measure(None, false, false);
            let (min, _) = measure(None, true, false);
            assert_eq!(measure(None, true, true).0, max);
            assert_eq!(measure(Some(max / 2.0), false, true).0, max);
            if rule == "anywhere" {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            } else {
                assert_eq!(min, max);
            }
            let (_, narrow) = measure(Some(max / 2.0), false, false);
            assert_eq!(narrow > height, rule != "normal");
        }
    }

    #[test]
    fn word_break_reduces_min_content_without_losing_long_identifiers() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let label = "Ab9".repeat(128);
        let mut measurer = DeterministicTextMeasurer::default();
        let mut inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        for rule in ["normal", "break-all"] {
            inherited
                .values
                .insert(sm::StyleProperty::WordBreak, keyword(rule));
            let (_, tokens) =
                inline_content_for(&[text("id", &label)], &inherited, env, &mut measurer);
            let (min, _) = measure_inline_tokens(&tokens, None, true, false, 12.0, &[]);
            let (max, _) = measure_inline_tokens(&tokens, None, false, false, 12.0, &[]);
            assert!(max > env.width);
            if rule == "normal" {
                assert_eq!(min, max);
            } else {
                assert!((min * label.len() as f64 - max).abs() < 0.01);
            }
            let output: String = tokens
                .iter()
                .flat_map(|token| &token.segments)
                .map(|segment| segment.text.as_str())
                .collect();
            assert_eq!(output, label);
        }
    }

    #[test]
    fn word_break_keeps_korean_text_and_marks_only_break_all_as_uncertain() {
        let label = "가입하기";
        for rule in ["normal", "break-all"] {
            let mut root = sized_text_root("root", label, 12.0);
            root.style
                .push(declaration(sm::StyleProperty::WordBreak, keyword(rule)));
            let tree = layout_test_tree(root);
            let node = box_by_id(&tree, "root");
            let output: String = node
                .text_lines
                .iter()
                .map(|line| line.text.as_str())
                .collect();
            assert_eq!(output, label);
            assert_eq!(
                node.unresolved
                    .iter()
                    .any(|reason| reason.starts_with("wordBreak:")),
                rule == "break-all"
            );
        }
    }

    #[test]
    fn word_break_does_not_guess_non_ascii_boundaries() {
        let mut root = sized_text_root("root", "aébc", 12.0);
        root.style.push(declaration(
            sm::StyleProperty::WordBreak,
            keyword("break-all"),
        ));
        let tree = layout_test_tree(root);
        let node = box_by_id(&tree, "root");
        assert!(
            node.unresolved
                .iter()
                .any(|reason| reason.starts_with("wordBreak:"))
        );
        assert_eq!(node.text_lines[0].text, "aéb");
    }

    fn tab_root(value: &str, mode: &str, tab: sm::StyleValue) -> sm::Element {
        use sm::StyleProperty as P;
        let mut root = sized_text_root("root", value, 200.0);
        root.style.extend([
            declaration(P::WhiteSpace, keyword(mode)),
            declaration(P::FontFamily, keyword("monospace")),
            declaration(P::TabSize, tab),
        ]);
        root
    }

    #[test]
    fn preserved_tabs_share_the_line_origin_across_spans_and_reset_after_breaks() {
        let mut root = tab_root("", "pre", sm::StyleValue::Number { value: 4.0 });
        root.children = vec![
            text("first", "ab"),
            sm::Node::Element(element("marker", "span", vec![text("tab", "\t")])),
            text("last", "x\n\tx"),
        ];
        let tree = layout_test_tree(root);
        let runs = &tree.root.text_lines;
        assert_eq!(runs.len(), 4, "{runs:?}");
        assert_eq!(runs[1].text, "\t");
        assert!((runs[1].width - 10.4).abs() < 0.01, "{runs:?}");
        assert!((runs[2].x - 20.8).abs() < 0.01, "{runs:?}");
        assert!((runs[3].width - 26.0).abs() < 0.01, "{runs:?}");
        assert_eq!(runs[3].line, 1);
        let marker = box_by_id(&tree, "marker");
        assert!((marker.width - 10.4).abs() < 0.01, "{marker:?}");
    }

    #[test]
    fn preserved_tabs_use_spaces_lengths_and_the_half_ch_threshold() {
        let width = |content, mode, tab, size| {
            let mut root = tab_root(content, mode, tab);
            root.style[1] = declaration(sm::StyleProperty::FontSize, px(size));
            layout_test_tree(root).root.text_lines[0].width
        };
        for size in [10., 20.] {
            let number = || sm::StyleValue::Number { value: 4.0 };
            let tab = width("a\t\tb", "pre", number(), size);
            let spaces = width("a       b", "pre", number(), size);
            assert!((tab - spaces).abs() < 0.01, "{tab} vs {spaces}");
            assert_eq!(
                width("a\tb", "normal", number(), size),
                width("a b", "normal", number(), size)
            );
            assert_eq!(
                width("a\tb", "pre", px(0.), size),
                width("ab", "pre", number(), size)
            );
        }
        // The first stop at 6px is less than 0.5ch past a 5.2px glyph.
        assert!((width("a\tb", "pre", px(6.), 10.) - 17.2).abs() < 0.01);
    }

    #[test]
    fn preserved_tabs_recompute_after_soft_wrap_and_constrain_flex_min_content() {
        use sm::StyleProperty as P;
        let mut wrapped = tab_root("aa b\tc", "pre-wrap", px(12.));
        wrapped.style[0] = declaration(P::Width, px(18.));
        let tree = layout_test_tree(wrapped);
        let lines = &tree.root.text_lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1].text, "b\tc");
        assert!((lines[1].width - 17.2).abs() < 0.01, "{lines:?}");
        let mut hanging = tab_root("a b\tc", "pre-wrap", px(12.));
        hanging.style[0] = declaration(P::Width, px(18.));
        let tree = layout_test_tree(hanging);
        let lines = &tree.root.text_lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0].text, "a b\t");
        assert_eq!(lines[1].text, "c");
        assert!((lines[0].width - 24.0).abs() < 0.01);
        let mut child = tab_root("a\tz", "pre", px(32.));
        child.style.remove(0);
        let mut flex = element("flex", "div", vec![sm::Node::Element(child)]);
        flex.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Width, px(15.)),
        ]);
        let tree = layout_test_tree(flex);
        let child = box_by_id(&tree, "root");
        assert!((child.width - 37.2).abs() < 0.01, "{child:?}");
    }

    #[test]
    fn tab_columns_use_the_supplied_space_advance_and_restart_at_each_line() {
        use sm::StyleProperty as P;
        struct Advances;
        impl TextMeasurer for Advances {
            fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
                assert!(!text.contains('\t'), "a tab is not a font glyph");
                let width = text
                    .chars()
                    .map(|c| match c {
                        ' ' => 3.,
                        '0' => 8.,
                        _ => 5.,
                    })
                    .sum();
                TextMeasure {
                    width,
                    height: 10.,
                    ascent: 8.,
                }
            }
        }
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut inherited = ComputedStyle::default();
        inherited.values.insert(P::WhiteSpace, keyword("pre"));
        let cell = element("cell", "td", vec![text("data", "aa\tx\n\tx")]);
        // Without an author value the initial interval is eight space advances.
        let columns = measure_table_cell_column(&cell, &inherited, env, &mut Advances);
        assert_eq!((columns.min_content, columns.max_content), (29., 29.));
        inherited
            .values
            .insert(P::TabSize, sm::StyleValue::Number { value: 4. });
        // After two glyphs the next stop is only 2px away (< 0.5ch).
        let (_, tokens) = inline_content_for(&cell.children, &inherited, env, &mut Advances);
        let lines = layout_inline_tokens(&tokens, None, true, 10., &[]);
        assert_eq!(
            lines.iter().map(|line| line.width).collect::<Vec<_>>(),
            [29., 17.]
        );
    }

    #[test]
    fn text_line_fragments_preserve_pre_lines_and_nowrap_stays_one_line() {
        let mut pre = sized_text_root("pre-root", "a\nb", 30.0);
        pre.style
            .push(declaration(sm::StyleProperty::WhiteSpace, keyword("pre")));
        let tree = layout_test_tree(pre);
        let pre_lines = &box_by_id(&tree, "pre-root").text_lines;
        assert_eq!(
            pre_lines
                .iter()
                .map(|line| (line.line, line.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(0, "a"), (1, "b")]
        );

        let mut nowrap = sized_text_root("nowrap-root", "aa bb cc", 20.0);
        nowrap.style.push(declaration(
            sm::StyleProperty::WhiteSpace,
            keyword("nowrap"),
        ));
        let tree = layout_test_tree(nowrap);
        let nowrap_lines = &box_by_id(&tree, "nowrap-root").text_lines;
        assert_eq!(nowrap_lines.len(), 1);
        assert_eq!(nowrap_lines[0].text, "aa bb cc");
    }

    #[test]
    fn text_line_fragments_keep_mixed_inline_runs_on_one_line() {
        let mut strong = element("strong", "strong", vec![text("strong-text", "bold")]);
        strong.style.push(declaration(
            sm::StyleProperty::FontWeight,
            sm::StyleValue::Number { value: 700.0 },
        ));
        let mut root = element(
            "root",
            "div",
            vec![
                text("plain-before", "hello "),
                sm::Node::Element(strong),
                text("plain-after", " tail"),
            ],
        );
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let tree = layout_test_tree(root);
        let lines = &box_by_id(&tree, "root").text_lines;
        assert!(lines.len() >= 3, "{lines:?}");
        assert!(lines.iter().all(|line| line.line == 0));
        assert!(
            lines
                .windows(2)
                .all(|pair| (pair[0].baseline - pair[1].baseline).abs() <= 0.01)
        );
        assert_eq!(lines[0].text, "hello ");
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<String>(),
            "hello bold tail"
        );
        assert!(lines.iter().any(|line| line.text == "bold"
            && line.style.font.weight == 700.0
            && line.x > lines[0].x));
    }

    #[test]
    fn text_line_fragments_wrap_cjk_text_at_unicode_opportunities() {
        let tree = layout_test_tree(sized_text_root("root", "漢字漢字", 35.0));
        let lines = &box_by_id(&tree, "root").text_lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0].text.chars().count(), 3);
        assert_eq!(lines[1].text.chars().count(), 1);
    }

    #[test]
    fn button_content_is_not_treated_as_intrinsically_replaced() {
        let button = element("button", "button", vec![text("text", "Open")]);
        assert_eq!(replaced_intrinsic(&button), None);
    }

    struct NormalMetricsMeasurer;

    impl TextMeasurer for NormalMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            TextMeasure {
                width: text.chars().count() as f64 * style.font.size * 0.5,
                height: 17.0,
                ascent: 13.0,
            }
        }
    }

    #[test]
    fn inline_normal_line_height_comes_from_the_measurer() {
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = NormalMetricsMeasurer;
        let (_, tokens) =
            inline_content_for(&[text("t1", "normal")], &inherited, env, &mut measurer);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].line_height, 17.0);
        assert_eq!(tokens[0].segments[0].height, 17.0);
    }

    struct SmallNormalMetricsMeasurer;

    impl TextMeasurer for SmallNormalMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            TextMeasure {
                width: text.chars().count() as f64 * style.font.size * 0.5,
                height: 8.0,
                ascent: 6.0,
            }
        }

        fn font_metrics(&mut self, _style: &TextStyle) -> FontMetrics {
            FontMetrics {
                normal_line_height: Some(8.0),
                ..FontMetrics::default()
            }
        }
    }

    #[test]
    fn block_strut_normal_line_height_comes_from_the_measurer_even_below_the_fallback() {
        let model = test_model(sized_text_root("root", "normal", 100.0));
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = SmallNormalMetricsMeasurer;
        let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
        assert_eq!(box_by_id(&tree, "root").height, 8.0);
    }

    struct UnknownNormalLineHeightMeasurer {
        fallback: DeterministicTextMeasurer,
    }

    impl TextMeasurer for UnknownNormalLineHeightMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            available_width: Option<f64>,
        ) -> TextMeasure {
            self.fallback.measure(text, style, available_width)
        }

        fn normal_line_height_unknown_reason(&mut self, _style: &TextStyle) -> Option<String> {
            Some("test normal line height is unproven".to_owned())
        }
    }

    #[test]
    fn unknown_normal_line_height_marks_geometry_unproven() {
        for explicit in [None, Some(20.0)] {
            let mut root = sized_text_root("root", "normal", 100.0);
            if let Some(line_height) = explicit {
                root.style
                    .push(declaration(sm::StyleProperty::LineHeight, px(line_height)));
            }
            let model = test_model(root);
            let input = LayoutInput {
                component: "component".to_owned(),
                width: 500.0,
                height: 500.0,
                root_font_size: Some(16.0),
                font_scale: None,
                zoom: None,
                color_scheme: None,
            };
            let mut measurer = UnknownNormalLineHeightMeasurer {
                fallback: DeterministicTextMeasurer::default(),
            };
            let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
            let unresolved = &box_by_id(&tree, "root").unresolved;
            assert_eq!(
                unresolved
                    .iter()
                    .any(|entry| entry.starts_with("lineHeight: test normal line height")),
                explicit.is_none(),
                "{unresolved:?}"
            );
        }
    }

    /// Measurer whose first available face scales ascent 700 and descent 100
    /// per 1000 upm (the archived fixture probe), while runs needing the
    /// fallback face shape with a much taller face. The line box may grow with
    /// the fallback face; a non-replaced inline box's content area never may.
    struct FallbackContentMeasurer;

    impl FallbackContentMeasurer {
        fn primary(size: f64) -> (f64, f64) {
            (size * 0.7, size * 0.1)
        }

        fn run_metrics(text: &str, size: f64) -> (f64, f64) {
            if text.is_ascii() {
                Self::primary(size)
            } else {
                (size * 1.2, size * 0.4)
            }
        }
    }

    impl TextMeasurer for FallbackContentMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let size = style.font.size.max(0.0);
            let (ascent, descent) = Self::run_metrics(text, size);
            TextMeasure {
                width: text.chars().count() as f64 * size * 0.5,
                height: ascent + descent,
                ascent,
            }
        }

        fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::run_metrics(text, style.font.size.max(0.0)))
        }

        fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::primary(style.font.size.max(0.0)))
        }

        fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
            FontMetrics {
                normal_line_height: Some(style.font.size.max(0.0) * 1.6),
                ..FontMetrics::default()
            }
        }
    }

    fn mixed_span_tree(size: f64, span: sm::Element, extra_children: Vec<sm::Node>) -> BoxTree {
        let mut root_children = vec![sm::Node::Element(span)];
        root_children.extend(extra_children);
        let mut root = element("root", "div", root_children);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(size)));
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = FallbackContentMeasurer;
        layout_model(&model, &input, &mut measurer).expect("layout test model")
    }

    fn mixed_span(id: &str) -> sm::Element {
        element(
            id,
            "span",
            vec![text("mixed", "A\u{ac00}\u{b098}\u{b2e4}\u{ac01}A")],
        )
    }

    #[test]
    fn inline_box_content_area_uses_only_the_first_available_font() {
        // The first available face scales ascent 700 and descent 100 per 1000
        // upm; each component is rounded independently. Chrome measures the
        // same content-area heights for this face: 9/10/11/13/16/19.
        for (size, expected) in [
            (12.0, 9.0),
            (13.333, 10.0),
            (14.0, 11.0),
            (16.0, 13.0),
            (20.0, 16.0),
            (24.0, 19.0),
        ] {
            let tree = mixed_span_tree(size, mixed_span("span"), Vec::new());
            let inline = box_by_id(&tree, "span");
            assert!(
                (inline.height - expected).abs() < 0.001,
                "size {size}: content area should be {expected}, got {}",
                inline.height
            );
            // The fallback face inflates the line box the inline box lives in,
            // but never the inline box itself.
            let line_height = box_by_id(&tree, "root").height;
            assert!(
                line_height > inline.height + size * 0.5,
                "size {size}: fallback-driven line height {line_height} should tower over                  the content area {}",
                inline.height
            );
        }
    }

    #[test]
    fn inline_box_content_top_is_the_baseline_minus_the_rounded_ascent() {
        // Two baseline-aligned inline boxes in the same line share the line
        // baseline, so the difference of their content tops is exactly the
        // difference of their rounded first-available ascents — independent of
        // how the fallback face inflates the line or where the baseline sits.
        // A line-centered or line-height-derived placement cannot reproduce it.
        let mut big = mixed_span("big");
        big.style
            .push(declaration(sm::StyleProperty::FontSize, px(24.0)));
        let tree = mixed_span_tree(16.0, mixed_span("span"), vec![sm::Node::Element(big)]);
        let small = box_by_id(&tree, "span");
        let big = box_by_id(&tree, "big");
        // round(0.7 * 16) = 11 and round(0.7 * 24) = 17, so the smaller box's
        // content top sits 6px below the larger box's.
        assert!(
            (small.y - big.y - 6.0).abs() < 0.001,
            "small top {} - big top {} should be 6, got {}",
            small.y,
            big.y,
            small.y - big.y
        );
        assert!((small.height - 13.0).abs() < 0.001);
        assert!((big.height - 19.0).abs() < 0.001);
    }

    #[test]
    fn inline_box_content_area_includes_vertical_padding_and_border() {
        let mut padded = mixed_span("padded");
        padded.style = vec![
            declaration(sm::StyleProperty::PaddingTop, px(3.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(5.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(2.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ];
        let mut root_children = vec![
            sm::Node::Element(mixed_span("clean")),
            sm::Node::Element(padded),
        ];
        let mut root = element("root", "div", Vec::new());
        root.children.append(&mut root_children);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        root.style
            .push(declaration(sm::StyleProperty::FontSize, px(16.0)));
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = FallbackContentMeasurer;
        let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
        let clean = box_by_id(&tree, "clean");
        let padded = box_by_id(&tree, "padded");
        // round(11.2) + round(1.6) + 3 + 5 + 2 + 1 = 24 against the clean 13.
        assert!(
            (padded.height - 24.0).abs() < 0.001,
            "border-box height should add vertical padding and border, got {}",
            padded.height
        );
        assert!((clean.height - 13.0).abs() < 0.001);
        // Sharing the line baseline, the padded border-box top starts
        // padding-top + border-top = 5px above the clean content area top.
        assert!(
            (clean.y - padded.y - 5.0).abs() < 0.001,
            "clean top {} - padded top {} should be 5, got {}",
            clean.y,
            padded.y,
            clean.y - padded.y
        );
    }

    #[test]
    fn deterministic_fallback_keeps_the_legacy_inline_box_rect() {
        // The deterministic measurer is on its documented deterministic
        // fallback: it exposes no first-available metrics and no unknown
        // reason, so the inline box keeps the legacy line-height-derived
        // rectangle — finite, and identical to unarchived text before the
        // content-area rule. Only an archived face the measurer is responsible
        // for but cannot prove may make the rectangle unknown.
        let root = element("root", "div", vec![sm::Node::Element(mixed_span("span"))]);
        let tree = layout_test_tree(root);
        let inline = box_by_id(&tree, "span");
        assert!(
            !inline
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("inlineContentArea")),
            "{:?}",
            inline.unresolved
        );
        assert!(
            (inline.height - 19.2).abs() < 0.001,
            "legacy deterministic height should be 16 * 1.2, got {}",
            inline.height
        );
    }

    struct UnprovenVerticalMeasurer {
        fallback: DeterministicTextMeasurer,
    }

    impl TextMeasurer for UnprovenVerticalMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            available_width: Option<f64>,
        ) -> TextMeasure {
            self.fallback.measure(text, style, available_width)
        }

        fn first_available_font_metrics_unknown_reason(
            &mut self,
            _style: &TextStyle,
        ) -> Option<String> {
            Some("test vertical metrics are unproven".to_owned())
        }
    }

    #[test]
    fn inline_box_rect_unknown_carries_the_measurer_reason() {
        let root = element("root", "div", vec![sm::Node::Element(mixed_span("span"))]);
        let model = test_model(root);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = UnprovenVerticalMeasurer {
            fallback: DeterministicTextMeasurer::default(),
        };
        let tree = layout_model(&model, &input, &mut measurer).expect("layout test model");
        let unresolved = &box_by_id(&tree, "span").unresolved;
        assert!(
            unresolved
                .iter()
                .any(|entry| entry == "inlineContentArea: test vertical metrics are unproven"),
            "{unresolved:?}"
        );
    }

    #[test]
    fn hyphenated_words_expose_soft_wrap_opportunities() {
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[text("t1", "dui-core")], &inherited, env, &mut measurer);
        assert!(items.is_empty());
        assert_eq!(tokens.len(), 2);
        assert!(!tokens[0].space);
        assert!(!tokens[1].space);
        assert!(tokens[0].width < tokens[0].width + tokens[1].width);
    }

    fn full_line_control(width: f64, white_space: &str) -> sm::Element {
        use sm::StyleProperty as P;
        let mut icon = displayed(element("icon", "svg", vec![]), "inline-block");
        icon.style.extend([
            declaration(P::Width, px(16.0)),
            declaration(P::Height, px(16.0)),
            declaration(P::VerticalAlign, keyword("middle")),
            declaration(P::MarginEnd, px(4.0)),
        ]);
        let mut control = displayed(
            element(
                "control",
                "button",
                vec![
                    sm::Node::Element(icon),
                    text("caption", " Sign in by email"),
                ],
            ),
            "inline-block",
        );
        control.style.extend([
            declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::VerticalAlign, keyword("middle")),
            declaration(P::WhiteSpace, keyword(white_space)),
            declaration(P::OverflowWrap, keyword("break-word")),
            declaration(P::TextAlign, keyword("center")),
            declaration(P::PaddingStart, px(12.0)),
            declaration(P::PaddingEnd, px(12.0)),
            declaration(P::PaddingTop, px(8.0)),
            declaration(P::PaddingBottom, px(8.0)),
        ]);
        let mut parent = element("column", "div", vec![sm::Node::Element(control)]);
        parent.style.extend([
            declaration(P::Width, px(width)),
            declaration(P::LineHeight, px(24.0)),
        ]);
        parent
    }

    #[test]
    fn full_line_inline_block_wraps_inside_the_allocated_box() {
        for (width, space, height) in [
            (163.0, "normal", 64.0),
            (222.0, "normal", 40.0),
            (163.0, "nowrap", 40.0),
        ] {
            let tree = layout_test_tree(full_line_control(width, space));
            let button = box_by_id(&tree, "control");
            let icon = box_by_id(&tree, "icon");
            assert_eq!((button.width, button.height), (width, height), "{button:?}");
            assert_eq!(box_by_id(&tree, "column").height, height);
            assert_eq!((icon.width, icon.height), (16.0, 16.0));
            assert!(button.text_lines.iter().any(|f| f.text.contains("email")));
            if space == "normal" {
                assert!(
                    button
                        .text_lines
                        .iter()
                        .all(|f| f.x >= 12.0 && f.x + f.width <= width - 12.0 + 0.01),
                    "{button:?}"
                );
            }
        }
    }

    #[test]
    fn full_line_inline_block_preserves_long_words_across_emergency_breaks() {
        let mut parent = full_line_control(110.0, "normal");
        let sm::Node::Element(control) = &mut parent.children[0] else {
            panic!("missing control")
        };
        let label = "LongUnbrokenAccountIdentifier";
        control.children[1] = text("caption", label);
        let tree = layout_test_tree(parent);
        let button = box_by_id(&tree, "control");
        assert!(button.height > 64.0);
        assert_eq!(
            button
                .text_lines
                .iter()
                .map(|f| f.text.as_str())
                .collect::<String>(),
            label
        );
        assert!(
            button.text_lines.iter().all(|f| f.x + f.width <= 98.01),
            "{button:?}"
        );
    }

    #[test]
    fn full_line_inline_block_keeps_mixed_or_constrained_boxes_atomic() {
        use sm::StyleProperty as P;
        for (prop, value, expected_width, expected_height) in [
            (P::Width, keyword("auto"), 163.0, 64.0),
            (P::Width, length(50.0, sm::LengthUnit::Percent), 81.5, 112.0),
            (P::BoxSizing, keyword("content-box"), 187.0, 40.0),
            (P::VerticalAlign, keyword("baseline"), 163.0, 64.0),
            (P::Position, keyword("absolute"), 163.0, 64.0),
            (P::MaxWidth, px(100.0), 100.0, 88.0),
            (P::MarginStart, px(3.0), 163.0, 64.0),
            (P::Height, px(40.0), 163.0, 40.0),
        ] {
            let mut parent = full_line_control(163.0, "normal");
            let sm::Node::Element(control) = &mut parent.children[0] else {
                panic!("missing control")
            };
            control.style.retain(|d| d.property != prop);
            control.style.push(declaration(prop, value));
            let tree = layout_test_tree(parent);
            let control = box_by_id(&tree, "control");
            assert!(
                (control.width - expected_width).abs() < 0.01
                    && (control.height - expected_height).abs() < 0.01,
                "{prop:?}: {control:?}"
            );
        }
        let mut parent = full_line_control(163.0, "normal");
        parent.children.push(text("suffix", " after"));
        let tree = layout_test_tree(parent);
        assert_eq!(box_by_id(&tree, "control").height, 64.0);
    }

    #[test]
    fn atomic_inline_shrink_to_fit_subtracts_horizontal_margins() {
        use sm::StyleProperty as P;
        // CSS2 §10.3.9 measures the available width for shrink-to-fit after the
        // atomic box's own margins. A long wrapping line therefore uses 80px of a
        // 100px containing block when 10px margins consume the rest.
        let case = |margin: Option<f64>, id: &str| {
            let mut control = element(
                id,
                "span",
                vec![text("control-text", "aaaaaa aaaaaa aaaaaa")],
            );
            control
                .style
                .push(declaration(P::Display, keyword("inline-block")));
            if let Some(margin) = margin {
                control.style.push(declaration(P::MarginStart, px(margin)));
                control.style.push(declaration(P::MarginEnd, px(margin)));
            }
            let mut parent = element("parent", "div", vec![sm::Node::Element(control)]);
            parent.style.push(declaration(P::Width, px(100.0)));
            parent
        };
        let tree = layout_test_tree(element(
            "root",
            "div",
            vec![
                sm::Node::Element(case(None, "plain")),
                sm::Node::Element(case(Some(10.0), "margined")),
            ],
        ));
        let plain = box_by_id(&tree, "plain");
        let margined = box_by_id(&tree, "margined");
        assert!((plain.width - 100.0).abs() < 0.01, "{plain:?}");
        assert!((margined.width - 80.0).abs() < 0.01, "{margined:?}");
        assert!(
            (margined.x - box_by_id(&tree, "parent").x - 10.0).abs() < 0.01,
            "{margined:?}"
        );
    }

    #[test]
    fn atomic_inline_blocks_keep_spaces_together_and_include_box_extras() {
        let mut span = element("badge", "span", vec![text("badge-text", "None (0)")]);
        span.style = vec![
            declaration(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "inline-block".to_owned(),
                },
            ),
            declaration(sm::StyleProperty::PaddingStart, px(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
            declaration(sm::StyleProperty::PaddingTop, px(2.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(2.0)),
            declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
        ];
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[sm::Node::Element(span)], &inherited, env, &mut measurer);
        assert_eq!(items.len(), 1);
        assert!(items[0].atomic);
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            tokens[0].segments.first().map(|segment| segment.width),
            Some(9.0)
        );
        assert_eq!(
            tokens[0].segments.last().map(|segment| segment.width),
            Some(9.0)
        );
        assert!((tokens[0].line_height - 25.2).abs() < 0.001);
        let layout_height = tokens[0]
            .segments
            .iter()
            .map(|segment| segment.layout_ascent + segment.layout_descent)
            .fold(0.0f64, f64::max);
        assert!((layout_height - 25.2).abs() < 0.001);
    }

    struct BrowserRoundedMetricsMeasurer;

    impl TextMeasurer for BrowserRoundedMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let height = style.line_height.unwrap_or(16.0);
            TextMeasure {
                width: text.chars().count() as f64 * 5.0,
                height,
                ascent: height * 0.75,
            }
        }

        fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
            if style.font.family == "mono" {
                Some((12.6, 3.3))
            } else {
                Some((13.4, 2.6))
            }
        }
    }

    #[test]
    fn explicit_line_height_uses_integral_font_metrics_for_half_leading() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(13.5)),
                declaration(sm::StyleProperty::LineHeight, px(20.925)),
                declaration(sm::StyleProperty::FontFamily, keyword("sans")),
            ],
            &empty,
            env,
        );
        let mut mono = element("mono", "code", vec![text("mono-text", "code")]);
        mono.style
            .push(declaration(sm::StyleProperty::FontFamily, keyword("mono")));
        let nodes = vec![text("plain", "plain"), sm::Node::Element(mono)];
        let mut measurer = BrowserRoundedMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 20.925, &[]);
        assert!(
            (height - 20.925).abs() < 0.001,
            "raw fractional metrics would expand this mixed-font line to 21.275px; got {height}"
        );
    }

    struct FallbackAwareMetricsMeasurer;

    impl FallbackAwareMetricsMeasurer {
        const PRIMARY_ASCENT: f64 = 10.997314453125;
        const PRIMARY_DESCENT: f64 = 2.3994140625;
        const FALLBACK_ASCENT: f64 = 10.23752074688673;
        const FALLBACK_DESCENT: f64 = 3.41250691562891;

        fn uses_fallback(text: &str) -> bool {
            !text.is_ascii()
        }

        fn shaped_metrics(text: &str) -> (f64, f64) {
            if Self::uses_fallback(text) {
                (Self::FALLBACK_ASCENT, Self::FALLBACK_DESCENT)
            } else {
                (Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT)
            }
        }
    }

    impl TextMeasurer for FallbackAwareMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            let (ascent, descent) = Self::shaped_metrics(text);
            TextMeasure {
                width: text.chars().count() as f64 * 5.0,
                height: style.line_height.unwrap_or(ascent + descent),
                ascent,
            }
        }

        fn shaped_font_metrics(&mut self, text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
            Some(Self::shaped_metrics(text))
        }

        fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
            Some((Self::PRIMARY_ASCENT, Self::PRIMARY_DESCENT))
        }
    }

    #[test]
    fn explicit_line_height_ignores_glyph_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::LineHeight, px(16.25)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let (_, height) = measure_inline_tokens(&tokens, None, false, false, 16.25, &[]);
        assert!(
            (height - 16.25).abs() < 0.001,
            "mixing first-font ascent with fallback descent would expand the line to 17.25px; got {height}"
        );
    }

    #[test]
    fn normal_line_height_keeps_shaped_fallback_font_metrics() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let empty = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let inherited = compute_style(
            &[
                declaration(sm::StyleProperty::FontSize, px(11.375)),
                declaration(sm::StyleProperty::FontFamily, keyword("primary")),
            ],
            &empty,
            env,
        );
        let nodes = vec![text("cjk", "한"), text("latin", ".")];
        let mut measurer = FallbackAwareMetricsMeasurer;
        let (_, tokens) = inline_content_for(&nodes, &inherited, env, &mut measurer);
        let fallback_line_height = 11.375 * 1.2;
        let (_, height) =
            measure_inline_tokens(&tokens, None, false, false, fallback_line_height, &[]);
        let expected = FallbackAwareMetricsMeasurer::PRIMARY_ASCENT
            + FallbackAwareMetricsMeasurer::FALLBACK_DESCENT;
        assert!(
            (height - expected).abs() < 0.001,
            "line-height: normal must keep shaped fallback metrics; expected {expected}, got {height}"
        );
    }

    #[test]
    fn fit_minimum_depends_on_row_context_and_winning_values() {
        use sm::StyleProperty as P;
        for (direction, min, unknown) in [
            ("row", "fit", false),
            ("row-reverse", "fit", false),
            ("column", "fit", true),
            ("column", "auto", false),
        ] {
            let mut item = displayed(
                element("label", "button", vec![text("copy", "Long label")]),
                "inline-flex",
            );
            item.style.extend([
                declaration(P::WhiteSpace, keyword("nowrap")),
                declaration(P::MinWidth, keyword("fit")),
                declaration(P::MinWidth, keyword(min)),
                declaration(P::FlexBasis, px(0.0)),
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            ]);
            let mut root = displayed(element("row", "div", vec![sm::Node::Element(item)]), "flex");
            root.style.extend([
                declaration(P::Direction, keyword(direction)),
                declaration(P::Width, px(20.0)),
            ]);
            let tree = layout_test_tree(root);
            let label = box_by_id(&tree, "label");
            assert_eq!(
                label.unresolved.iter().any(|s| s.starts_with("minWidth:")),
                unknown,
                "{direction} {min} {label:?}"
            );
            if direction != "column" {
                assert!(label.width > 20.0, "{label:?}");
            }
        }
    }

    #[test]
    fn flex_row_intrinsic_width_respects_a_definite_zero_preferred_width() {
        use sm::StyleProperty as P;
        let percent = |value| length(value, sm::LengthUnit::Percent);
        for (direction, width, minimum, expected_table, expected_item) in [
            ("row", px(0.0), 0.0, 240.0, 204.0),
            ("row-reverse", px(0.0), 340.0, 376.0, 340.0),
            ("row", keyword("auto"), 0.0, 556.0, 520.0),
            ("row", percent(0.0), 0.0, 556.0, 520.0),
            ("column", px(0.0), 0.0, 240.0, 0.0),
        ] {
            let mut wide = element("wide", "div", vec![]);
            wide.style.extend([
                declaration(P::Width, px(520.0)),
                declaration(P::Height, px(20.0)),
            ]);
            let mut item = element("item", "div", vec![sm::Node::Element(wide)]);
            item.style.extend([
                declaration(P::Width, width),
                declaration(P::MinWidth, px(minimum)),
                declaration(P::FlexBasis, percent(0.0)),
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                declaration(P::OverflowX, keyword("hidden")),
            ]);
            let mut label = element("label", "div", vec![]);
            label.style.extend([
                declaration(P::Width, px(36.0)),
                declaration(P::Shrink, sm::StyleValue::Number { value: 0.0 }),
            ]);
            let mut row = displayed(
                element(
                    "row",
                    "div",
                    vec![sm::Node::Element(label), sm::Node::Element(item)],
                ),
                "flex",
            );
            row.style
                .push(declaration(P::Direction, keyword(direction)));
            let cell = displayed(
                element("cell", "div", vec![sm::Node::Element(row.clone())]),
                "table-cell",
            );
            for child in [row, cell.clone(), table_row("tr", vec![cell])] {
                let has_cell = child.id != "row";
                let mut table = displayed(
                    element("table", "div", vec![sm::Node::Element(child)]),
                    "table",
                );
                table.style.push(declaration(P::MinWidth, percent(100.0)));
                let mut root = element("root", "div", vec![sm::Node::Element(table)]);
                root.style.push(declaration(P::Width, px(240.0)));
                let tree = layout_test_tree(root);
                assert_eq!(
                    box_by_id(&tree, "table").width,
                    expected_table,
                    "{direction}"
                );
                if has_cell {
                    assert_eq!(box_by_id(&tree, "cell").width, expected_table);
                }
                assert_eq!(box_by_id(&tree, "row").width, expected_table);
                assert_eq!(box_by_id(&tree, "item").width, expected_item);
                assert_eq!(box_by_id(&tree, "item").height, 20.0);
                assert_eq!(box_by_id(&tree, "wide").width, 520.0);
            }
        }
    }

    fn fixed_test_table(spacing: &str) -> sm::Element {
        use sm::StyleProperty as P;
        let mut first = table_cell("a", "th", "first");
        first.style.push(declaration(P::Width, px(80.0)));
        first.style.push(declaration(P::PaddingStart, px(8.0)));
        first
            .style
            .push(declaration(P::BoxSizing, keyword("border-box")));
        let header = table_row(
            "header",
            vec![
                first,
                table_cell("b", "th", "B"),
                table_cell("c", "th", "C"),
            ],
        );
        let mut long = table_cell("d", "td", "averylongunbreakablevalueinthefirstcolumn");
        long.style.push(declaration(P::Width, px(900.0)));
        let body = table_row(
            "body",
            vec![long, table_cell("e", "td", "E"), table_cell("f", "td", "F")],
        );
        let mut table = displayed(
            element(
                "fixed",
                "table",
                vec![
                    sm::Node::Element(table_group(
                        "head",
                        "thead",
                        "table-header-group",
                        vec![header],
                    )),
                    sm::Node::Element(table_group(
                        "content",
                        "tbody",
                        "table-row-group",
                        vec![body],
                    )),
                ],
            ),
            "table",
        );
        table.style.push(declaration(P::Width, px(300.0)));
        for (name, value) in [("table-layout", "fixed"), ("border-spacing", spacing)] {
            table.unmodeled_style.push(sm::UnmodeledStyle {
                substituted_value: None,
                css_property: name.into(),
                syntax: sm::StyleSyntax::Inline,
                text: format!("{name}:{value}"),
                affects_paint: true,
                affects_layout: true,
                location: location(),
            });
        }
        table
    }

    #[test]
    fn fixed_table_shares_first_row_tracks_across_groups_and_keeps_both_gaps() {
        let mut table = fixed_test_table("var(--gap) 4px");
        table.unmodeled_style[1].substituted_value = Some("calc(0.25rem * .5) 4px".into());
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
        let table = box_by_id(&tree, "fixed");
        assert_eq!(table.width, 300.0);
        for [left, middle, right] in [["a", "b", "c"], ["d", "e", "f"]] {
            for (id, x, width) in [
                (left, 2.0, 80.0),
                (middle, 84.0, 106.0),
                (right, 192.0, 106.0),
            ] {
                let cell = box_by_id(&tree, id);
                assert_eq!((cell.x, cell.width), (x, width), "{id}");
            }
        }
        let first = box_by_id(&tree, "a");
        let last = box_by_id(&tree, "d");
        assert_eq!(first.y, 4.0);
        assert!((last.y - first.y - first.height - 4.0).abs() < 0.01);
        assert!((table.height - last.y - last.height - 4.0).abs() < 0.01);
    }

    #[test]
    fn fixed_table_does_not_assume_missing_spacing_or_expand_spans() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let tracks = |table: &sm::Element| {
            let style = compute_style(&table.style, &ComputedStyle::default(), env);
            fixed_table::tracks(table, &style, env)
        };
        for invalid in ["var(--missing)", "10%", "-1px", "1px 2px 3px", "auto"] {
            assert!(tracks(&fixed_test_table(invalid)).is_none(), "{invalid}");
        }
        let mut table = fixed_test_table("0");
        assert_eq!(
            tracks(&table).expect("no spacing").widths(300.0),
            vec![80.0, 110.0, 110.0]
        );
        let sm::Node::Element(head) = &mut table.children[0] else {
            panic!("head")
        };
        let sm::Node::Element(row) = &mut head.children[0] else {
            panic!("row")
        };
        let sm::Node::Element(cell) = &mut row.children[0] else {
            panic!("cell")
        };
        cell.props.insert(
            "colSpan".into(),
            sm::Expr::Literal {
                value: serde_json::json!(2),
            },
        );
        assert!(tracks(&table).is_none());
    }

    #[test]
    fn nested_fixed_tables_use_independent_tracks_and_auto_tables_keep_intrinsic_sizing() {
        let mut outer = fixed_test_table("2px");
        let mut inner = fixed_test_table("5px");
        inner.style[1].value = px(200.0);
        let sm::Node::Element(group) = &mut outer.children[1] else {
            panic!("group")
        };
        let sm::Node::Element(row) = &mut group.children[0] else {
            panic!("row")
        };
        let sm::Node::Element(cell) = &mut row.children[1] else {
            panic!("cell")
        };
        fn rename(element: &mut sm::Element) {
            element.id.insert_str(0, "nested-");
            for child in &mut element.children {
                if let sm::Node::Element(child) = child {
                    rename(child);
                }
                if let sm::Node::Text(child) = child {
                    child.id.insert_str(0, "nested-");
                }
            }
        }
        rename(&mut inner);
        cell.children = vec![sm::Node::Element(inner)];
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(outer)]));
        assert_eq!(box_by_id(&tree, "e").width, 106.0);
        assert_eq!(box_by_id(&tree, "nested-e").width, 50.0);
        let mut auto = fixed_test_table("2px");
        auto.unmodeled_style[0].text = "table-layout:auto".into();
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(auto)]));
        assert!(box_by_id(&tree, "d").width > 80.0);
    }

    #[test]
    fn table_grid_minimum_and_authored_width_both_constrain_all_rows() {
        use sm::StyleProperty as P;
        let block_cell = |id: &str, width: f64| {
            let mut child = element(&format!("{id}-block"), "div", Vec::new());
            child.style.push(declaration(P::Width, px(width)));
            displayed(
                element(id, "td", vec![sm::Node::Element(child)]),
                "table-cell",
            )
        };
        for (width, expected) in [(40.0, [120.0, 60.0]), (240.0, [160.0, 80.0])] {
            let first = table_row("first", vec![block_cell("a", 36.0), block_cell("b", 60.0)]);
            let second = table_row(
                "second",
                vec![block_cell("c", 120.0), table_cell("d", "td", "Hi")],
            );
            let mut table = displayed(
                element(
                    "table",
                    "table",
                    vec![sm::Node::Element(first), sm::Node::Element(second)],
                ),
                "table",
            );
            table.style.push(declaration(P::Width, px(width)));
            let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(table)]));
            assert_eq!(box_by_id(&tree, "table").width, expected[0] + expected[1]);
            for [left, right] in [["a", "b"], ["c", "d"]] {
                assert_eq!(box_by_id(&tree, left).width, expected[0]);
                assert_eq!(box_by_id(&tree, right).x, expected[0]);
                assert_eq!(box_by_id(&tree, right).width, expected[1]);
            }
        }
    }

    #[test]
    fn table_columns_track_min_and_max_content_widths() {
        let wide = "aaaaaaaaaa bb";
        let narrow = "cc";
        let table = element(
            "table",
            "table",
            vec![sm::Node::Element(element(
                "tbody",
                "tbody",
                vec![
                    sm::Node::Element(element(
                        "row1",
                        "tr",
                        vec![
                            sm::Node::Element(element("c1", "td", vec![text("t1", wide)])),
                            sm::Node::Element(element("c2", "td", vec![text("t2", narrow)])),
                        ],
                    )),
                    sm::Node::Element(element(
                        "row2",
                        "tr",
                        vec![
                            sm::Node::Element(element("c3", "td", vec![text("t3", narrow)])),
                            sm::Node::Element(element("c4", "td", vec![text("t4", wide)])),
                        ],
                    )),
                ],
            ))],
        );
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let columns = measure_table_columns(&table, &inherited, env, &mut measurer);
        assert_eq!(columns.len(), 2);
        assert!(columns[0].min_content < columns[0].max_content);
        assert!(columns[1].min_content < columns[1].max_content);
        assert_eq!(columns[0].max_content, columns[1].max_content);
    }

    #[test]
    fn explicit_ua_table_display_values_layout_row_groups() {
        let head = table_group(
            "head",
            "thead",
            "table-header-group",
            vec![table_row(
                "head-row",
                vec![
                    table_cell("head-c1", "th", "crate"),
                    table_cell("head-c2", "th", "responsibility"),
                ],
            )],
        );
        let body = table_group(
            "body",
            "tbody",
            "table-row-group",
            vec![table_row(
                "body-row",
                vec![
                    table_cell("body-c1", "td", "core"),
                    table_cell("body-c2", "td", "deterministic model"),
                ],
            )],
        );
        let foot = table_group(
            "foot",
            "tfoot",
            "table-footer-group",
            vec![table_row(
                "foot-row",
                vec![
                    table_cell("foot-c1", "td", "end"),
                    table_cell("foot-c2", "td", "footer"),
                ],
            )],
        );
        let table = displayed(
            element(
                "table",
                "table",
                vec![
                    sm::Node::Element(head),
                    sm::Node::Element(foot),
                    sm::Node::Element(body),
                ],
            ),
            "table",
        );

        let tree = layout_test_tree(table);
        let head_box = box_by_id(&tree, "head");
        let body_box = box_by_id(&tree, "body");
        let foot_box = box_by_id(&tree, "foot");
        assert!(head_box.height > 0.0);
        assert!(body_box.height > 0.0);
        assert!(foot_box.height > 0.0);
        assert!(head_box.y < body_box.y);
        assert!(body_box.y < foot_box.y);
        let head_first = box_by_id(&tree, "head-c1");
        let body_first = box_by_id(&tree, "body-c1");
        let foot_first = box_by_id(&tree, "foot-c1");
        assert!((head_first.x - body_first.x).abs() < 0.01);
        assert!((head_first.width - body_first.width).abs() < 0.01);
        assert!((body_first.x - foot_first.x).abs() < 0.01);
    }

    #[test]
    fn explicit_table_cells_wrap_text_and_share_row_height() {
        let mut table = displayed(
            element(
                "table",
                "table",
                vec![sm::Node::Element(table_group(
                    "body",
                    "tbody",
                    "table-row-group",
                    vec![table_row(
                        "row",
                        vec![
                            table_cell(
                                "long",
                                "td",
                                "alpha beta gamma delta epsilon zeta eta theta",
                            ),
                            table_cell("short", "td", "short"),
                        ],
                    )],
                ))],
            ),
            "table",
        );
        table
            .style
            .push(declaration(sm::StyleProperty::Width, px(160.0)));

        let tree = layout_test_tree(table);
        let long = box_by_id(&tree, "long");
        let short = box_by_id(&tree, "short");
        let row = box_by_id(&tree, "row");
        assert!(long.height > 30.0, "long cell did not wrap: {long:?}");
        assert!((long.height - short.height).abs() < 0.01);
        assert!((row.height - long.height).abs() < 0.01);
    }

    #[test]
    fn table_caption_is_a_caption_box_and_columns_make_no_box() {
        let caption_text = element(
            "caption-text",
            "span",
            vec![text("caption-lit", "Caption text")],
        );
        let caption = displayed(
            element("caption", "caption", vec![sm::Node::Element(caption_text)]),
            "table-caption",
        );
        let column = displayed(element("column", "col", Vec::new()), "table-column");
        let column_group = displayed(
            element("columns", "colgroup", vec![sm::Node::Element(column)]),
            "table-column-group",
        );
        let body = table_group(
            "body",
            "tbody",
            "table-row-group",
            vec![table_row("row", vec![table_cell("cell", "td", "body")])],
        );
        let table = displayed(
            element(
                "table",
                "table",
                vec![
                    sm::Node::Element(column_group),
                    sm::Node::Element(body),
                    sm::Node::Element(caption),
                ],
            ),
            "table",
        );

        let tree = layout_test_tree(table);
        let caption_box = box_by_id(&tree, "caption");
        let body_box = box_by_id(&tree, "body");
        assert!(caption_box.height > 0.0);
        assert!(caption_box.y < body_box.y);
        assert!(
            caption_box
                .children
                .iter()
                .any(|child| child.id == "caption-text")
        );
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        assert!(!boxes.iter().any(|node| node.id == "column"));
        assert!(!boxes.iter().any(|node| node.id == "columns"));
    }

    #[test]
    fn inherited_caption_side_bottom_places_the_caption_below_the_table_rows() {
        let caption = displayed(
            element(
                "bottom-caption",
                "caption",
                vec![text("bottom-caption-text", "Caption below")],
            ),
            "table-caption",
        );
        let body = table_group(
            "bottom-body",
            "tbody",
            "table-row-group",
            vec![table_row(
                "bottom-row",
                vec![table_cell("bottom-cell", "td", "body")],
            )],
        );
        let mut table = displayed(
            element(
                "bottom-table",
                "table",
                vec![sm::Node::Element(body), sm::Node::Element(caption)],
            ),
            "table",
        );
        table.style.push(declaration(
            sm::StyleProperty::CaptionSide,
            keyword("bottom"),
        ));

        let tree = layout_test_tree(table);
        let caption_box = box_by_id(&tree, "bottom-caption");
        let body_box = box_by_id(&tree, "bottom-body");
        assert!(caption_box.height > 0.0, "{caption_box:?}");
        assert!(body_box.height > 0.0, "{body_box:?}");
        assert!(
            caption_box.y >= body_box.y + body_box.height - 0.01,
            "caption must follow the table rows: caption {caption_box:?}, body {body_box:?}"
        );
    }

    #[test]
    fn consecutive_table_cells_without_a_row_get_anonymous_table_objects() {
        let wrapper = element(
            "wrapper",
            "div",
            vec![
                sm::Node::Element(table_cell("c1", "div", "first")),
                text("formatting", " \n  "),
                sm::Node::Element(table_cell("c2", "div", "second")),
            ],
        );

        let tree = layout_test_tree(wrapper);
        let first = box_by_id(&tree, "c1");
        let second = box_by_id(&tree, "c2");
        assert!((first.y - second.y).abs() < 0.01);
        assert!(second.x >= first.x + first.width - 0.01);
        assert_eq!(
            tree.root
                .children
                .iter()
                .map(|child| child.id.as_str())
                .collect::<Vec<_>>(),
            vec!["c1", "c2"]
        );
        let mut boxes = Vec::new();
        flatten_boxes(&tree.root, &mut boxes);
        assert!(
            !boxes
                .iter()
                .any(|node| node.kind.starts_with("anonymous-table"))
        );

        let table = displayed(
            element(
                "table",
                "div",
                vec![
                    sm::Node::Element(table_cell("direct-c1", "div", "first")),
                    sm::Node::Element(table_cell("direct-c2", "div", "second")),
                ],
            ),
            "inline-table",
        );
        let tree = layout_test_tree(table);
        assert_eq!(
            tree.root
                .children
                .iter()
                .map(|child| child.id.as_str())
                .collect::<Vec<_>>(),
            vec!["direct-c1", "direct-c2"]
        );
    }

    #[test]
    fn svg_graphics_elements_are_not_inline_text_items() {
        let circle = sm::Node::Element(element("c", "circle", Vec::new()));
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        assert!(!inline_level(&circle, &inherited, env));
    }

    #[test]
    fn fixed_width_leaf_text_wraps_at_content_width() {
        let mut leaf = displayed(
            element(
                "leaf",
                "div",
                vec![text("leaf-text", "aaaa aaaa aaaa aaaa")],
            ),
            "block",
        );
        leaf.style.extend([
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::PaddingTop, px(10.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(10.0)),
            declaration(sm::StyleProperty::PaddingStart, px(10.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(10.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
        ]);

        let tree = layout_test_tree(leaf);
        let leaf_box = box_by_id(&tree, "leaf");
        assert!(
            leaf_box.height >= 44.0,
            "text must wrap at the 80px content width, not the 100px border width: {leaf_box:?}"
        );
    }

    #[test]
    fn text_indent_offsets_only_the_first_line_and_narrows_it() {
        let mut leaf = displayed(
            element(
                "indent-leaf",
                "div",
                vec![text("indent-text", "aaaa aaaa aaaa aaaa")],
            ),
            "block",
        );
        leaf.style.extend([
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
            declaration(sm::StyleProperty::TextIndent, px(35.0)),
        ]);

        let tree = layout_test_tree(leaf);
        let leaf_box = box_by_id(&tree, "indent-leaf");
        assert_eq!(leaf_box.height, 24.0, "{leaf_box:?}");
        let first_x = leaf_box
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 0)
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        let later_x = leaf_box
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 1)
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        assert!((first_x - 35.0).abs() < 0.001, "{leaf_box:?}");
        assert!(later_x.abs() < 0.001, "{leaf_box:?}");
    }

    #[test]
    fn negative_text_indent_can_move_the_first_line_before_the_content_edge() {
        let mut leaf = displayed(
            element(
                "negative-indent-leaf",
                "div",
                vec![text("negative-indent-text", "aaaa aaaa aaaa aaaa")],
            ),
            "block",
        );
        leaf.style.extend([
            declaration(sm::StyleProperty::Width, px(80.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
            declaration(sm::StyleProperty::TextIndent, px(-20.0)),
        ]);

        let tree = layout_test_tree(leaf);
        let leaf_box = box_by_id(&tree, "negative-indent-leaf");
        assert_eq!(leaf_box.height, 12.0, "{leaf_box:?}");
        let first_x = leaf_box
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 0)
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        assert!((first_x + 20.0).abs() < 0.001, "{leaf_box:?}");
    }

    #[test]
    fn percentage_text_indent_uses_the_content_width() {
        let mut leaf = displayed(
            element(
                "percent-indent-leaf",
                "div",
                vec![text("percent-indent-text", "aaaa aaaa aaaa aaaa")],
            ),
            "block",
        );
        leaf.style.extend([
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
            declaration(sm::StyleProperty::Width, px(120.0)),
            declaration(sm::StyleProperty::PaddingStart, px(10.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(10.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
            declaration(
                sm::StyleProperty::TextIndent,
                length(20.0, sm::LengthUnit::Percent),
            ),
        ]);

        let tree = layout_test_tree(leaf);
        let leaf_box = box_by_id(&tree, "percent-indent-leaf");
        assert_eq!(leaf_box.height, 24.0, "{leaf_box:?}");
        let first_x = leaf_box
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 0)
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        // The padding edge is at x=10 and 20% of the 100px content width is 20px.
        assert!((first_x - 30.0).abs() < 0.001, "{leaf_box:?}");
    }

    #[test]
    fn text_indent_is_inherited_by_child_block_text() {
        let child = displayed(
            element(
                "indent-child",
                "div",
                vec![text("indent-child-text", "aaaa aaaa aaaa aaaa")],
            ),
            "block",
        );
        let mut parent = displayed(
            element("indent-parent", "div", vec![sm::Node::Element(child)]),
            "block",
        );
        parent.style.extend([
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
            declaration(sm::StyleProperty::TextIndent, px(30.0)),
        ]);

        let tree = layout_test_tree(parent);
        let child_box = box_by_id(&tree, "indent-child");
        let first_x = child_box
            .text_lines
            .iter()
            .filter(|fragment| fragment.line == 0)
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        assert!((first_x - 30.0).abs() < 0.001, "{child_box:?}");
    }

    #[test]
    fn only_the_first_anonymous_block_in_mixed_content_is_indented() {
        let middle = element(
            "indent-middle-block",
            "div",
            vec![text("indent-middle-text", "middle")],
        );
        let mut parent = displayed(
            element(
                "mixed-indent-parent",
                "div",
                vec![
                    text("mixed-indent-first", "first"),
                    sm::Node::Element(middle),
                    text("mixed-indent-second", "second"),
                ],
            ),
            "block",
        );
        parent.style.extend([
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
            declaration(sm::StyleProperty::TextIndent, px(30.0)),
        ]);

        let tree = layout_test_tree(parent);
        let mut anonymous = Vec::new();
        flatten_boxes(&tree.root, &mut anonymous);
        let mut anonymous = anonymous
            .into_iter()
            .filter(|node| node.kind == "anonymous-block")
            .collect::<Vec<_>>();
        anonymous.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(anonymous.len(), 2, "{tree:?}");
        let first_x = anonymous[0]
            .text_lines
            .iter()
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        let second_x = anonymous[1]
            .text_lines
            .iter()
            .map(|fragment| fragment.x)
            .fold(f64::INFINITY, f64::min);
        assert!((first_x - 30.0).abs() < 0.001, "{anonymous:?}");
        assert!(second_x.abs() < 0.001, "{anonymous:?}");
    }

    #[test]
    fn fixed_text_indent_contributes_to_max_content_width() {
        let tokens = vec![
            token(None, 20.0, false),
            token(None, 2.0, true),
            token(None, 20.0, false),
        ];
        let (width, height) = measure_inline_tokens_with_indent(
            &tokens,
            None,
            false,
            false,
            12.0,
            &[],
            InlineMeasureOptions {
                first_line_indent: 20.0,
                max_lines: None,
            },
            None,
        );
        assert_eq!((width, height), (62.0, 12.0));
    }

    #[test]
    fn percentage_text_indent_is_zero_while_measuring_intrinsic_size() {
        let indent = TextIndent {
            value: length(20.0, sm::LengthUnit::Percent),
            env: LayoutEnvironment {
                width: 500.0,
                height: 500.0,
                root_font_size: 16.0,
                font_scale: 1.0,
                zoom: 1.0,
                dark: false,
                font: FontUnitMetrics::default(),
            },
            font_size: 10.0,
        };
        assert_eq!(indent.px(None, true), Some(0.0));
        assert_eq!(indent.px(Some(100.0), false), Some(20.0));
    }

    #[test]
    fn inline_flex_leaf_shrinks_to_fit_text() {
        let link = displayed(
            element("link", "a", vec![text("link-text", "short")]),
            "inline-flex",
        );
        let tree = layout_test_tree(element("root", "main", vec![sm::Node::Element(link)]));
        let link_box = box_by_id(&tree, "link");
        assert!(
            link_box.width < 100.0,
            "inline-level flex boxes are shrink-to-fit: {link_box:?}"
        );
    }

    #[test]
    fn inline_flex_elements_are_inline_level_in_mixed_inline_content() {
        let inner = displayed(
            element("inner", "span", vec![text("inner-text", "inside")]),
            "inline-flex",
        );
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        assert!(inline_level(&sm::Node::Element(inner), &inherited, env));
    }

    #[test]
    fn automatic_table_width_interpolates_between_min_and_max_content() {
        let columns = vec![
            TableColumnMeasure {
                min_content: 50.0,
                max_content: 100.0,
            },
            TableColumnMeasure {
                min_content: 100.0,
                max_content: 300.0,
            },
        ];
        let widths = automatic_table_column_widths(&columns, 250.0);
        assert_eq!(widths, vec![70.0, 180.0]);
    }

    fn sized_float(id: &str, side: &str, width: f64, height: f64) -> sm::Element {
        let mut float_box = element(id, "div", vec![text(&format!("{id}-text"), "F")]);
        float_box.style.extend([
            declaration(sm::StyleProperty::Float, keyword(side)),
            declaration(sm::StyleProperty::Width, px(width)),
            declaration(sm::StyleProperty::Height, px(height)),
        ]);
        float_box
    }

    /// CSS Overflow 4 §max-lines / §line-clamp-containers. Chrome 158 numbers for the
    /// same structure (`-webkit-box`, `-webkit-box-orient: vertical`, `overflow:
    /// hidden`, 50px wide, 16px/20px, one word per line), measured as a dev fact check:
    /// 1, 2, 3 line clamps 20/40/60; two lines under a 3- or 2-line clamp 40/40;
    /// `aa<br>bb <b>cc</b><br>dd` under 2 lines 40; inline box 40 wide 50; padding 3 +
    /// border 2 with a 1-line clamp 60x30; unclamped 80.
    #[test]
    fn line_clamp_ends_the_block_size_after_the_nth_line_like_chrome() {
        let clamp = |id: &str, lines: f64, display: &str, children: Vec<sm::Node>| {
            let mut node = element(id, "div", children);
            node.style.extend([
                declaration(sm::StyleProperty::Display, keyword(display)),
                declaration(sm::StyleProperty::Width, px(50.0)),
                declaration(sm::StyleProperty::LineHeight, px(20.0)),
                declaration(sm::StyleProperty::OverflowX, keyword("hidden")),
                declaration(sm::StyleProperty::OverflowY, keyword("hidden")),
                declaration(
                    sm::StyleProperty::MaxLines,
                    sm::StyleValue::Number { value: lines },
                ),
                declaration(sm::StyleProperty::BlockEllipsis, keyword("ellipsis")),
            ]);
            node
        };
        let words = |id: &str, value: &str| vec![text(id, value)];
        let br = |id: &str| sm::Node::Element(element(id, "br", vec![]));
        let mut padded = clamp("pad", 1.0, "block", words("pad-t", "aaaa bbbb cccc"));
        padded.style.extend([
            declaration(sm::StyleProperty::PaddingTop, px(3.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(3.0)),
            declaration(sm::StyleProperty::PaddingStart, px(3.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(3.0)),
            declaration(sm::StyleProperty::BoxSizing, keyword("content-box")),
            declaration(sm::StyleProperty::BorderTopWidth, px(2.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(2.0)),
            declaration(sm::StyleProperty::BorderLeftWidth, px(2.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(2.0)),
            declaration(sm::StyleProperty::BorderTopStyle, keyword("solid")),
            declaration(sm::StyleProperty::BorderBottomStyle, keyword("solid")),
            declaration(sm::StyleProperty::BorderLeftStyle, keyword("solid")),
            declaration(sm::StyleProperty::BorderRightStyle, keyword("solid")),
        ]);
        let mut unclamped = clamp("none", 1.0, "block", words("none-t", "aaaa bbbb cccc dddd"));
        unclamped
            .style
            .retain(|d| d.property != sm::StyleProperty::MaxLines);
        let mixed = vec![
            text("br-a", "aa"),
            br("br-1"),
            text("br-b", "bb "),
            sm::Node::Element(element("br-bold", "b", vec![text("br-c", "cc")])),
            br("br-2"),
            text("br-d", "dd"),
        ];
        let inline_host = element(
            "inline-host",
            "div",
            vec![sm::Node::Element(clamp(
                "inl",
                2.0,
                "inline-block",
                words("inl-t", "aaaa bbbb cccc dddd"),
            ))],
        );
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(clamp(
                    "c1",
                    1.0,
                    "block",
                    words("c1-t", "aaaa bbbb cccc dddd"),
                )),
                sm::Node::Element(clamp(
                    "c2",
                    2.0,
                    "block",
                    words("c2-t", "aaaa bbbb cccc dddd"),
                )),
                sm::Node::Element(clamp(
                    "c3",
                    3.0,
                    "block",
                    words("c3-t", "aaaa bbbb cccc dddd"),
                )),
                sm::Node::Element(clamp("fit", 3.0, "block", words("fit-t", "aaaa bbbb"))),
                sm::Node::Element(clamp("exact", 2.0, "block", words("exact-t", "aaaa bbbb"))),
                sm::Node::Element(clamp("br", 2.0, "block", mixed)),
                sm::Node::Element(inline_host),
                sm::Node::Element(padded),
                sm::Node::Element(unclamped),
            ],
        );
        let tree = layout_test_tree(root);
        let size = |id: &str| {
            let node = box_by_id(&tree, id);
            (node.width, node.height)
        };
        assert_eq!(size("c1"), (50.0, 20.0));
        assert_eq!(size("c2"), (50.0, 40.0));
        assert_eq!(size("c3"), (50.0, 60.0));
        assert_eq!(size("fit"), (50.0, 40.0));
        assert_eq!(size("exact"), (50.0, 40.0));
        assert_eq!(size("br"), (50.0, 40.0));
        // Chrome: 50x40. An atomic inline clamp is not laid out yet: it says so.
        assert!(
            box_by_id(&tree, "inl")
                .unresolved
                .iter()
                .any(|entry| entry == LINE_CLAMP_ATOMIC_INLINE)
        );
        assert_eq!(size("pad"), (60.0, 30.0));
        assert_eq!(size("none"), (50.0, 80.0));

        // Suppressed lines are not painted; the ellipsis follows the last shown line.
        let c2 = box_by_id(&tree, "c2");
        assert!(c2.text_lines.iter().all(|f| f.line < 2), "{c2:#?}");
        let anchor = c2.block_ellipsis.as_ref().expect("ellipsis anchor");
        assert_eq!(anchor.line, 1);
        assert_eq!(anchor.y, 20.0);
        let last = c2
            .text_lines
            .iter()
            .filter(|f| f.line == 1)
            .map(|f| f.x + f.width)
            .fold(0.0f64, f64::max);
        assert_eq!(anchor.x, last);
        assert!((anchor.available - (50.0 - last)).abs() < 1e-9);
        // Nothing was clamped: no clamp point, no ellipsis.
        assert!(box_by_id(&tree, "fit").block_ellipsis.is_none());
        assert!(box_by_id(&tree, "exact").block_ellipsis.is_none());
        assert!(box_by_id(&tree, "c1").unresolved.is_empty());
    }

    /// Lines of nested blocks count toward the clamp (CSS Overflow 4 §max-lines; Chrome
    /// 158 clamps three 20px paragraphs to 40px), but this engine clamps one inline
    /// formatting context only, so the container reports the limit as unresolved.
    #[test]
    fn line_clamp_across_block_children_stays_unresolved() {
        let paragraph = |id: &str, value: &str| {
            sm::Node::Element(element(id, "p", vec![text(&format!("{id}-t"), value)]))
        };
        let mut clamp = element(
            "blk",
            "div",
            vec![
                paragraph("p1", "aaaa"),
                paragraph("p2", "bbbb"),
                paragraph("p3", "cccc"),
            ],
        );
        clamp.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::OverflowY, keyword("hidden")),
            declaration(
                sm::StyleProperty::MaxLines,
                sm::StyleValue::Number { value: 2.0 },
            ),
        ]);
        let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(clamp)]));
        let node = box_by_id(&tree, "blk");
        assert!(
            node.unresolved
                .iter()
                .any(|entry| crate::unresolved_entry_property(entry)
                    == Some(sm::StyleProperty::MaxLines)),
            "{node:#?}"
        );
    }

    #[test]
    fn floats_place_left_and_right_and_count_toward_root_bfc_height() {
        // Chrome-measured reference geometry at a 500px containing block (CSS 2.1 §9.5.1):
        // the left float's border box is (0,0,100,80) and the right float's is
        // (410,0,90,50). When the floats are direct children of the document root,
        // Chrome measures the root element height as 80px (§10.6.7).
        let following = element(
            "following",
            "div",
            vec![text("following-text", "following")],
        );
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(sized_float("float-left", "left", 100.0, 80.0)),
                sm::Node::Element(sized_float("float-right", "right", 90.0, 50.0)),
                sm::Node::Element(following),
            ],
        );
        let tree = layout_test_tree(root);
        let left = box_by_id(&tree, "float-left");
        let right = box_by_id(&tree, "float-right");
        let following = box_by_id(&tree, "following");
        assert_eq!(
            (left.x, left.y, left.width, left.height),
            (0.0, 0.0, 100.0, 80.0)
        );
        assert_eq!(
            (right.x, right.y, right.width, right.height),
            (410.0, 0.0, 90.0, 50.0)
        );
        assert_eq!((following.x, following.y), (0.0, 0.0));
        assert_eq!(tree.root.height, 80.0);
    }

    #[test]
    fn logical_float_values_resolve_through_writing_direction() {
        let ltr_root = element(
            "root",
            "div",
            vec![sm::Node::Element(sized_float(
                "inline-end-ltr",
                "inline-end",
                90.0,
                50.0,
            ))],
        );
        assert_eq!(
            box_by_id(&layout_test_tree(ltr_root), "inline-end-ltr").x,
            410.0
        );

        let mut rtl_float = sized_float("inline-start-rtl", "inline-start", 90.0, 50.0);
        rtl_float.style.push(declaration(
            sm::StyleProperty::WritingDirection,
            keyword("rtl"),
        ));
        let rtl_root = element("root", "div", vec![sm::Node::Element(rtl_float)]);
        assert_eq!(
            box_by_id(&layout_test_tree(rtl_root), "inline-start-rtl").x,
            410.0
        );
    }

    #[test]
    fn absolute_positioned_elements_do_not_float_or_shorten_lines() {
        let mut absolute = sized_float("absolute-float", "left", 100.0, 80.0);
        absolute.style.push(declaration(
            sm::StyleProperty::Position,
            keyword("absolute"),
        ));
        let mut paragraph = element("paragraph", "div", vec![text("paragraph-text", "aa")]);
        paragraph.style.extend([
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
        ]);
        let root = element(
            "root",
            "div",
            vec![sm::Node::Element(absolute), sm::Node::Element(paragraph)],
        );
        let tree = layout_test_tree(root);
        assert_eq!(box_by_id(&tree, "paragraph").text_lines[0].x, 0.0);
    }

    #[test]
    fn proven_float_inside_inline_content_splits_and_places() {
        let mut float_box = element("inline-float", "span", vec![text("inline-float-text", "F")]);
        float_box.style.extend([
            declaration(sm::StyleProperty::Float, keyword("left")),
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut paragraph = element(
            "paragraph",
            "p",
            vec![
                text("before-text", "before"),
                sm::Node::Element(float_box),
                text("after-text", "after"),
            ],
        );
        paragraph.style.extend([
            declaration(sm::StyleProperty::Width, px(300.0)),
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(10.0)),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
        let tree = layout_test_tree(root);
        let float_box = box_by_id(&tree, "inline-float");
        assert_eq!(float_box.x, 0.0, "{float_box:?}");
        assert_eq!((float_box.width, float_box.height), (40.0, 20.0));
        assert!(float_box.unresolved.is_empty(), "{float_box:?}");
    }

    #[test]
    fn unproven_float_inside_inline_content_stays_unknown() {
        let mut float_box = element("inline-float", "span", vec![text("inline-float-text", "F")]);
        float_box.style.extend([
            declaration(
                sm::StyleProperty::Float,
                sm::StyleValue::Unresolved {
                    text: "float:var(--side)".to_owned(),
                    reason: "test unproven float".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let paragraph = element(
            "paragraph",
            "p",
            vec![
                text("before-text", "before"),
                sm::Node::Element(float_box),
                text("after-text", "after"),
            ],
        );
        let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
        let tree = layout_test_tree(root);
        let float_box = box_by_id(&tree, "inline-float");
        assert!(
            float_box
                .unresolved
                .iter()
                .any(|reason| reason.as_str() == "float: test unproven float"),
            "{float_box:?}"
        );
    }

    #[test]
    fn absolute_child_with_external_containing_block_inside_atomic_stays_unknown() {
        use sm::StyleProperty as P;
        let mut child = element("absolute-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Position, keyword("absolute")),
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
            declaration(P::Top, px(20.0)),
            declaration(P::Left, px(30.0)),
        ]);
        let mut atomic = element("atomic", "span", vec![sm::Node::Element(child)]);
        atomic.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(20.0)),
        ]);
        let mut outer = element(
            "outer",
            "div",
            vec![text("before", "before"), sm::Node::Element(atomic)],
        );
        outer.style.extend([
            declaration(P::Position, keyword("relative")),
            declaration(P::Width, px(100.0)),
            declaration(P::Height, px(100.0)),
            declaration(P::MarginTop, px(50.0)),
            declaration(P::MarginStart, px(100.0)),
        ]);
        let tree = layout_test_tree(outer);
        let child_box = box_by_id(&tree, "absolute-child");
        assert!(
            child_box.unresolved.iter().any(|entry| {
                entry.starts_with("position: absolute box inside an atomic inline box")
            }),
            "{child_box:?}"
        );
    }

    #[test]
    fn fixed_child_inside_atomic_stays_unknown() {
        use sm::StyleProperty as P;
        let mut child = element("fixed-child", "div", Vec::new());
        child.style.extend([
            declaration(P::Position, keyword("fixed")),
            declaration(P::Width, px(10.0)),
            declaration(P::Height, px(10.0)),
        ]);
        let mut atomic = element("atomic", "span", vec![sm::Node::Element(child)]);
        atomic.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(20.0)),
            declaration(P::Height, px(20.0)),
        ]);
        let tree = layout_test_tree(element("outer", "div", vec![sm::Node::Element(atomic)]));
        let child_box = box_by_id(&tree, "fixed-child");
        assert!(
            child_box.unresolved.iter().any(|entry| {
                entry.starts_with("position: fixed box inside an atomic inline box")
            }),
            "{child_box:?}"
        );
    }

    #[test]
    fn float_inside_atomic_inline_content_uses_independent_layout() {
        let mut inner = element("inner-float", "span", vec![text("inner-float-text", "F")]);
        inner.style.extend([
            declaration(sm::StyleProperty::Float, keyword("left")),
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut outer = element("outer-inline-block", "span", vec![sm::Node::Element(inner)]);
        outer.style.push(declaration(
            sm::StyleProperty::Display,
            keyword("inline-block"),
        ));
        let paragraph = element(
            "paragraph",
            "p",
            vec![
                text("before-text", "before"),
                sm::Node::Element(outer),
                text("after-text", "after"),
            ],
        );
        let root = element("root", "div", vec![sm::Node::Element(paragraph)]);
        let tree = layout_test_tree(root);
        let outer = box_by_id(&tree, "outer-inline-block");
        let inner = box_by_id(&tree, "inner-float");
        assert!(
            outer.unresolved.is_empty()
                && inner.unresolved.is_empty()
                && (outer.width - 40.0).abs() < 0.01
                && (outer.height - 20.0).abs() < 0.01
                && (inner.width - 40.0).abs() < 0.01
                && (inner.height - 20.0).abs() < 0.01,
            "{inner:?} in {outer:?}"
        );
    }

    #[test]
    fn clear_left_moves_a_block_below_the_left_float() {
        // Chrome reference geometry (CSS 2.1 §9.5.2): with a 100x80 left float, the
        // clearing block's top border edge starts at y=80 rather than y=0.
        let mut clearing = element("clearing", "div", vec![text("clearing-text", "clear")]);
        clearing
            .style
            .push(declaration(sm::StyleProperty::Clear, keyword("left")));
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(sized_float("float-left", "left", 100.0, 80.0)),
                sm::Node::Element(clearing),
            ],
        );
        let tree = layout_test_tree(root);
        assert_eq!(box_by_id(&tree, "clearing").y, 80.0);
    }

    #[test]
    fn auto_width_float_shrinks_to_fit_its_contents() {
        // Chrome reference geometry (CSS 2.1 §10.3.5): this float's preferred width is
        // its 120px child and the 500px available width is larger, so its used width is 120px.
        let mut child = element("float-child", "div", vec![]);
        child.style.extend([
            declaration(sm::StyleProperty::Width, px(120.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut float_box = element("float", "div", vec![sm::Node::Element(child)]);
        float_box
            .style
            .push(declaration(sm::StyleProperty::Float, keyword("left")));
        let root = element("root", "div", vec![sm::Node::Element(float_box)]);
        let tree = layout_test_tree(root);
        let float_box = box_by_id(&tree, "float");
        assert_eq!((float_box.width, float_box.height), (120.0, 20.0));
    }

    #[test]
    fn auto_width_float_leaf_shrinks_below_the_containing_block_width() {
        let mut float_box = element("float-leaf", "div", vec![text("float-leaf-text", "aa")]);
        float_box.style.extend([
            declaration(sm::StyleProperty::Float, keyword("left")),
            declaration(sm::StyleProperty::Width, keyword("auto")),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(float_box)]);
        let tree = layout_test_tree(root);
        let width = box_by_id(&tree, "float-leaf").width;
        assert!(
            width < 100.0,
            "float leaf width {width} should shrink to its text"
        );
    }

    #[test]
    fn overflow_hidden_bfc_height_includes_float_descendants() {
        // Chrome reference geometry (CSS 2.1 §10.6.7): an overflow:hidden BFC root whose
        // only child is a 100x80 float has automatic height 80px.
        let mut bfc = element(
            "bfc",
            "div",
            vec![sm::Node::Element(sized_float(
                "float-left",
                "left",
                100.0,
                80.0,
            ))],
        );
        bfc.style
            .push(declaration(sm::StyleProperty::OverflowX, keyword("hidden")));
        let root = element("root", "div", vec![sm::Node::Element(bfc)]);
        let tree = layout_test_tree(root);
        assert_eq!(box_by_id(&tree, "bfc").height, 80.0);
    }

    #[test]
    fn line_boxes_shorten_beside_floats_and_resume_below_them() {
        // Chrome-measured reference behavior at 500px width with 10px/12px sans-serif text
        // (CSS 2.1 §9.5): the first two line rectangles start at x=100 and y=0/12 beside
        // the 100x24 float; the next starts at x=0,y=24 below it.
        let mut float_box = sized_float("float-left", "left", 100.0, 24.0);
        float_box
            .style
            .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
        let mut paragraph = element(
            "paragraph",
            "div",
            vec![text(
                "paragraph-text",
                "aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa",
            )],
        );
        paragraph.style.extend([
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
        ]);
        let root = element(
            "root",
            "div",
            vec![sm::Node::Element(float_box), sm::Node::Element(paragraph)],
        );
        let tree = layout_test_tree(root);
        let paragraph = box_by_id(&tree, "paragraph");
        assert!(paragraph.text_lines.len() > 2, "{paragraph:#?}");
        assert_eq!(paragraph.text_lines[0].x, 100.0);
        let below = paragraph
            .text_lines
            .iter()
            .find(|line| line.y >= 24.0)
            .expect("a line below the float");
        assert_eq!(below.x, 0.0);
    }

    #[test]
    fn line_boxes_shift_below_floats_when_no_content_fits_beside_them() {
        // Chrome-measured with 10px/12px text at 500px width: a 260px left float and a
        // 240px right float, both 24px tall, leave no usable line width; the first line
        // rectangle is (0,24,492.25,12), not a zero-width line beside them.
        let mut paragraph = element(
            "paragraph",
            "div",
            vec![text(
                "paragraph-text",
                "aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa",
            )],
        );
        paragraph.style.extend([
            declaration(sm::StyleProperty::FontSize, px(10.0)),
            declaration(sm::StyleProperty::LineHeight, px(12.0)),
        ]);
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(sized_float("left-wide", "left", 260.0, 24.0)),
                sm::Node::Element(sized_float("right-wide", "right", 240.0, 24.0)),
                sm::Node::Element(paragraph),
            ],
        );
        let tree = layout_test_tree(root);
        let paragraph = box_by_id(&tree, "paragraph");
        let first = paragraph.text_lines.first().expect("first line");
        assert_eq!((first.x, first.y), (0.0, 24.0), "{paragraph:#?}");
    }

    #[test]
    fn html_breaks_preserve_empty_lines_without_an_extra_trailing_line() {
        use sm::StyleProperty as P;
        for whitespace in ["normal", "nowrap"] {
            let br = |id| sm::Node::Element(element(id, "br", vec![]));
            let mut root = element(
                "root",
                "div",
                vec![
                    br("before"),
                    text("a", "A"),
                    br("first"),
                    br("second"),
                    text("b", "B"),
                    br("end"),
                ],
            );
            root.style.extend([
                declaration(P::Width, px(200.0)),
                declaration(P::LineHeight, px(20.0)),
                declaration(P::WhiteSpace, keyword(whitespace)),
            ]);
            let tree = layout_test_tree(root);
            let b = box_by_id(&tree, "root");
            assert_eq!(
                b.text_lines
                    .iter()
                    .map(|f| (f.line, f.text.as_str()))
                    .collect::<Vec<_>>(),
                [(1, "A"), (3, "B")]
            );
            assert_eq!(b.height, 80.0);
        }
    }

    #[test]
    fn hard_break_tokens_start_new_inline_lines() {
        let mut newline = token(None, 0.0, true);
        newline.hard_break = true;
        let tokens = vec![
            token(Some(0), 10.0, false),
            newline,
            token(Some(1), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 2, 200.0, 12.0, None, false, &[]);
        let first_y = bounds[0].expect("first").1;
        let second_y = bounds[1].expect("second").1;
        assert_eq!(second_y - first_y, 12.0);
    }

    #[test]
    fn grid_minmax_tracks_preserve_minimum_and_fraction() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let track = sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(sm::GridTrack::Length(sm::Length {
                value: 120.0,
                unit: sm::LengthUnit::Px,
            })),
            max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack { fr: 2.0 })),
        });
        let converted = grid_track(&track, env, 16.0).expect("grid track");
        assert_eq!(
            converted,
            minmax(
                MinTrackSizingFunction::length(120.0),
                MaxTrackSizingFunction::fr(2.0),
            )
        );
    }

    fn fixed_grid_tracks(sizes: &[f64]) -> sm::StyleValue {
        sm::StyleValue::Tracks {
            tracks: sizes
                .iter()
                .map(|&value| {
                    sm::GridTrack::Length(sm::Length {
                        value,
                        unit: sm::LengthUnit::Px,
                    })
                })
                .collect(),
        }
    }

    fn test_grid(items: &[&str]) -> sm::Element {
        let mut grid = element(
            "grid",
            "div",
            items
                .iter()
                .map(|id| sm::Node::Element(element(id, "div", Vec::new())))
                .collect(),
        );
        grid.style.extend([
            declaration(sm::StyleProperty::Display, keyword("grid")),
            declaration(sm::StyleProperty::Width, px(300.0)),
        ]);
        grid
    }

    fn contained_grid_case(in_flex: bool) -> sm::Element {
        use sm::StyleProperty as P;
        let mut wide = element("wide", "div", vec![]);
        wide.style.extend([
            declaration(P::Width, px(400.0)),
            declaration(P::Height, px(34.0)),
        ]);
        let mut grid = element("contained", "div", vec![sm::Node::Element(wide)]);
        grid.style.extend([
            declaration(P::Display, keyword("grid")),
            declaration(P::GridAutoFlow, keyword("column")),
        ]);
        let left = if in_flex {
            let mut sibling = element("sibling", "div", vec![]);
            sibling.style.extend([
                declaration(P::Width, px(72.0)),
                declaration(P::Height, px(10.0)),
            ]);
            let mut stack = element(
                "stack",
                "div",
                vec![sm::Node::Element(grid), sm::Node::Element(sibling)],
            );
            stack.style.extend([
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword("column")),
            ]);
            stack
        } else {
            grid.style.extend([
                declaration(P::MinWidth, px(40.0)),
                declaration(P::PaddingStart, px(3.0)),
                declaration(P::PaddingEnd, px(5.0)),
                declaration(P::PaddingTop, px(2.0)),
                declaration(P::PaddingBottom, px(4.0)),
            ]);
            grid
        };
        let mut root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(left),
                sm::Node::Element(element("right", "div", vec![])),
            ],
        );
        root.style.extend([
            declaration(P::Display, keyword("grid")),
            declaration(P::Width, px(300.0)),
            declaration(
                P::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![
                        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
                        sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                    ],
                },
            ),
        ]);
        root
    }

    fn contained_layout(root: sm::Element, ids: &[&str]) -> (BoxTree, LayoutFacts) {
        let input = LayoutInput {
            component: "component".to_owned(),
            width: 500.0,
            height: 500.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        layout_model_with_inline_containment(
            &test_model(root),
            &input,
            &mut DeterministicTextMeasurer::default(),
            &ids.iter().map(|s| s.to_string()).collect(),
        )
        .expect("contained layout")
    }

    #[test]
    fn inline_containment_flex_column_sizes_to_sibling_and_retains_block_height() {
        let root = contained_grid_case(true);
        let normal = layout_test_tree(root.clone());
        assert_eq!(box_by_id(&normal, "right").x, 400.0);
        let (tree, facts) = contained_layout(root, &["contained"]);
        assert!(facts["contained"].inline_size_contained);
        assert_eq!(box_by_id(&tree, "right").x, 72.0);
        assert_eq!(box_by_id(&tree, "wide").width, 400.0);
        assert_eq!(box_by_id(&tree, "contained").width, 72.0);
        assert_eq!(box_by_id(&tree, "contained").height, 34.0);
        assert_eq!(box_by_id(&tree, "sibling").y, 34.0);
        assert_eq!(tree.root.height, 44.0);
    }

    #[test]
    fn inline_containment_grid_track_keeps_padding_and_minimum_without_clipping_content() {
        let (tree, facts) = contained_layout(contained_grid_case(false), &["contained"]);
        assert!(facts["contained"].inline_size_contained);
        let grid = box_by_id(&tree, "contained");
        assert_eq!((grid.width, grid.height), (48.0, 40.0));
        let wide = box_by_id(&tree, "wide");
        assert_eq!(
            (wide.x, wide.y, wide.width, wide.height),
            (3.0, 2.0, 400.0, 34.0)
        );
        assert_eq!(box_by_id(&tree, "right").x, 48.0);
        assert_eq!(tree.root.height, 40.0);
        assert_eq!(grid.children.len(), 1);
    }

    #[test]
    fn inline_containment_percentage_child_uses_the_final_stretched_grid() {
        use sm::StyleProperty as P;
        for width in [94.0, 218.0] {
            let mut root = contained_grid_case(false);
            root.style.extend([
                declaration(P::GridTemplateColumns, fixed_grid_tracks(&[width, 40.0])),
                declaration(P::GridTemplateRows, fixed_grid_tracks(&[60.0])),
            ]);
            let sm::Node::Element(grid) = &mut root.children[0] else {
                panic!("grid")
            };
            let sm::Node::Element(child) = &mut grid.children[0] else {
                panic!("child")
            };
            child.style = vec![
                declaration(P::Width, length(100.0, sm::LengthUnit::Percent)),
                declaration(P::Height, length(100.0, sm::LengthUnit::Percent)),
            ];
            let (tree, facts) = contained_layout(root, &["contained"]);
            assert!(facts["contained"].inline_size_contained);
            let child = box_by_id(&tree, "wide");
            assert_eq!((child.width, child.height), (width - 8.0, 54.0));
        }
    }

    #[test]
    fn inline_containment_empty_contents_are_distinct_from_unmeasured_text() {
        for empty in [true, false] {
            let mut root = contained_grid_case(false);
            let sm::Node::Element(grid) = &mut root.children[0] else {
                panic!("grid")
            };
            grid.children = if empty {
                vec![sm::Node::Element(displayed(
                    element("empty", "div", vec![]),
                    "contents",
                ))]
            } else {
                vec![text("label", "Text")]
            };
            let (tree, facts) = contained_layout(root.clone(), &["contained"]);
            assert_eq!(facts["contained"].inline_size_contained, empty);
            assert_eq!(tree, layout_test_tree(root));
        }
    }

    #[test]
    fn inline_containment_unsupported_boundaries_retain_ordinary_layout() {
        use sm::StyleProperty as P;
        for mode in ["nested", "baseline", "ratio", "fixed", "absolute"] {
            let mut root = contained_grid_case(false);
            let sm::Node::Element(grid) = &mut root.children[0] else {
                panic!("grid")
            };
            let sm::Node::Element(child) = &mut grid.children[0] else {
                panic!("child")
            };
            let mut ids = vec!["contained"];
            match mode {
                "nested" => {
                    child.style.push(declaration(P::Display, keyword("grid")));
                    ids.push("wide");
                }
                "baseline" => root
                    .style
                    .push(declaration(P::AlignItems, keyword("baseline"))),
                "ratio" => grid.style.push(declaration(
                    P::AspectRatio,
                    sm::StyleValue::Number { value: 1.5 },
                )),
                _ => child.style.push(declaration(P::Position, keyword(mode))),
            }
            let normal = layout_test_tree(root.clone());
            let (tree, facts) = contained_layout(root, &ids);
            assert_eq!(tree, normal, "{mode}");
            assert!(!facts["contained"].inline_size_contained, "{mode}");
        }
    }

    #[test]
    fn content_stretch_distributes_grid_space_but_keeps_flex_main_start() {
        use sm::StyleProperty as P;
        let mut grid = test_grid(&["a", "b"]);
        grid.style.extend([
            declaration(P::GridAutoFlow, keyword("column")),
            declaration(P::JustifyContent, keyword("stretch")),
        ]);
        let tree = layout_test_tree(grid);
        assert_eq!(box_by_id(&tree, "a").width, 150.0);
        assert_eq!(box_by_id(&tree, "b").x, 150.0);
        for (direction, x, y) in [
            ("row", 0., 0.),
            ("row-reverse", 160., 0.),
            ("column", 0., 0.),
            ("column-reverse", 0., 80.),
        ] {
            let mut child = element("item", "div", vec![]);
            child.style.extend([
                declaration(P::Width, px(40.)),
                declaration(P::Height, px(20.)),
            ]);
            let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
            parent.style.extend([
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword(direction)),
                declaration(P::Width, px(200.)),
                declaration(P::Height, px(100.)),
                declaration(P::JustifyContent, keyword("stretch")),
            ]);
            let tree = layout_test_tree(parent);
            let item = box_by_id(&tree, "item");
            assert_eq!(
                (item.x, item.y, item.width, item.height),
                (x, y, 40., 20.),
                "{direction}"
            );

            let mut text = sized_text_root("text", "aa", 100.);
            text.style.extend([
                declaration(P::Display, keyword("inline-flex")),
                declaration(P::Direction, keyword(direction)),
                declaration(P::Height, px(40.)),
                declaration(P::LineHeight, px(20.)),
                declaration(P::JustifyContent, keyword("stretch")),
            ]);
            let tree = layout_test_tree(text);
            let line = &box_by_id(&tree, "text").text_lines[0];
            let left = if direction == "row-reverse" { 89.6 } else { 0. };
            let top = if direction == "column-reverse" {
                20.
            } else {
                0.
            };
            assert!(
                (line.x - left).abs() < 0.01 && (line.y - top).abs() < 0.01,
                "{direction} {line:?}"
            );
        }
    }

    #[test]
    fn grid_auto_flow_alone_switches_from_one_full_column_to_two_auto_columns() {
        let mut grid = test_grid(&["a", "b"]);
        let original = layout_test_tree(grid.clone());
        assert_eq!(box_by_id(&original, "a").width, 300.0);
        assert_eq!(box_by_id(&original, "b").x, 0.0);

        grid.style.push(declaration(
            sm::StyleProperty::GridAutoFlow,
            keyword("column"),
        ));
        let columns = layout_test_tree(grid);
        assert_eq!(box_by_id(&columns, "a").width, 150.0);
        assert_eq!(box_by_id(&columns, "b").x, 150.0);
    }

    #[test]
    fn grid_auto_column_flow_starts_with_the_first_implicit_track() {
        let mut grid = test_grid(&["a", "b", "c"]);
        grid.style.extend([
            declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
            declaration(
                sm::StyleProperty::GridAutoColumns,
                fixed_grid_tracks(&[24.0, 40.0]),
            ),
            declaration(sm::StyleProperty::ColumnGap, px(6.0)),
        ]);
        let tree = layout_test_tree(grid);
        for (id, x, width) in [("a", 0.0, 24.0), ("b", 30.0, 40.0), ("c", 76.0, 24.0)] {
            let item = box_by_id(&tree, id);
            assert_eq!((item.x, item.y, item.width), (x, 0.0, width), "{id}");
        }
    }

    #[test]
    fn grid_auto_column_flow_wraps_at_explicit_rows_and_keeps_explicit_columns() {
        let mut grid = test_grid(&["a", "b", "c", "d", "e"]);
        grid.style.extend([
            declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
            declaration(
                sm::StyleProperty::GridTemplateRows,
                fixed_grid_tracks(&[10.0, 20.0]),
            ),
            declaration(
                sm::StyleProperty::GridTemplateColumns,
                fixed_grid_tracks(&[15.0]),
            ),
            declaration(
                sm::StyleProperty::GridAutoColumns,
                fixed_grid_tracks(&[24.0, 40.0]),
            ),
        ]);
        let tree = layout_test_tree(grid);
        for (id, x, y, width) in [
            ("a", 0.0, 0.0, 15.0),
            ("b", 0.0, 10.0, 15.0),
            ("c", 15.0, 0.0, 24.0),
            ("e", 39.0, 0.0, 40.0),
        ] {
            let item = box_by_id(&tree, id);
            assert_eq!((item.x, item.y, item.width), (x, y, width), "{id}");
        }
    }

    #[test]
    fn grid_auto_row_flow_respects_spans_and_cycles_implicit_rows() {
        let mut grid = test_grid(&["wide", "a", "b", "c"]);
        let sm::Node::Element(wide) = &mut grid.children[0] else {
            panic!("expected grid item")
        };
        wide.style.push(declaration(
            sm::StyleProperty::GridColumnSpan,
            sm::StyleValue::Number { value: 2.0 },
        ));
        grid.style.extend([
            declaration(sm::StyleProperty::GridAutoFlow, keyword("row")),
            declaration(
                sm::StyleProperty::GridTemplateColumns,
                fixed_grid_tracks(&[50.0, 70.0]),
            ),
            declaration(
                sm::StyleProperty::GridAutoRows,
                fixed_grid_tracks(&[18.0, 30.0]),
            ),
            declaration(sm::StyleProperty::Gap, px(4.0)),
        ]);
        let tree = layout_test_tree(grid);
        let wide = box_by_id(&tree, "wide");
        assert_eq!((wide.width, wide.height), (124.0, 18.0));
        let b = box_by_id(&tree, "b");
        assert_eq!((b.x, b.y, b.height), (54.0, 22.0, 30.0));
        let c = box_by_id(&tree, "c");
        assert_eq!((c.x, c.y, c.height), (0.0, 56.0, 18.0));
    }

    #[test]
    fn grid_auto_intrinsic_columns_use_content_width_before_the_next_item() {
        let mut grid = test_grid(&["a", "b"]);
        let sm::Node::Element(first) = &mut grid.children[0] else {
            panic!("expected grid item")
        };
        first
            .style
            .push(declaration(sm::StyleProperty::Width, px(48.0)));
        grid.style.extend([
            declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
            declaration(
                sm::StyleProperty::GridAutoColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent)],
                },
            ),
            declaration(sm::StyleProperty::Gap, px(10.0)),
        ]);
        let tree = layout_test_tree(grid);
        assert_eq!(box_by_id(&tree, "b").x, 58.0);
    }

    #[test]
    fn grid_auto_unknown_winners_keep_evidence_without_reusing_overridden_values() {
        let mut grid = test_grid(&["a", "b"]);
        grid.style.extend([
            declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
            declaration(
                sm::StyleProperty::GridAutoFlow,
                sm::StyleValue::Unresolved {
                    text: "dense".to_owned(),
                    reason: "unsupported flow".to_owned(),
                    refinement: None,
                },
            ),
            declaration(
                sm::StyleProperty::GridAutoColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![sm::GridTrack::Length(sm::Length {
                        value: 3.0,
                        unit: sm::LengthUnit::Ex,
                    })],
                },
            ),
            declaration(sm::StyleProperty::GridAutoRows, fixed_grid_tracks(&[18.0])),
        ]);
        let tree = layout_test_tree(grid);
        let grid = box_by_id(&tree, "grid");
        assert!(
            grid.unresolved
                .iter()
                .any(|s| s == "gridAutoFlow: unsupported flow")
        );
        assert!(
            grid.unresolved
                .iter()
                .any(|s| s == "gridAutoColumns: font metric font-relative is unknown")
        );
        assert_eq!(box_by_id(&tree, "b").y, 18.0);
    }

    #[test]
    fn grid_span_two_places_wide_and_narrow_items_in_three_tracks() {
        let mut wide = element("wide", "div", Vec::new());
        wide.style.extend([
            declaration(sm::StyleProperty::GridColumnStart, keyword("span 2")),
            declaration(sm::StyleProperty::GridColumnEnd, keyword("span 2")),
            declaration(
                sm::StyleProperty::GridColumnSpan,
                sm::StyleValue::Number { value: 2.0 },
            ),
        ]);
        let narrow = element("narrow", "div", Vec::new());
        let track = || {
            sm::GridTrack::MinMax(sm::MinMaxTrack {
                min: Box::new(sm::GridTrack::Length(sm::Length {
                    value: 0.0,
                    unit: sm::LengthUnit::Px,
                })),
                max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 })),
            })
        };
        let mut grid = element(
            "grid",
            "div",
            vec![sm::Node::Element(wide), sm::Node::Element(narrow)],
        );
        grid.style.extend([
            declaration(sm::StyleProperty::Display, keyword("grid")),
            declaration(sm::StyleProperty::Width, px(632.0)),
            declaration(
                sm::StyleProperty::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![track(), track(), track()],
                },
            ),
            declaration(sm::StyleProperty::Gap, px(16.0)),
        ]);
        let tree = layout_test_tree(grid);
        let wide_box = box_by_id(&tree, "wide");
        let narrow_box = box_by_id(&tree, "narrow");
        assert!((wide_box.width - 416.0).abs() < 0.01, "{wide_box:?}");
        assert!((narrow_box.width - 200.0).abs() < 0.01, "{narrow_box:?}");
        assert!((narrow_box.x - 432.0).abs() < 0.01, "{narrow_box:?}");
    }

    #[test]
    fn svg_child_boxes_use_view_box_scaled_shape_geometry() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let mut circle = element("circle", "circle", Vec::new());
        circle.props.insert("cx".to_owned(), literal("12"));
        circle.props.insert("cy".to_owned(), literal("12"));
        circle.props.insert("r".to_owned(), literal("8.75"));
        let mut svg = element("svg", "svg", vec![sm::Node::Element(circle)]);
        svg.props.insert("viewBox".to_owned(), literal("0 0 24 24"));
        svg.style
            .push(declaration(sm::StyleProperty::Display, keyword("block")));
        svg.style
            .push(declaration(sm::StyleProperty::Width, px(22.0)));
        svg.style
            .push(declaration(sm::StyleProperty::Height, px(22.0)));
        let root = element("root", "main", vec![sm::Node::Element(svg)]);
        let tree = layout_test_tree(root);
        let circle_box = box_by_id(&tree, "circle");
        let scale = 22.0 / 24.0;
        assert!((circle_box.x - (12.0 - 8.75) * scale).abs() < 0.001);
        assert!((circle_box.y - (12.0 - 8.75) * scale).abs() < 0.001);
        assert!((circle_box.width - 17.5 * scale).abs() < 0.001);
        assert!((circle_box.height - 17.5 * scale).abs() < 0.001);
    }

    #[test]
    fn svg_path_bounds_follow_relative_lucide_commands() {
        assert_eq!(svg_path_bounds("m6 9 6 6 6-6"), Some((6.0, 9.0, 12.0, 6.0)));
    }

    #[test]
    fn ratio_flex_item_supplies_the_percentage_child_height() {
        use sm::StyleProperty as P;
        let percent = |value| length(value, sm::LengthUnit::Percent);
        for (width, ratio, align, expected) in [
            (326.0, 1.0, "center", 158.0),
            (406.0, 1.0, "center", 192.0),
            (326.0, 2.0, "start", 79.0),
            (326.0, 1.0, "stretch", 50.0),
        ] {
            let mut child = element("child", "div", vec![]);
            child.style.extend([
                declaration(P::Width, percent(100.0)),
                declaration(P::Height, percent(100.0)),
            ]);
            let mut frame = displayed(
                element("frame", "div", vec![sm::Node::Element(child)]),
                "flex",
            );
            frame.style.extend([
                declaration(P::AspectRatio, sm::StyleValue::Number { value: ratio }),
                declaration(P::MaxHeight, px(192.0)),
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                declaration(P::FlexBasis, percent(0.0)),
            ]);
            let mut label = element("label", "div", vec![]);
            label.style.extend([
                declaration(P::Width, px(168.0)),
                declaration(P::Height, px(50.0)),
            ]);
            let mut row = displayed(
                element(
                    "row",
                    "div",
                    vec![sm::Node::Element(frame), sm::Node::Element(label)],
                ),
                "flex",
            );
            row.style.extend([
                declaration(P::Width, px(width)),
                declaration(P::AlignItems, keyword(align)),
            ]);
            let tree = layout_test_tree(row);
            for id in ["frame", "child"] {
                let b = box_by_id(&tree, id);
                assert!((b.width - (width - 168.0)).abs() < 0.01, "{id}: {b:?}");
                assert!((b.height - expected).abs() < 0.01, "{id}: {b:?}");
            }
        }
    }

    #[test]
    fn block_ratio_minimum_keeps_other_sizing_contexts_intact() {
        let mut item = Style {
            aspect_ratio: Some(2.0),
            ..Style::default()
        };
        item.size.width = Dimension::percent(1.0);
        item.min_size.height = LengthPercentageAuto::length(90.0);
        for (context, display, tag) in [
            (ItemContext::FlexRow, "block", "div"),
            (ItemContext::OtherItem, "flex", "div"),
            (ItemContext::Flow, "block", "svg"),
            (ItemContext::Flow, "grid", "img"),
            (ItemContext::Flow, "inline-block", "div"),
        ] {
            let mut test = item.clone();
            context.resolve_block_minimum(&mut test, display, tag);
            assert!(test.min_size.width.is_auto());
        }
        for position in [Position::Absolute, Position::Fixed] {
            let mut test = item.clone();
            test.position = position;
            ItemContext::Flow.resolve_block_minimum(&mut test, "block", "div");
            assert!(test.min_size.width.is_auto());
        }
        item.size.width = Dimension::auto();
        ItemContext::Flow.resolve_block_minimum(&mut item, "block", "div");
        assert!(item.min_size.width.is_auto());
    }

    #[test]
    fn block_minimum_height_does_not_widen_a_specified_ratio_box() {
        use sm::StyleProperty as P;
        let full = || length(100.0, sm::LengthUnit::Percent);
        for display in ["flex", "block", "grid"] {
            for (width, minimum, expected_width, expected_height) in [
                (full(), None, 120.0, 90.0),
                (px(100.0), None, 100.0, 90.0),
                (full(), Some(150.0), 150.0, 90.0),
                (px(240.0), None, 240.0, 120.0),
            ] {
                let mut inner = element("inner", "div", vec![]);
                inner.style.extend([
                    declaration(P::Display, keyword("block")),
                    declaration(P::Width, full()),
                    declaration(P::Height, full()),
                ]);
                let mut frame = element("frame", "div", vec![sm::Node::Element(inner)]);
                frame.style.extend([
                    declaration(P::Display, keyword(display)),
                    declaration(P::Width, width),
                    declaration(P::Height, full()),
                    declaration(P::MinHeight, px(90.0)),
                    declaration(P::AspectRatio, sm::StyleValue::Number { value: 2.0 }),
                ]);
                if let Some(minimum) = minimum {
                    frame.style.push(declaration(P::MinWidth, px(minimum)));
                }
                let mut parent = element("parent", "div", vec![sm::Node::Element(frame)]);
                parent.style.extend([
                    declaration(P::Display, keyword("block")),
                    declaration(P::Width, px(120.0)),
                ]);
                let mut root = element("root", "div", vec![sm::Node::Element(parent)]);
                root.style.push(declaration(P::Display, keyword("block")));
                let tree = layout_test_tree(root);
                for id in ["frame", "inner"] {
                    let b = box_by_id(&tree, id);
                    assert!(
                        (b.width - expected_width).abs() < 0.01,
                        "{display} {id} width {} expected {expected_width}",
                        b.width
                    );
                    assert!(
                        (b.height - expected_height).abs() < 0.01,
                        "{display} {id} height {} expected {expected_height}",
                        b.height
                    );
                }
            }
        }
    }

    #[test]
    fn explicit_aspect_ratio_sizes_the_automatic_cross_axis() {
        let mut frame = element("frame", "div", Vec::new());
        frame.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, px(200.0)),
            declaration(
                sm::StyleProperty::AspectRatio,
                sm::StyleValue::Number { value: 2.0 },
            ),
        ]);
        let tree = layout_test_tree(frame);
        let frame_box = box_by_id(&tree, "frame");
        assert!((frame_box.width - 200.0).abs() < 0.01, "{frame_box:?}");
        assert!((frame_box.height - 100.0).abs() < 0.01, "{frame_box:?}");
    }

    #[test]
    fn mixed_percentage_calc_evaluates_against_a_definite_basis() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        assert_eq!(
            parse_calc_length("calc(100% - 1.5rem)", env, 16.0, 200.0),
            Some(176.0)
        );
        assert_eq!(
            parse_calc_length("calc((100% - 20px) / 2)", env, 16.0, 200.0),
            Some(90.0)
        );
        assert_eq!(
            parse_calc_length("calc(min(100%, 150px) - 10px)", env, 16.0, 200.0),
            Some(140.0)
        );
        assert_eq!(
            parse_calc_length("calc(-3em + 100vh)", env, 16.0, 0.0),
            Some(452.0)
        );
        assert_eq!(
            parse_calc_length("calc(100%-1.5rem)", env, 16.0, 200.0),
            None
        );
    }

    #[test]
    fn absolute_child_percentage_calc_resolves_after_containing_block_layout() {
        let mut parent = element("parent", "div", Vec::new());
        parent.style.extend([
            declaration(sm::StyleProperty::Position, keyword("relative")),
            declaration(sm::StyleProperty::Width, px(400.0)),
            declaration(sm::StyleProperty::Height, px(300.0)),
        ]);
        let mut child = element("child", "div", Vec::new());
        child.style.extend([
            declaration(sm::StyleProperty::Position, keyword("absolute")),
            declaration(sm::StyleProperty::Width, px(500.0)),
            declaration(
                sm::StyleProperty::MaxWidth,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(100% - 1.5rem)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        parent.children.push(sm::Node::Element(child));
        let tree = layout_test_tree(parent);
        let child_box = box_by_id(&tree, "child");
        assert!((child_box.width - 376.0).abs() < 0.01, "{child_box:?}");
        assert!(child_box.unresolved.is_empty(), "{child_box:?}");
    }

    #[test]
    fn absolute_percentage_calc_stays_unresolved_when_containing_width_is_unproven() {
        let mut parent = element("parent", "div", Vec::new());
        parent.style.extend([
            declaration(sm::StyleProperty::Position, keyword("relative")),
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved width".to_owned(),
                    text: "var(--missing-width)".to_owned(),
                    refinement: None,
                },
            ),
            declaration(sm::StyleProperty::Height, px(300.0)),
        ]);
        let mut child = element("child", "div", Vec::new());
        child.style.extend([
            declaration(sm::StyleProperty::Position, keyword("absolute")),
            declaration(sm::StyleProperty::Width, px(500.0)),
            declaration(
                sm::StyleProperty::MaxWidth,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(100% - 1.5rem)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        parent.children.push(sm::Node::Element(child));
        let tree = layout_test_tree(parent);
        let child_box = box_by_id(&tree, "child");
        assert!(
            child_box
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("maxWidth:")),
            "{child_box:?}"
        );
    }

    fn flow_calc(text: &str) -> sm::StyleValue {
        sm::StyleValue::Unresolved {
            reason: sm::PENDING_CSS_CALCULATION.into(),
            text: text.into(),
            refinement: None,
        }
    }

    #[test]
    fn flow_height_uses_constrained_content_box_before_laying_out_descendants() {
        use sm::StyleProperty as P;
        for (sizing, min, max, expected) in [
            ("border-box", 0.0, 100.0, 24.0),
            ("content-box", 0.0, 100.0, 31.0),
            ("border-box", 40.0, 100.0, 32.0),
            ("border-box", 0.0, 30.0, 22.0),
            ("border-box", 36.0, 30.0, 28.0),
            ("border-box", 0.0, 5.0, 0.0),
        ] {
            let mut inner = element("inner", "div", vec![]);
            inner
                .style
                .push(declaration(P::Height, flow_calc("calc(50% + 1px)")));
            let mut child = element("child", "div", vec![sm::Node::Element(inner)]);
            child
                .style
                .push(declaration(P::Height, flow_calc("calc(100% - 1px)")));
            let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
            parent.style.extend([
                declaration(P::BoxSizing, keyword(sizing)),
                declaration(P::Height, px(32.0)),
                declaration(P::MinHeight, px(min)),
                declaration(P::MaxHeight, px(max)),
                declaration(P::PaddingTop, px(3.0)),
                declaration(P::PaddingBottom, px(3.0)),
                declaration(P::BorderBottomWidth, px(1.0)),
            ]);
            let tree = layout_test_tree(parent);
            for (id, h) in [("child", expected), ("inner", expected * 0.5 + 1.0)] {
                let node = box_by_id(&tree, id);
                assert!(
                    node.unresolved.is_empty() && (node.height - h).abs() < 0.01,
                    "{sizing} {min} {max} {id}: {node:?}"
                );
            }
        }
    }

    #[test]
    fn flow_height_rejects_unproven_bases_and_unknown_cascade_values() {
        use sm::StyleProperty as P;
        let relative_clamp = sm::StyleValue::Clamp {
            min: sm::Length {
                value: 10.0,
                unit: sm::LengthUnit::Px,
            },
            preferred: sm::Length {
                value: 50.0,
                unit: sm::LengthUnit::Percent,
            },
            max: sm::Length {
                value: 80.0,
                unit: sm::LengthUnit::Px,
            },
        };
        for (height, extra, child) in [
            (relative_clamp.clone(), None, flow_calc("calc(100% - 1px)")),
            (
                px(50.0),
                Some(declaration(P::MaxHeight, relative_clamp.clone())),
                flow_calc("calc(100% - 1px)"),
            ),
            (
                px(50.0),
                Some(declaration(P::PaddingBottom, relative_clamp)),
                flow_calc("calc(100% - 1px)"),
            ),
            (keyword("auto"), None, flow_calc("calc(100% - 1px)")),
            (keyword("auto"), None, flow_calc("calc(max(100%, 24px))")),
            (
                length(80.0, sm::LengthUnit::Percent),
                None,
                flow_calc("calc(100% - 1px)"),
            ),
            (
                px(50.0),
                Some(declaration(
                    P::PaddingTop,
                    length(10.0, sm::LengthUnit::Percent),
                )),
                flow_calc("calc(100% - 1px)"),
            ),
            (
                px(50.0),
                Some(declaration(
                    P::MaxHeight,
                    length(75.0, sm::LengthUnit::Percent),
                )),
                flow_calc("calc(100% - 1px)"),
            ),
            (
                px(50.0),
                Some(declaration(
                    P::BorderBottomWidth,
                    flow_calc("calc(var(--gap))"),
                )),
                flow_calc("calc(100% - 1px)"),
            ),
            (px(50.0), None, flow_calc("calc(100% - var(--gap))")),
            (
                px(50.0),
                None,
                sm::StyleValue::Unresolved {
                    reason: "unproven cascade".into(),
                    text: "calc(100% - 1px)".into(),
                    refinement: None,
                },
            ),
        ] {
            let mut item = element("item", "div", vec![]);
            item.style.push(declaration(P::Height, child));
            let mut parent = element("parent", "div", vec![sm::Node::Element(item)]);
            parent.style.extend([
                declaration(P::Height, height),
                declaration(P::BoxSizing, keyword("border-box")),
            ]);
            parent.style.extend(extra);
            let tree = layout_test_tree(parent);
            let node = box_by_id(&tree, "item");
            assert!(
                node.unresolved.iter().any(|e| e.starts_with("height:")),
                "{node:?}"
            );
        }
    }

    #[test]
    fn flow_height_does_not_use_a_flex_items_provisional_main_size() {
        use sm::StyleProperty as P;
        for direction in ["row", "column", "column-reverse"] {
            let mut item = element("item", "div", vec![]);
            item.style
                .push(declaration(P::Height, flow_calc("calc(100% - 1px)")));
            let mut parent = displayed(
                element("parent", "div", vec![sm::Node::Element(item)]),
                "inline-flex",
            );
            parent.style.push(declaration(P::Height, px(40.0)));
            let mut outer = displayed(
                element("outer", "div", vec![sm::Node::Element(parent)]),
                "flex",
            );
            outer.style.extend([
                declaration(P::Height, px(20.0)),
                declaration(P::Direction, keyword(direction)),
            ]);
            let tree = layout_test_tree(outer);
            let node = box_by_id(&tree, "item");
            if direction == "row" {
                assert!(
                    node.unresolved.is_empty() && (node.height - 39.0).abs() < 0.01,
                    "{node:?}"
                );
            } else {
                assert!(
                    node.unresolved.iter().any(|e| e.starts_with("height:")),
                    "{node:?}"
                );
            }
        }
    }

    /// The #1521 shape: an atomic flex item whose height is `calc(<percentage> - <length>)`
    /// inside an atomic container that sits in a line box. `wrap_item` puts the item in a
    /// span so it is not a direct child of the container.
    fn atomic_percentage_calc_tree(
        container: Vec<sm::StyleDeclaration>,
        item: Vec<sm::StyleDeclaration>,
        wrap_item: bool,
    ) -> sm::Element {
        use sm::StyleProperty as P;
        let mut probe = displayed(
            element("probe", "button", vec![text("probe-text", "A")]),
            "inline-flex",
        );
        probe.style.extend([
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
            declaration(P::BoxSizing, keyword("border-box")),
        ]);
        probe.style.extend(item);
        let probe = if wrap_item {
            element("wrapper", "span", vec![sm::Node::Element(probe)])
        } else {
            probe
        };
        let mut parent = element("parent", "div", vec![sm::Node::Element(probe)]);
        parent.style.extend(container);
        element(
            "line",
            "div",
            vec![sm::Node::Element(parent), text("after", "next")],
        )
    }

    fn definite_flex_container() -> Vec<sm::StyleDeclaration> {
        use sm::StyleProperty as P;
        vec![
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Height, px(36.0)),
            declaration(P::PaddingTop, px(3.0)),
            declaration(P::PaddingBottom, px(3.0)),
            declaration(P::BoxSizing, keyword("border-box")),
        ]
    }

    #[test]
    fn atomic_flex_item_explicit_height_is_not_the_text_line_height() {
        use sm::StyleProperty as P;
        // Chrome answers 29px for the explicit border-box height and places the item at
        // the container's 3px content edge. The inline token's text line height is only a
        // measurement input, never a replacement for the specified size.
        let tree = layout_test_tree(atomic_percentage_calc_tree(
            definite_flex_container(),
            vec![declaration(P::Height, px(29.0))],
            false,
        ));
        let parent = box_by_id(&tree, "parent");
        let probe = box_by_id(&tree, "probe");
        assert!(
            probe.unresolved.is_empty()
                && (probe.height - 29.0).abs() < 0.01
                && (probe.y - parent.y - 3.0).abs() < 0.01
                && parent.padding.top == 3.0
                && parent.padding.bottom == 3.0,
            "{probe:?} in {parent:?}"
        );
    }

    #[test]
    fn inline_percentage_padding_and_inline_table_keep_unresolved_evidence() {
        use sm::StyleProperty as P;
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let mut span = element("span", "span", vec![text("span-text", "x")]);
        span.style.extend([
            declaration(P::Display, keyword("inline")),
            declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Percent)),
        ]);
        let mut icon = element("icon", "svg", Vec::new());
        icon.props.insert("width".to_owned(), literal("16"));
        icon.props.insert("height".to_owned(), literal("16"));
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 16 16"));
        icon.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::PaddingTop, length(10.0, sm::LengthUnit::Percent)),
        ]);
        let mut table = element("table", "div", vec![text("table-text", "x")]);
        table
            .style
            .push(declaration(P::Display, keyword("inline-table")));
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(span),
                sm::Node::Element(icon),
                sm::Node::Element(table),
            ],
        );
        let tree = layout_test_tree(root);
        for id in ["span", "icon"] {
            let node = box_by_id(&tree, id);
            assert!(
                node.unresolved.iter().any(|entry| {
                    entry == "padding: percentage padding in inline content is not proven"
                }),
                "{id}: {node:?}"
            );
        }
        let table = box_by_id(&tree, "table");
        assert!(
            table
                .unresolved
                .iter()
                .any(|entry| { entry == "display: inline-table layout is not proven" }),
            "{table:?}"
        );
    }

    fn atomic_input_line(container: sm::Element) -> sm::Element {
        element(
            "line",
            "div",
            vec![sm::Node::Element(container), text("after", "next")],
        )
    }

    fn atomic_input_child(id: &str, style: Vec<sm::StyleDeclaration>) -> sm::Element {
        let mut child = element(id, "div", Vec::new());
        child.style.extend(style);
        child
    }

    #[test]
    fn atomic_inline_child_specified_width_is_honored() {
        use sm::StyleProperty as P;
        for display in ["inline-flex", "inline-block"] {
            let child = atomic_input_child(
                "probe",
                vec![
                    declaration(P::Width, px(42.0)),
                    declaration(P::Height, px(20.0)),
                ],
            );
            let mut container = element("container", "div", vec![sm::Node::Element(child)]);
            container
                .style
                .push(declaration(P::Display, keyword(display)));
            let tree = layout_test_tree(atomic_input_line(container));
            let probe = box_by_id(&tree, "probe");
            let container = box_by_id(&tree, "container");
            assert!(
                probe.unresolved.is_empty()
                    && (probe.width - 42.0).abs() < 0.01
                    && (probe.height - 20.0).abs() < 0.01
                    && (container.width - 42.0).abs() < 0.01
                    && (container.height - 20.0).abs() < 0.01,
                "{display}: {probe:?} in {container:?}"
            );
        }
    }

    #[test]
    fn nested_atomic_inline_boxes_use_independent_layouts() {
        use sm::StyleProperty as P;
        let innermost = atomic_input_child(
            "innermost",
            vec![
                declaration(P::Width, px(30.0)),
                declaration(P::Height, px(20.0)),
            ],
        );
        let mut inner = element("inner", "span", vec![sm::Node::Element(innermost)]);
        inner
            .style
            .push(declaration(P::Display, keyword("inline-block")));
        let mut outer = element("outer", "span", vec![sm::Node::Element(inner)]);
        outer
            .style
            .push(declaration(P::Display, keyword("inline-block")));
        let tree = layout_test_tree(atomic_input_line(outer));
        let outer_box = box_by_id(&tree, "outer");
        let inner_box = box_by_id(&tree, "inner");
        let innermost_box = box_by_id(&tree, "innermost");
        assert!(
            outer_box.unresolved.is_empty()
                && inner_box.unresolved.is_empty()
                && innermost_box.unresolved.is_empty()
                && (outer_box.width - 30.0).abs() < 0.01
                && (outer_box.height - 20.0).abs() < 0.01
                && (inner_box.width - 30.0).abs() < 0.01
                && (innermost_box.width - 30.0).abs() < 0.01,
            "{outer_box:?} {inner_box:?} {innermost_box:?}"
        );
    }

    #[test]
    fn atomic_inline_percentless_calc_width_is_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(5.0)),
                declaration(P::Height, px(9.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(
                P::Width,
                sm::StyleValue::Unresolved {
                    reason: sm::PENDING_CSS_CALCULATION.to_owned(),
                    text: "calc(10px + 20px)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let container = box_by_id(&tree, "container");
        assert!(
            container.unresolved.is_empty() && (container.width - 30.0).abs() < 0.01,
            "{container:?}"
        );
    }

    #[test]
    fn atomic_inline_percentless_calc_width_does_not_shrink_to_the_line() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(5.0)),
                declaration(P::Height, px(9.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(
                P::Width,
                sm::StyleValue::Unresolved {
                    reason: sm::PENDING_CSS_CALCULATION.to_owned(),
                    text: "calc(80px + 20px)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let mut line = atomic_input_line(container);
        line.style.push(declaration(P::Width, px(80.0)));
        let tree = layout_test_tree(line);
        let container = box_by_id(&tree, "container");
        assert!(
            container.unresolved.is_empty() && (container.width - 100.0).abs() < 0.01,
            "{container:?}"
        );
    }

    #[test]
    fn atomic_inline_percentless_calc_height_is_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(5.0)),
                declaration(P::Height, px(9.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(
                P::Height,
                sm::StyleValue::Unresolved {
                    reason: sm::PENDING_CSS_CALCULATION.to_owned(),
                    text: "calc(20px + 10px)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let container = box_by_id(&tree, "container");
        assert!(
            container.unresolved.is_empty() && (container.height - 30.0).abs() < 0.01,
            "{container:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_calc_width_stays_unknown() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(5.0)),
                declaration(P::Height, px(9.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(
                P::Width,
                sm::StyleValue::Unresolved {
                    reason: sm::PENDING_CSS_CALCULATION.to_owned(),
                    text: "calc(50% + 10px)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let mut line = atomic_input_line(container);
        line.style.push(declaration(P::Width, px(100.0)));
        let tree = layout_test_tree(line);
        let container = box_by_id(&tree, "container");
        assert!(
            container
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("width:")),
            "{container:?}"
        );
    }

    #[test]
    fn atomic_inline_child_percentage_sizes_use_the_atomic_content_box() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, length(50.0, sm::LengthUnit::Percent)),
                declaration(P::Height, length(50.0, sm::LengthUnit::Percent)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(100.0)),
            declaration(P::Height, px(50.0)),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 50.0).abs() < 0.01
                && (probe.height - 25.0).abs() < 0.01,
            "{probe:?}"
        );
    }

    #[test]
    fn atomic_inline_child_percentless_calc_sizes_are_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, flow_calc("calc(30px + 12px)")),
                declaration(P::Height, flow_calc("calc(10px + 10px)")),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::Display, keyword("inline-flex")));
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 42.0).abs() < 0.01
                && (probe.height - 20.0).abs() < 0.01,
            "{probe:?}"
        );
    }

    #[test]
    fn atomic_inline_shrink_to_fit_uses_the_containing_block_for_percentage_padding() {
        use sm::StyleProperty as P;
        // CSS2 §10.1 resolves percentage padding against the containing block's width.
        // That width is 100px here, so 10% + 10% leaves 80px of the shrink-to-fit
        // available inline size (CSS2 §10.3.9); the border box fills exactly 100px.
        let mut container = element(
            "container",
            "span",
            vec![text(
                "container-text",
                "aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa aaaaaa",
            )],
        );
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::PaddingStart, length(10.0, sm::LengthUnit::Percent)),
            declaration(P::PaddingEnd, length(10.0, sm::LengthUnit::Percent)),
        ]);
        let mut line = element("line", "div", vec![sm::Node::Element(container)]);
        line.style.push(declaration(P::Width, px(100.0)));
        let tree = layout_test_tree(line);
        let container = box_by_id(&tree, "container");
        assert!(
            container.unresolved.is_empty()
                && (container.width - 100.0).abs() < 0.01
                && (container.padding.left - 10.0).abs() < 0.01
                && (container.padding.right - 10.0).abs() < 0.01
                && container
                    .text_lines
                    .iter()
                    .all(|line| line.x + line.width <= 90.01),
            "{container:?}"
        );
    }

    #[test]
    fn atomic_inline_border_width_shorthand_does_not_expand_shrink_to_fit_width() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(10.0)),
                declaration(P::Height, px(20.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::BorderWidth, px(2.0)),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        let container = box_by_id(&tree, "container");
        assert!(
            probe.unresolved.is_empty()
                && container.unresolved.is_empty()
                && (container.width - 14.0).abs() < 0.01
                && (container.height - 24.0).abs() < 0.01
                && (probe.x - container.x - 2.0).abs() < 0.01
                && (probe.y - container.y - 2.0).abs() < 0.01,
            "{probe:?} in {container:?}"
        );
    }

    #[test]
    fn atomic_inline_child_minimum_sizes_are_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(20.0)),
                declaration(P::Height, px(10.0)),
                declaration(P::MinWidth, px(35.0)),
                declaration(P::MinHeight, px(25.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::Display, keyword("inline-flex")));
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 35.0).abs() < 0.01
                && (probe.height - 25.0).abs() < 0.01,
            "{probe:?}"
        );
    }

    #[test]
    fn atomic_inline_child_maximum_sizes_are_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(50.0)),
                declaration(P::Height, px(40.0)),
                declaration(P::MaxWidth, px(30.0)),
                declaration(P::MaxHeight, px(22.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::Display, keyword("inline-flex")));
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 30.0).abs() < 0.01
                && (probe.height - 22.0).abs() < 0.01,
            "{probe:?}"
        );
    }

    #[test]
    fn atomic_inline_child_margin_padding_and_border_are_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(20.0)),
                declaration(P::Height, px(10.0)),
                declaration(P::MarginStart, px(6.0)),
                declaration(P::MarginEnd, px(7.0)),
                declaration(P::MarginTop, px(8.0)),
                declaration(P::MarginBottom, px(9.0)),
                declaration(P::PaddingStart, px(2.0)),
                declaration(P::PaddingEnd, px(3.0)),
                declaration(P::PaddingTop, px(4.0)),
                declaration(P::PaddingBottom, px(5.0)),
                declaration(P::BorderLeftWidth, px(1.0)),
                declaration(P::BorderRightWidth, px(1.0)),
                declaration(P::BorderTopWidth, px(1.0)),
                declaration(P::BorderBottomWidth, px(1.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container
            .style
            .push(declaration(P::Display, keyword("inline-flex")));
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        let container = box_by_id(&tree, "container");
        // content-box width/height plus 7px horizontal and 11px vertical extras;
        // the flex container's content box is sized by the item's margin box.
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 27.0).abs() < 0.01
                && (probe.height - 21.0).abs() < 0.01
                && (probe.x - container.x - 6.0).abs() < 0.01
                && (probe.y - container.y - 8.0).abs() < 0.01
                && probe.padding.left == 2.0
                && probe.padding.right == 3.0
                && probe.padding.top == 4.0
                && probe.padding.bottom == 5.0
                && probe.border.left == 1.0
                && probe.border.top == 1.0
                && (container.width - 40.0).abs() < 0.01
                && (container.height - 38.0).abs() < 0.01,
            "{probe:?} in {container:?}"
        );
    }

    #[test]
    fn atomic_inline_row_flex_item_sizing_is_honored() {
        use sm::StyleProperty as P;
        let grow = atomic_input_child(
            "grow",
            vec![
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
                declaration(P::Height, px(10.0)),
            ],
        );
        let fixed = atomic_input_child(
            "fixed",
            vec![
                declaration(P::Width, px(20.0)),
                declaration(P::Height, px(10.0)),
            ],
        );
        let mut container = element(
            "container",
            "div",
            vec![sm::Node::Element(grow), sm::Node::Element(fixed)],
        );
        container.style.extend([
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Width, px(100.0)),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let grow = box_by_id(&tree, "grow");
        let fixed = box_by_id(&tree, "fixed");
        assert!(
            grow.unresolved.is_empty()
                && fixed.unresolved.is_empty()
                && (grow.width - 80.0).abs() < 0.01
                && (fixed.width - 20.0).abs() < 0.01
                && (fixed.x - grow.x - 80.0).abs() < 0.01,
            "{grow:?} and {fixed:?}"
        );
    }

    #[test]
    fn atomic_inline_column_flex_item_sizing_is_honored() {
        use sm::StyleProperty as P;
        let grow = atomic_input_child(
            "grow",
            vec![
                declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
                declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
                declaration(P::Width, px(10.0)),
            ],
        );
        let fixed = atomic_input_child(
            "fixed",
            vec![
                declaration(P::Width, px(10.0)),
                declaration(P::Height, px(30.0)),
            ],
        );
        let mut container = element(
            "container",
            "div",
            vec![sm::Node::Element(grow), sm::Node::Element(fixed)],
        );
        container.style.extend([
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Direction, keyword("column")),
            declaration(P::Height, px(100.0)),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let grow = box_by_id(&tree, "grow");
        let fixed = box_by_id(&tree, "fixed");
        assert!(
            grow.unresolved.is_empty()
                && fixed.unresolved.is_empty()
                && (grow.height - 70.0).abs() < 0.01
                && (fixed.height - 30.0).abs() < 0.01
                && (fixed.y - grow.y - 70.0).abs() < 0.01,
            "{grow:?} and {fixed:?}"
        );
    }

    #[test]
    fn atomic_inline_grid_item_size_is_honored() {
        use sm::StyleProperty as P;
        let child = atomic_input_child(
            "probe",
            vec![
                declaration(P::Width, px(40.0)),
                declaration(P::Height, px(20.0)),
            ],
        );
        let mut container = element("container", "div", vec![sm::Node::Element(child)]);
        container.style.extend([
            declaration(P::Display, keyword("inline-grid")),
            declaration(P::GridTemplateColumns, fixed_grid_tracks(&[50.0])),
            declaration(P::GridTemplateRows, fixed_grid_tracks(&[25.0])),
        ]);
        let tree = layout_test_tree(atomic_input_line(container));
        let probe = box_by_id(&tree, "probe");
        let container = box_by_id(&tree, "container");
        assert!(
            probe.unresolved.is_empty()
                && (probe.width - 40.0).abs() < 0.01
                && (probe.height - 20.0).abs() < 0.01
                && (container.width - 50.0).abs() < 0.01
                && (container.height - 25.0).abs() < 0.01,
            "{probe:?} in {container:?}"
        );
    }

    fn percentage_rule_text_metrics(element: &mut sm::Element) {
        use sm::StyleProperty as P;
        element.style.extend([
            declaration(P::FontSize, px(16.0)),
            declaration(P::LineHeight, px(24.0)),
        ]);
    }

    fn percentage_vertical_rule() -> sm::Element {
        use sm::StyleProperty as P;
        let mut rule = element("rule", "div", Vec::new());
        rule.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(1.0)),
            declaration(P::Height, length(100.0, sm::LengthUnit::Percent)),
            declaration(P::MinHeight, length(1.0, sm::LengthUnit::Em)),
            declaration(P::MarginStart, px(8.0)),
            declaration(P::MarginEnd, px(8.0)),
        ]);
        rule
    }

    fn padded_percentage_rule_item(extra: Vec<sm::StyleDeclaration>) -> sm::Element {
        use sm::StyleProperty as P;
        let mut item = element(
            "item",
            "div",
            vec![sm::Node::Element(percentage_vertical_rule())],
        );
        item.style.extend([
            declaration(P::PaddingTop, px(4.0)),
            declaration(P::PaddingBottom, px(4.0)),
        ]);
        item.style.extend(extra);
        item
    }

    fn percentage_rule_container(
        styles: Vec<sm::StyleDeclaration>,
        children: Vec<sm::Node>,
    ) -> sm::Element {
        let mut container = element("case", "div", children);
        percentage_rule_text_metrics(&mut container);
        container.style.extend(styles);
        container
    }

    fn layout_percentage_rule_case(container: sm::Element) -> BoxTree {
        layout_test_tree(element("root", "div", vec![sm::Node::Element(container)]))
    }

    #[test]
    fn atomic_inline_percentage_height_uses_specified_flex_and_grid_bases() {
        use sm::StyleProperty as P;

        // Chrome 158 at 16px/24px: the stretched row item is 40px high, so the
        // rule's 100% height is its 32px content box.
        let item = padded_percentage_rule_item(Vec::new());
        let mut sibling = element("sibling", "div", Vec::new());
        sibling.style.push(declaration(P::Height, px(40.0)));
        let container = percentage_rule_container(
            vec![declaration(P::Display, keyword("flex"))],
            vec![sm::Node::Element(item), sm::Node::Element(sibling)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 40.0).abs() < 0.01
                && (rule.height - 32.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "stretched row: {item_box:?} {rule:?}"
        );

        // A plain auto-height block is content-dependent, so the percentage acts
        // as auto and the 1em minimum wins. The line box still makes the block 24px.
        let mut block = element(
            "item",
            "div",
            vec![sm::Node::Element(percentage_vertical_rule())],
        );
        percentage_rule_text_metrics(&mut block);
        block.style.push(declaration(P::Width, px(100.0)));
        let tree = layout_percentage_rule_case(block);
        let block_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (block_box.height - 24.0).abs() < 0.01
                && (rule.height - 16.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "auto block: {block_box:?} {rule:?}"
        );

        // The specified 50px content-box height is definite even though padding
        // makes the border box taller.
        let mut block = element(
            "item",
            "div",
            vec![sm::Node::Element(percentage_vertical_rule())],
        );
        percentage_rule_text_metrics(&mut block);
        block.style.extend([
            declaration(P::Height, px(50.0)),
            declaration(P::PaddingTop, px(5.0)),
            declaration(P::PaddingBottom, px(5.0)),
        ]);
        let tree = layout_percentage_rule_case(block);
        let rule = box_by_id(&tree, "rule");
        assert!(
            (rule.height - 50.0).abs() < 0.01 && rule.unresolved.is_empty(),
            "definite block: {rule:?}"
        );

        // Without stretch the row item's content-dependent height is indefinite:
        // the percentage acts as auto, while the 24px line box plus padding makes
        // the item 32px high.
        let item = padded_percentage_rule_item(Vec::new());
        let mut sibling = element("sibling", "div", Vec::new());
        sibling.style.push(declaration(P::Height, px(40.0)));
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("flex")),
                declaration(P::AlignItems, keyword("start")),
            ],
            vec![sm::Node::Element(item), sm::Node::Element(sibling)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 32.0).abs() < 0.01
                && (rule.height - 16.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "cross-start row: {item_box:?} {rule:?}"
        );

        // In a definite column flex container the flexed main size is definite.
        let item = padded_percentage_rule_item(vec![
            declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
            declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
        ]);
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword("column")),
                declaration(P::Height, px(60.0)),
            ],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 60.0).abs() < 0.01
                && (rule.height - 52.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "flexed column main size: {item_box:?} {rule:?}"
        );

        // After fixed track sizing the grid area is definite; the stretched item's
        // content box is 44px - 8px padding = 36px.
        let item = padded_percentage_rule_item(Vec::new());
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("grid")),
                declaration(P::GridTemplateRows, fixed_grid_tracks(&[44.0])),
            ],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 44.0).abs() < 0.01
                && (rule.height - 36.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "grid area: {item_box:?} {rule:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_calc_height_uses_the_outer_definite_basis() {
        use sm::StyleProperty as P;
        let mut rule = percentage_vertical_rule();
        rule.style
            .retain(|declaration| declaration.property != P::Height);
        rule.style
            .push(declaration(P::Height, flow_calc("calc(100% - 2px)")));
        let mut item = element("item", "div", vec![sm::Node::Element(rule)]);
        item.style.extend([
            declaration(P::PaddingTop, px(4.0)),
            declaration(P::PaddingBottom, px(4.0)),
        ]);
        let mut sibling = element("sibling", "div", Vec::new());
        sibling.style.push(declaration(P::Height, px(40.0)));
        let container = percentage_rule_container(
            vec![declaration(P::Display, keyword("flex"))],
            vec![sm::Node::Element(item), sm::Node::Element(sibling)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 40.0).abs() < 0.01
                && (rule.height - 30.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "{item_box:?} {rule:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_height_stays_unknown_for_unproven_flex_context() {
        use sm::StyleProperty as P;
        for property in [P::Direction, P::AlignItems] {
            let item = padded_percentage_rule_item(Vec::new());
            let mut sibling = element("sibling", "div", Vec::new());
            sibling.style.push(declaration(P::Height, px(40.0)));
            let container = percentage_rule_container(
                vec![
                    declaration(P::Display, keyword("flex")),
                    declaration(
                        property,
                        sm::StyleValue::Unresolved {
                            reason: "unresolved test value".to_owned(),
                            text: "var(--unproven)".to_owned(),
                            refinement: None,
                        },
                    ),
                ],
                vec![sm::Node::Element(item), sm::Node::Element(sibling)],
            );
            let tree = layout_percentage_rule_case(container);
            let rule = box_by_id(&tree, "rule");
            assert!(
                rule.unresolved.iter().any(|entry| {
                    entry == "height: atomic inline percentage height basis is not proven"
                }),
                "{property:?}: {rule:?}"
            );
        }
    }

    #[test]
    fn atomic_inline_percentage_height_does_not_call_aspect_ratio_auto_content_dependent() {
        use sm::StyleProperty as P;
        let mut block = element(
            "item",
            "div",
            vec![sm::Node::Element(percentage_vertical_rule())],
        );
        percentage_rule_text_metrics(&mut block);
        block.style.extend([
            declaration(P::Width, px(100.0)),
            declaration(P::AspectRatio, sm::StyleValue::Number { value: 1.0 }),
        ]);
        let tree = layout_percentage_rule_case(block);
        let rule = box_by_id(&tree, "rule");
        assert!(
            rule.unresolved.iter().any(|entry| {
                entry == "height: atomic inline percentage height basis is not proven"
            }),
            "{rule:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_height_respects_flex_main_and_grid_track_proofs() {
        use sm::StyleProperty as P;

        // Even without positive free-space distribution, the post-flexing main
        // size in a definite column container is definite (Flexbox §9.8). The
        // 32px item has a 24px content box after its vertical padding.
        let item = padded_percentage_rule_item(Vec::new());
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword("column")),
                declaration(P::Height, px(60.0)),
            ],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 32.0).abs() < 0.01
                && (rule.height - 24.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "post-flex column main size: {item_box:?} {rule:?}"
        );

        // A definite main-size property is also a definite flex base size when
        // `flex-basis` is auto. Shrinking can change the used size, but that
        // post-flexing size remains definite for the item's contents.
        let item = padded_percentage_rule_item(vec![declaration(P::Height, px(100.0))]);
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("flex")),
                declaration(P::Direction, keyword("column")),
                declaration(P::Height, px(60.0)),
            ],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_percentage_rule_case(container);
        let item_box = box_by_id(&tree, "item");
        let rule = box_by_id(&tree, "rule");
        assert!(
            (item_box.height - 60.0).abs() < 0.01
                && (rule.height - 52.0).abs() < 0.01
                && rule.unresolved.is_empty(),
            "shrunk definite flex basis: {item_box:?} {rule:?}"
        );

        // An unresolved track input cannot prove that the used row really is the
        // item's definite grid area.
        let unresolved_tracks = sm::StyleValue::Unresolved {
            reason: "unresolved test value".to_owned(),
            text: "var(--row)".to_owned(),
            refinement: None,
        };
        let item = padded_percentage_rule_item(Vec::new());
        let container = percentage_rule_container(
            vec![
                declaration(P::Display, keyword("grid")),
                declaration(P::GridTemplateRows, unresolved_tracks),
            ],
            vec![sm::Node::Element(item)],
        );
        let tree = layout_percentage_rule_case(container);
        let rule = box_by_id(&tree, "rule");
        assert!(
            rule.unresolved.iter().any(|entry| {
                entry == "height: atomic inline percentage height basis is not proven"
            }),
            "unresolved grid track: {rule:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_min_max_heights_use_their_indefinite_fallbacks() {
        use sm::StyleProperty as P;
        let atomic = |vertical: Vec<sm::StyleDeclaration>| {
            let mut child = element("child", "div", Vec::new());
            child.style.push(declaration(P::Height, px(10.0)));
            let mut atomic = element("rule", "div", vec![sm::Node::Element(child)]);
            atomic.style.extend([
                declaration(P::Display, keyword("inline-block")),
                declaration(P::Width, px(1.0)),
            ]);
            atomic.style.extend(vertical);
            atomic
        };
        let block = |child: sm::Element, height: Option<f64>| {
            let mut block = element("item", "div", vec![sm::Node::Element(child)]);
            if let Some(height) = height {
                block.style.push(declaration(P::Height, px(height)));
            }
            block
        };

        let tree = layout_percentage_rule_case(block(
            atomic(vec![declaration(
                P::MinHeight,
                length(50.0, sm::LengthUnit::Percent),
            )]),
            None,
        ));
        let rule = box_by_id(&tree, "rule");
        assert!(
            (rule.height - 10.0).abs() < 0.01 && rule.unresolved.is_empty(),
            "indefinite percentage minimum: {rule:?}"
        );

        let tree = layout_percentage_rule_case(block(
            atomic(vec![declaration(
                P::MinHeight,
                length(50.0, sm::LengthUnit::Percent),
            )]),
            Some(40.0),
        ));
        let rule = box_by_id(&tree, "rule");
        assert!(
            (rule.height - 20.0).abs() < 0.01 && rule.unresolved.is_empty(),
            "definite percentage minimum: {rule:?}"
        );

        let mut child = element("child", "div", Vec::new());
        child.style.push(declaration(P::Height, px(30.0)));
        let mut tall_atomic = element("rule", "div", vec![sm::Node::Element(child)]);
        tall_atomic.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(1.0)),
            declaration(P::MaxHeight, length(50.0, sm::LengthUnit::Percent)),
        ]);
        let tree = layout_percentage_rule_case(block(tall_atomic, None));
        let rule = box_by_id(&tree, "rule");
        assert!(
            (rule.height - 30.0).abs() < 0.01 && rule.unresolved.is_empty(),
            "indefinite percentage maximum: {rule:?}"
        );

        let mut child = element("child", "div", Vec::new());
        child.style.push(declaration(P::Height, px(30.0)));
        let mut tall_atomic = element("rule", "div", vec![sm::Node::Element(child)]);
        tall_atomic.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Width, px(1.0)),
            declaration(P::MaxHeight, length(50.0, sm::LengthUnit::Percent)),
        ]);
        let tree = layout_percentage_rule_case(block(tall_atomic, Some(40.0)));
        let rule = box_by_id(&tree, "rule");
        assert!(
            (rule.height - 20.0).abs() < 0.01 && rule.unresolved.is_empty(),
            "definite percentage maximum: {rule:?}"
        );
    }

    #[test]
    fn atomic_flex_item_percentage_calc_resolves_against_definite_container() {
        use sm::StyleProperty as P;
        // Chrome: a 36px border-box inline-flex container with 3px vertical padding has a
        // 30px content box, so the button's calc(100% - 1px) is 29px at y = 3px (border-box
        // item), or 29px plus its own 2px + 2px padding (content-box item).
        for (sizing, item_padding, expected) in
            [("border-box", 0.0, 29.0), ("content-box", 2.0, 33.0)]
        {
            let item = vec![
                declaration(P::Height, flow_calc("calc(100% - 1px)")),
                declaration(P::BoxSizing, keyword(sizing)),
                declaration(P::PaddingTop, px(item_padding)),
                declaration(P::PaddingBottom, px(item_padding)),
            ];
            let tree = layout_test_tree(atomic_percentage_calc_tree(
                definite_flex_container(),
                item,
                false,
            ));
            let parent = box_by_id(&tree, "parent");
            let node = box_by_id(&tree, "probe");
            assert!(
                node.unresolved.is_empty()
                    && (node.height - expected).abs() < 0.01
                    && (node.y - parent.y - 3.0).abs() < 0.01,
                "{sizing}: {node:?} in {parent:?}"
            );
        }
        // An inline-block container is a block container, so CSS2 §10.5 alone applies. Its
        // content-box height is the specified 40px; the border does not reduce it.
        let container = vec![
            declaration(P::Display, keyword("inline-block")),
            declaration(P::Height, px(40.0)),
            declaration(P::BorderTopWidth, px(2.0)),
        ];
        let item = vec![declaration(P::Height, flow_calc("calc(50% + 4px)"))];
        let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
        let node = box_by_id(&tree, "probe");
        assert!(
            node.unresolved.is_empty() && (node.height - 24.0).abs() < 0.01,
            "{node:?}"
        );
    }

    #[test]
    fn atomic_flex_item_percentage_calc_uses_the_constrained_container_height() {
        use sm::StyleProperty as P;
        // CSS Sizing 3 §5 keeps a height definite when definite min/max constraints clamp
        // it. The 36px border-box height clamps to 20px, so calc(100% - 1px) is 19px.
        let container = vec![
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Height, px(36.0)),
            declaration(P::MaxHeight, px(20.0)),
            declaration(P::BoxSizing, keyword("border-box")),
        ];
        let item = vec![declaration(P::Height, flow_calc("calc(100% - 1px)"))];
        let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
        let node = box_by_id(&tree, "probe");
        assert!(
            node.unresolved.is_empty() && (node.height - 19.0).abs() < 0.01,
            "{node:?}"
        );
    }

    #[test]
    fn atomic_flex_item_percentage_calc_resolves_known_font_metrics() {
        use sm::StyleProperty as P;
        let container = vec![
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Height, px(36.0)),
            declaration(P::BoxSizing, keyword("border-box")),
        ];
        let item = vec![declaration(P::Height, flow_calc("calc(100% - 1ch)"))];
        let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
        let node = box_by_id(&tree, "probe");
        assert!(
            node.unresolved.is_empty() && (node.height - 27.68).abs() < 0.01,
            "{node:?}"
        );
    }

    #[test]
    fn atomic_inline_percentage_height_uses_auto_not_the_viewport() {
        use sm::StyleProperty as P;
        let container = vec![
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Height, length(50.0, sm::LengthUnit::Percent)),
        ];
        let item = vec![declaration(P::Width, px(10.0))];
        let tree = layout_test_tree(atomic_percentage_calc_tree(container, item, false));
        let parent = box_by_id(&tree, "parent");
        assert!(
            (parent.height - 19.2).abs() < 0.01 && parent.unresolved.is_empty(),
            "{parent:?}"
        );
    }

    #[test]
    fn atomic_flex_item_percentage_calc_stays_unresolved_without_a_proven_basis() {
        use sm::StyleProperty as P;
        let base = || {
            vec![
                declaration(P::Display, keyword("inline-flex")),
                declaration(P::BoxSizing, keyword("border-box")),
            ]
        };
        let with = |extra: Vec<sm::StyleDeclaration>| {
            let mut container = base();
            container.extend(extra);
            container
        };
        let cases: Vec<(
            &str,
            Vec<sm::StyleDeclaration>,
            Option<sm::StyleValue>,
            bool,
        )> = vec![
            ("content-sized container", base(), None, false),
            (
                "auto height",
                with(vec![declaration(P::Height, keyword("auto"))]),
                None,
                false,
            ),
            (
                "percentage container height",
                with(vec![declaration(
                    P::Height,
                    length(50.0, sm::LengthUnit::Percent),
                )]),
                None,
                false,
            ),
            (
                "pending container calc",
                with(vec![declaration(P::Height, flow_calc("calc(100% - 4px)"))]),
                None,
                false,
            ),
            (
                "column flex main size",
                with(vec![
                    declaration(P::Height, px(36.0)),
                    declaration(P::Direction, keyword("column")),
                ]),
                None,
                false,
            ),
            (
                "inline grid area",
                vec![
                    declaration(P::Display, keyword("inline-grid")),
                    declaration(P::Height, px(36.0)),
                ],
                None,
                false,
            ),
            (
                "container percentage padding",
                with(vec![
                    declaration(P::Height, px(36.0)),
                    declaration(P::PaddingTop, length(5.0, sm::LengthUnit::Percent)),
                ]),
                None,
                false,
            ),
            (
                "unknown term",
                with(vec![declaration(P::Height, px(36.0))]),
                Some(flow_calc("calc(100% - var(--gap))")),
                false,
            ),
            (
                "other unresolved reason",
                with(vec![declaration(P::Height, px(36.0))]),
                Some(sm::StyleValue::Unresolved {
                    reason: "unproven cascade".into(),
                    text: "calc(100% - 1px)".into(),
                    refinement: None,
                }),
                false,
            ),
            (
                "indirect child",
                with(vec![declaration(P::Height, px(36.0))]),
                None,
                true,
            ),
        ];
        for (label, container, value, wrap) in cases {
            let value = value.unwrap_or_else(|| flow_calc("calc(100% - 1px)"));
            let tree = layout_test_tree(atomic_percentage_calc_tree(
                container,
                vec![declaration(P::Height, value)],
                wrap,
            ));
            let node = box_by_id(&tree, "probe");
            assert!(
                node.unresolved
                    .iter()
                    .any(|entry| entry.starts_with("height:")),
                "{label}: {node:?}"
            );
        }
    }

    #[test]
    fn in_flow_percentage_calc_stays_unresolved_instead_of_guessing_zero() {
        let mut parent = element("parent", "div", Vec::new());
        parent.style.extend([
            declaration(sm::StyleProperty::Width, px(400.0)),
            declaration(sm::StyleProperty::Height, px(300.0)),
        ]);
        let mut child = element("child", "div", Vec::new());
        child.style.extend([
            declaration(sm::StyleProperty::Width, px(500.0)),
            declaration(
                sm::StyleProperty::MaxWidth,
                sm::StyleValue::Unresolved {
                    reason: "test unresolved calc".to_owned(),
                    text: "calc(100% - 1.5rem)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        parent.children.push(sm::Node::Element(child));
        let tree = layout_test_tree(parent);
        let child_box = box_by_id(&tree, "child");
        assert!(
            child_box
                .unresolved
                .iter()
                .any(|entry| entry.starts_with("maxWidth:")),
            "{child_box:?}"
        );
        assert_ne!(child_box.width, 0.0, "{child_box:?}");
    }

    #[test]
    fn explicit_aspect_ratio_overrides_intrinsic_replaced_ratio() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let mut image = element("image", "img", Vec::new());
        image.props.insert("width".to_owned(), literal("400"));
        image.props.insert("height".to_owned(), literal("300"));
        image.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, px(200.0)),
            declaration(
                sm::StyleProperty::AspectRatio,
                sm::StyleValue::Number { value: 2.0 },
            ),
        ]);
        let tree = layout_test_tree(image);
        let image_box = box_by_id(&tree, "image");
        assert!((image_box.width - 200.0).abs() < 0.01, "{image_box:?}");
        assert!((image_box.height - 100.0).abs() < 0.01, "{image_box:?}");
    }

    #[test]
    // Grid items with percentage sizes and compressible replaced content follow CSS Grid 1
    // §6.6 (<https://www.w3.org/TR/css-grid-1/#min-size-auto>) and CSS Sizing 3 §5.2
    // (<https://www.w3.org/TR/css-sizing-3/#replaced-intrinsic>).
    fn grid_capture_frame_keeps_explicit_ratio_with_percentage_replaced_child() {
        fn number_literal(value: f64) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::Number(
                    serde_json::Number::from_f64(value).expect("finite"),
                ),
            }
        }
        let mut image = element("image", "img", Vec::new());
        image
            .props
            .insert("intrinsicWidth".to_owned(), number_literal(400.0));
        image
            .props
            .insert("intrinsicHeight".to_owned(), number_literal(200.0));
        image.style.extend([
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Length {
                    value: 100.0,
                    unit: sm::LengthUnit::Percent,
                },
            ),
            declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Length {
                    value: 100.0,
                    unit: sm::LengthUnit::Percent,
                },
            ),
        ]);
        let mut frame = element("frame", "div", vec![sm::Node::Element(image)]);
        frame.style.extend([
            declaration(sm::StyleProperty::Display, keyword("grid")),
            declaration(sm::StyleProperty::Width, px(200.0)),
            declaration(
                sm::StyleProperty::AspectRatio,
                sm::StyleValue::Number { value: 2.0 },
            ),
        ]);
        let tree = layout_test_tree(frame);
        let frame_box = box_by_id(&tree, "frame");
        let image_box = box_by_id(&tree, "image");
        assert!((frame_box.width - 200.0).abs() < 0.01, "{frame_box:?}");
        assert!((frame_box.height - 100.0).abs() < 0.01, "{frame_box:?}");
        assert!((image_box.width - 200.0).abs() < 0.01, "{image_box:?}");
        assert!((image_box.height - 100.0).abs() < 0.01, "{image_box:?}");
    }

    #[test]
    fn flex_column_reverse_and_row_reverse_order_children_along_reversed_axis() {
        let mut a = element("a", "div", Vec::new());
        a.style
            .push(declaration(sm::StyleProperty::Height, px(32.0)));
        let mut b = element("b", "div", Vec::new());
        b.style
            .push(declaration(sm::StyleProperty::Height, px(32.0)));
        let mut col_rev = element(
            "col-rev",
            "div",
            vec![sm::Node::Element(a), sm::Node::Element(b)],
        );
        col_rev.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Direction, keyword("column-reverse")),
            declaration(sm::StyleProperty::Gap, px(8.0)),
            declaration(sm::StyleProperty::Width, px(200.0)),
        ]);

        let mut first = element("first", "div", Vec::new());
        first.style.extend([
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut second = element("second", "div", Vec::new());
        second.style.extend([
            declaration(sm::StyleProperty::Width, px(50.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut row_rev = element(
            "row-rev",
            "div",
            vec![sm::Node::Element(first), sm::Node::Element(second)],
        );
        row_rev.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Direction, keyword("row-reverse")),
            declaration(sm::StyleProperty::JustifyContent, keyword("spaceBetween")),
            declaration(sm::StyleProperty::Width, px(200.0)),
        ]);

        let root = element(
            "root",
            "div",
            vec![sm::Node::Element(col_rev), sm::Node::Element(row_rev)],
        );
        let tree = layout_test_tree(root);
        let col_box = box_by_id(&tree, "col-rev");
        let a_box = box_by_id(&tree, "a");
        let b_box = box_by_id(&tree, "b");
        assert!((col_box.height - 72.0).abs() < 0.01, "{col_box:?}");
        assert!((b_box.y - 0.0).abs() < 0.01, "{b_box:?}");
        assert!((a_box.y - 40.0).abs() < 0.01, "{a_box:?}");

        let first_box = box_by_id(&tree, "first");
        let second_box = box_by_id(&tree, "second");
        assert!((first_box.x - 160.0).abs() < 0.01, "{first_box:?}");
        assert!((second_box.x - 0.0).abs() < 0.01, "{second_box:?}");
    }

    #[test]
    fn reversed_flex_start_packs_items_from_the_reversed_main_start() {
        let mut row_first = element("row-first", "div", Vec::new());
        row_first.style.extend([
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut row_second = element("row-second", "div", Vec::new());
        row_second.style.extend([
            declaration(sm::StyleProperty::Width, px(50.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
        ]);
        let mut row = element(
            "row",
            "div",
            vec![sm::Node::Element(row_first), sm::Node::Element(row_second)],
        );
        row.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Direction, keyword("row-reverse")),
            declaration(sm::StyleProperty::Width, px(200.0)),
        ]);

        let mut a = element("col-a", "div", Vec::new());
        a.style
            .push(declaration(sm::StyleProperty::Height, px(32.0)));
        let mut b = element("col-b", "div", Vec::new());
        b.style
            .push(declaration(sm::StyleProperty::Height, px(32.0)));
        let mut column = element(
            "column",
            "div",
            vec![sm::Node::Element(a), sm::Node::Element(b)],
        );
        column.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Direction, keyword("column-reverse")),
            declaration(sm::StyleProperty::Gap, px(8.0)),
            declaration(sm::StyleProperty::Width, px(200.0)),
            declaration(sm::StyleProperty::Height, px(100.0)),
        ]);

        let root = element(
            "root",
            "div",
            vec![sm::Node::Element(row), sm::Node::Element(column)],
        );
        let tree = layout_test_tree(root);
        let row_box = box_by_id(&tree, "row");
        let row_first_box = box_by_id(&tree, "row-first");
        let row_second_box = box_by_id(&tree, "row-second");
        assert!(
            (row_first_box.x - row_box.x - 160.0).abs() < 0.01,
            "first DOM item starts at the right main-start edge: {row_first_box:?}"
        );
        assert!(
            (row_second_box.x - row_box.x - 110.0).abs() < 0.01,
            "the next item continues toward the left main-end: {row_second_box:?}"
        );

        let column_box = box_by_id(&tree, "column");
        let a_box = box_by_id(&tree, "col-a");
        let b_box = box_by_id(&tree, "col-b");
        assert!(
            (a_box.y - column_box.y - 68.0).abs() < 0.01,
            "first DOM item starts at the bottom main-start edge: {a_box:?}"
        );
        assert!(
            (b_box.y - column_box.y - 28.0).abs() < 0.01,
            "the next item continues toward the top main-end: {b_box:?}"
        );
    }

    #[test]
    fn canvas_uses_html_intrinsic_dimensions_and_respects_explicit_css_size() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let default_canvas = element("default-canvas", "canvas", Vec::new());

        let mut attr_canvas = element("attr-canvas", "canvas", Vec::new());
        attr_canvas.props.insert("width".to_owned(), literal("420"));
        attr_canvas
            .props
            .insert("height".to_owned(), literal("180"));

        let mut styled_canvas = element("styled-canvas", "canvas", Vec::new());
        styled_canvas
            .props
            .insert("width".to_owned(), literal("840"));
        styled_canvas
            .props
            .insert("height".to_owned(), literal("360"));
        styled_canvas.style.extend([
            declaration(sm::StyleProperty::Width, px(420.0)),
            declaration(sm::StyleProperty::Height, px(180.0)),
        ]);

        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(default_canvas),
                sm::Node::Element(attr_canvas),
                sm::Node::Element(styled_canvas),
            ],
        );
        let tree = layout_test_tree(root);

        let default_box = box_by_id(&tree, "default-canvas");
        assert!((default_box.width - 300.0).abs() < 0.01, "{default_box:?}");
        assert!((default_box.height - 150.0).abs() < 0.01, "{default_box:?}");

        let attr_box = box_by_id(&tree, "attr-canvas");
        assert!((attr_box.width - 420.0).abs() < 0.01, "{attr_box:?}");
        assert!((attr_box.height - 180.0).abs() < 0.01, "{attr_box:?}");

        let styled_box = box_by_id(&tree, "styled-canvas");
        assert!((styled_box.width - 420.0).abs() < 0.01, "{styled_box:?}");
        assert!((styled_box.height - 180.0).abs() < 0.01, "{styled_box:?}");
    }

    #[test]
    fn html_non_negative_integer_stays_exact_or_unproven() {
        assert_eq!(
            html_non_negative_integer("9007199254740991"),
            HtmlNonNegativeInteger::Value(9_007_199_254_740_991.0)
        );
        assert_eq!(
            html_non_negative_integer("9007199254740992"),
            HtmlNonNegativeInteger::TooLarge
        );
        assert_eq!(
            html_non_negative_integer(
                "0000000000000000000000000000000000000000000000000000000000000000"
            ),
            HtmlNonNegativeInteger::Value(0.0)
        );
    }

    #[test]
    fn canvas_dimensions_use_html_non_negative_integer_parsing() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn canvas(width: &str) -> sm::Element {
            let mut canvas = element("canvas", "canvas", Vec::new());
            canvas.props.insert("width".to_owned(), literal(width));
            canvas.props.insert("height".to_owned(), literal("20"));
            canvas
        }

        assert_eq!(replaced_intrinsic(&canvas("42junk")), Some((42.0, 20.0)));
        assert_eq!(replaced_intrinsic(&canvas(" +42")), Some((42.0, 20.0)));
        assert_eq!(replaced_intrinsic(&canvas("0.5")), Some((0.0, 20.0)));
        assert_eq!(replaced_intrinsic(&canvas("-0")), Some((0.0, 20.0)));
        assert_eq!(replaced_intrinsic(&canvas("-1")), Some((300.0, 20.0)));
        assert_eq!(replaced_intrinsic(&canvas("invalid")), Some((300.0, 20.0)));
        assert_eq!(
            replaced_intrinsic(&canvas("2147483647")),
            Some((2_147_483_647.0, 20.0))
        );
        assert_eq!(replaced_intrinsic(&canvas("2147483648")), None);
        assert_eq!(replaced_intrinsic(&canvas("9007199254740992")), None);
        assert_eq!(
            replaced_intrinsic(&canvas("00000000000000000000000000000042")),
            Some((42.0, 20.0))
        );

        let mut unknown = canvas("20");
        unknown
            .props
            .insert("width".to_owned(), sm::Expr::ViewportWidth);
        assert_eq!(replaced_intrinsic(&unknown), None);
    }

    #[test]
    // An inline-level replaced element inside a block lays out as an atomic inline box sized
    // from its natural dimensions (CSS 2.1 §10.3.2, §10.6.2; HTML §15.4.3 maps `width` and
    // `height` attributes to presentational hints and the natural aspect ratio).
    fn inline_replaced_image_in_a_block_gets_its_attribute_size() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn image(id: &str, display: Option<&str>) -> sm::Element {
            let mut image = element(id, "img", Vec::new());
            image.props.insert("width".to_owned(), literal("160"));
            image.props.insert("height".to_owned(), literal("120"));
            if let Some(display) = display {
                image
                    .style
                    .push(declaration(sm::StyleProperty::Display, keyword(display)));
            }
            image.style.extend([
                declaration(
                    sm::StyleProperty::MaxWidth,
                    length(100.0, sm::LengthUnit::Percent),
                ),
                declaration(sm::StyleProperty::Height, keyword("auto")),
            ]);
            image
        }
        let default_wrap = element(
            "default-wrap",
            "div",
            vec![sm::Node::Element(image("default-image", None))],
        );
        let inline_wrap = element(
            "inline-wrap",
            "div",
            vec![sm::Node::Element(image("inline-image", Some("inline")))],
        );
        let mut flex_item = element(
            "flex-item",
            "div",
            vec![sm::Node::Element(image("flex-image", Some("inline")))],
        );
        flex_item.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(
                sm::StyleProperty::Shrink,
                sm::StyleValue::Number { value: 0.0 },
            ),
        ]);
        let mut flex_text = element("flex-text", "div", vec![text("flex-text-content", "text")]);
        flex_text.style.push(declaration(
            sm::StyleProperty::Grow,
            sm::StyleValue::Number { value: 1.0 },
        ));
        let mut flex_row = element(
            "flex-row",
            "div",
            vec![sm::Node::Element(flex_item), sm::Node::Element(flex_text)],
        );
        flex_row
            .style
            .push(declaration(sm::StyleProperty::Display, keyword("flex")));
        let mut middle_image = image("middle-image", Some("inline"));
        middle_image.style.push(declaration(
            sm::StyleProperty::VerticalAlign,
            keyword("middle"),
        ));
        let middle_wrap = element("middle-wrap", "div", vec![sm::Node::Element(middle_image)]);
        let mut narrow_wrap = element(
            "narrow-wrap",
            "div",
            vec![sm::Node::Element(image("narrow-image", Some("inline")))],
        );
        narrow_wrap
            .style
            .push(declaration(sm::StyleProperty::Width, px(100.0)));
        let unknown_wrap = element(
            "unknown-wrap",
            "div",
            vec![sm::Node::Element(element(
                "unknown-image",
                "img",
                Vec::new(),
            ))],
        );
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(default_wrap),
                sm::Node::Element(inline_wrap),
                sm::Node::Element(flex_row),
                sm::Node::Element(middle_wrap),
                sm::Node::Element(narrow_wrap),
                sm::Node::Element(unknown_wrap),
            ],
        );
        let tree = layout_test_tree(root);
        for id in [
            "default-image",
            "inline-image",
            "flex-image",
            "middle-image",
        ] {
            let image_box = box_by_id(&tree, id);
            assert!(
                (image_box.width - 160.0).abs() < 0.01,
                "{id}: {image_box:?}"
            );
            assert!(
                (image_box.height - 120.0).abs() < 0.01,
                "{id}: {image_box:?}"
            );
            assert!(image_box.unresolved.is_empty(), "{id}: {image_box:?}");
        }
        // Baseline-aligned: the image's bottom sits on the baseline, so the parent's strut
        // descent stays below it and the image starts at the top of the line box.
        for id in ["default-wrap", "inline-wrap", "flex-item"] {
            let wrap = box_by_id(&tree, id);
            assert!(wrap.height > 120.0, "{id}: {wrap:?}");
        }
        let inline_wrap = box_by_id(&tree, "inline-wrap");
        assert!((box_by_id(&tree, "inline-image").y - inline_wrap.y).abs() < 0.01);
        assert!((box_by_id(&tree, "flex-item").width - 160.0).abs() < 0.01);
        // `vertical-align: middle` keeps the line box at the image height.
        let middle_wrap = box_by_id(&tree, "middle-wrap");
        assert!((middle_wrap.height - 120.0).abs() < 0.01, "{middle_wrap:?}");
        // `max-width: 100%` resolves against the containing block once it is known.
        let narrow = box_by_id(&tree, "narrow-image");
        assert!((narrow.width - 100.0).abs() < 0.01, "{narrow:?}");
        assert!((narrow.height - 75.0).abs() < 0.01, "{narrow:?}");
        // No natural size and no CSS size: the box exists and is unresolved, never a
        // silent zero.
        let unknown = box_by_id(&tree, "unknown-image");
        assert!(
            unknown
                .unresolved
                .iter()
                .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN)),
            "{unknown:?}"
        );
        assert!(
            !box_by_id(&tree, "unknown-wrap").unresolved.is_empty(),
            "the line box height depends on the unknown size"
        );
    }

    #[test]
    fn inline_replaced_sizes_follow_css_and_presentational_hints() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        // CSS sizes beat the dimension attributes; the attribute ratio sizes the auto height.
        let mut scaled = element("scaled", "img", Vec::new());
        scaled.props.insert("width".to_owned(), literal("400"));
        scaled.props.insert("height".to_owned(), literal("200"));
        scaled.style.extend([
            declaration(sm::StyleProperty::Width, px(100.0)),
            declaration(sm::StyleProperty::Height, keyword("auto")),
        ]);
        // Without a CSS height the height attribute still applies.
        let mut hinted = element("hinted", "img", Vec::new());
        hinted.props.insert("width".to_owned(), literal("400"));
        hinted.props.insert("height".to_owned(), literal("200"));
        hinted
            .style
            .push(declaration(sm::StyleProperty::Width, px(100.0)));
        // A loaded image's natural ratio wins over the attribute ratio.
        let mut natural = element("natural", "img", Vec::new());
        natural.props.insert("width".to_owned(), literal("90"));
        natural
            .props
            .insert("intrinsicWidth".to_owned(), literal("300"));
        natural
            .props
            .insert("intrinsicHeight".to_owned(), literal("100"));
        // An inline svg sized by CSS with a view box ratio.
        let mut icon = element("icon", "svg", Vec::new());
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 12"));
        icon.style
            .push(declaration(sm::StyleProperty::Height, px(16.0)));
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(scaled),
                text("gap-0", " "),
                sm::Node::Element(hinted),
                text("gap", " "),
                sm::Node::Element(natural),
                text("gap-2", " "),
                sm::Node::Element(icon),
            ],
        );
        let tree = layout_test_tree(root);
        let scaled = box_by_id(&tree, "scaled");
        assert!((scaled.width - 100.0).abs() < 0.01, "{scaled:?}");
        assert!((scaled.height - 50.0).abs() < 0.01, "{scaled:?}");
        let hinted = box_by_id(&tree, "hinted");
        assert!((hinted.width - 100.0).abs() < 0.01, "{hinted:?}");
        assert!((hinted.height - 200.0).abs() < 0.01, "{hinted:?}");
        let natural = box_by_id(&tree, "natural");
        assert!((natural.width - 90.0).abs() < 0.01, "{natural:?}");
        assert!((natural.height - 30.0).abs() < 0.01, "{natural:?}");
        let icon = box_by_id(&tree, "icon");
        assert!((icon.width - 32.0).abs() < 0.01, "{icon:?}");
        assert!((icon.height - 16.0).abs() < 0.01, "{icon:?}");
        assert!(icon.x > natural.x + natural.width, "{icon:?} {natural:?}");
    }

    #[test]
    fn replaced_svg_with_unproven_css_size_stays_unknown() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let mut icon = element("unproven-icon", "svg", Vec::new());
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 24"));
        icon.style.extend([
            declaration(
                sm::StyleProperty::Width,
                sm::StyleValue::Unresolved {
                    reason: "test unproven width".to_owned(),
                    text: "width: 1em".to_owned(),
                    refinement: None,
                },
            ),
            declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Unresolved {
                    reason: "test unproven height".to_owned(),
                    text: "height: 1em".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let mut root = element("root", "div", vec![sm::Node::Element(icon)]);
        root.style
            .push(declaration(sm::StyleProperty::Width, px(300.0)));
        let tree = layout_test_tree(root);
        let icon = box_by_id(&tree, "unproven-icon");
        assert_eq!(icon.width, 0.0, "{icon:?}");
        assert_eq!(icon.height, 0.0, "{icon:?}");
        assert!(
            icon.unresolved
                .iter()
                .any(|entry| entry.contains("replaced element size is unknown")),
            "{icon:?}"
        );
    }

    #[test]
    fn every_unproven_replaced_size_constraint_keeps_svg_size_unknown() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        for property in [
            sm::StyleProperty::Width,
            sm::StyleProperty::Height,
            sm::StyleProperty::MinWidth,
            sm::StyleProperty::MaxWidth,
            sm::StyleProperty::MinHeight,
            sm::StyleProperty::MaxHeight,
            sm::StyleProperty::AspectRatio,
        ] {
            let mut icon = element("icon", "svg", Vec::new());
            icon.props
                .insert("viewBox".to_owned(), literal("0 0 24 24"));
            icon.style.push(declaration(
                property,
                sm::StyleValue::Unresolved {
                    reason: "test unproven constraint".to_owned(),
                    text: "unproven".to_owned(),
                    refinement: None,
                },
            ));
            let mut root = element("root", "div", vec![sm::Node::Element(icon)]);
            root.style
                .push(declaration(sm::StyleProperty::Width, px(300.0)));
            let tree = layout_test_tree(root);
            let icon = box_by_id(&tree, "icon");
            assert_eq!(icon.width, 0.0, "{property:?}: {icon:?}");
            assert_eq!(icon.height, 0.0, "{property:?}: {icon:?}");
            assert!(
                icon.unresolved
                    .iter()
                    .any(|entry| entry.contains("replaced element size is unknown")),
                "{property:?}: {icon:?}"
            );
        }
    }

    #[test]
    fn percentless_calc_replaced_length_resolves_mixed_font_and_root_units() {
        let env = LayoutEnvironment {
            width: 1440.0,
            height: 920.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let value = sm::StyleValue::Unresolved {
            text: "calc(1.5em + .5rem + calc(1px * 2))".to_owned(),
            reason: "test".to_owned(),
            refinement: None,
        };
        assert_eq!(
            percentless_calc_replaced_length(&value, env, 14.0),
            Some(31.0)
        );
    }

    #[test]
    fn vertical_align_lengths_shift_replaced_boxes_against_the_line_strut() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn icon(id: &str, align: sm::StyleValue) -> sm::Element {
            let mut icon = element(id, "svg", Vec::new());
            icon.props.insert("width".to_owned(), literal("16"));
            icon.props.insert("height".to_owned(), literal("16"));
            icon.props
                .insert("viewBox".to_owned(), literal("0 0 16 16"));
            icon.style.extend([
                declaration(sm::StyleProperty::Display, keyword("inline-block")),
                declaration(sm::StyleProperty::VerticalAlign, align),
            ]);
            icon
        }
        fn case(id: &str, align: sm::StyleValue) -> sm::Element {
            let mut case = element(
                id,
                "div",
                vec![
                    text(&format!("{id}-before"), "x"),
                    sm::Node::Element(icon(&format!("{id}-icon"), align)),
                    text(&format!("{id}-after"), "x"),
                ],
            );
            case.style.extend([
                declaration(sm::StyleProperty::Width, px(300.0)),
                declaration(sm::StyleProperty::FontSize, px(16.0)),
                declaration(sm::StyleProperty::LineHeight, px(24.0)),
            ]);
            case
        }
        let cases = [
            ("baseline", keyword("baseline"), 1.5, 24.0),
            ("down2", px(-2.0), 3.5, 24.0),
            ("up2", px(2.0), 0.0, 24.5),
            ("downrem", length(-0.125, sm::LengthUnit::Rem), 3.5, 24.0),
            ("up50", length(50.0, sm::LengthUnit::Percent), 0.0, 34.5),
            ("down50", length(-50.0, sm::LengthUnit::Percent), 13.5, 29.5),
        ];
        let root = element(
            "root",
            "div",
            cases
                .iter()
                .map(|(id, align, _, _)| sm::Node::Element(case(id, align.clone())))
                .collect(),
        );
        let tree = layout_test_tree(root);
        for (id, _, icon_y, case_height) in cases {
            let case_box = box_by_id(&tree, id);
            let icon_box = box_by_id(&tree, &format!("{id}-icon"));
            assert!(
                (case_box.height - case_height).abs() < 0.01,
                "{id}: case {case_box:?}"
            );
            assert!(
                (icon_box.y - case_box.y - icon_y).abs() < 0.01,
                "{id}: icon {icon_box:?} in {case_box:?}"
            );
        }
    }

    #[test]
    fn unproven_aspect_ratio_does_not_invalidate_two_definite_replaced_dimensions() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        let mut icon = element("icon", "svg", Vec::new());
        icon.props
            .insert("viewBox".to_owned(), literal("0 0 24 24"));
        icon.style.extend([
            declaration(sm::StyleProperty::Width, px(20.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
            declaration(
                sm::StyleProperty::AspectRatio,
                sm::StyleValue::Unresolved {
                    reason: "test unproven aspect ratio".to_owned(),
                    text: "var(--missing-ratio)".to_owned(),
                    refinement: None,
                },
            ),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(icon)]);
        let tree = layout_test_tree(root);
        let icon = box_by_id(&tree, "icon");
        assert!((icon.width - 20.0).abs() < 0.01, "{icon:?}");
        assert!((icon.height - 20.0).abs() < 0.01, "{icon:?}");
    }

    fn svg_with_shape(id: &str) -> sm::Element {
        let mut icon = element(
            id,
            "svg",
            vec![sm::Node::Element(element("shape", "path", Vec::new()))],
        );
        icon.props.insert(
            "viewBox".to_owned(),
            sm::Expr::Literal {
                value: serde_json::Value::String("0 0 24 24".to_owned()),
            },
        );
        icon
    }

    fn unproven_test_length(text: &str) -> sm::StyleValue {
        sm::StyleValue::Unresolved {
            reason: "test unproven constraint".to_owned(),
            text: text.to_owned(),
            refinement: None,
        }
    }

    fn unproven_sizing(icon: &mut sm::Element) {
        icon.style.extend([
            declaration(sm::StyleProperty::Width, unproven_test_length("width: 1em")),
            declaration(
                sm::StyleProperty::Height,
                unproven_test_length("height: 1em"),
            ),
        ]);
    }

    fn assert_unknown_zero_replaced(tree: &BoxTree, id: &str) {
        let icon = box_by_id(tree, id);
        assert_eq!(icon.width, 0.0, "{id}: {icon:?}");
        assert_eq!(icon.height, 0.0, "{id}: {icon:?}");
        assert!(
            icon.unresolved
                .iter()
                .any(|entry| entry.starts_with(REPLACED_SIZE_UNKNOWN)),
            "{id}: {icon:?}"
        );
    }

    #[test]
    fn unproven_replaced_size_stays_unknown_on_block_flex_grid_and_absolute_paths() {
        let mut block_icon = svg_with_shape("block-icon");
        block_icon
            .style
            .push(declaration(sm::StyleProperty::Display, keyword("block")));
        unproven_sizing(&mut block_icon);

        let mut flex_icon = svg_with_shape("flex-icon");
        unproven_sizing(&mut flex_icon);
        let mut flex = element("flex-parent", "div", vec![sm::Node::Element(flex_icon)]);
        flex.style.extend([
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Width, px(300.0)),
        ]);

        let mut grid_icon = svg_with_shape("grid-icon");
        unproven_sizing(&mut grid_icon);
        let mut grid = element("grid-parent", "div", vec![sm::Node::Element(grid_icon)]);
        grid.style.extend([
            declaration(sm::StyleProperty::Display, keyword("grid")),
            declaration(sm::StyleProperty::Width, px(300.0)),
        ]);

        let mut absolute_icon = svg_with_shape("absolute-icon");
        unproven_sizing(&mut absolute_icon);
        absolute_icon.style.extend([
            declaration(sm::StyleProperty::Position, keyword("absolute")),
            declaration(sm::StyleProperty::Top, px(0.0)),
            declaration(sm::StyleProperty::Left, px(0.0)),
        ]);
        let mut absolute_parent = element(
            "absolute-parent",
            "div",
            vec![sm::Node::Element(absolute_icon)],
        );
        absolute_parent.style.extend([
            declaration(sm::StyleProperty::Position, keyword("relative")),
            declaration(sm::StyleProperty::Width, px(300.0)),
            declaration(sm::StyleProperty::Height, px(100.0)),
        ]);

        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(block_icon),
                sm::Node::Element(flex),
                sm::Node::Element(grid),
                sm::Node::Element(absolute_parent),
            ],
        );
        let tree = layout_test_tree(root);
        for id in ["block-icon", "flex-icon", "grid-icon", "absolute-icon"] {
            assert_unknown_zero_replaced(&tree, id);
        }
    }

    #[test]
    fn unproven_aspect_ratio_keeps_container_path_svg_size_unknown() {
        let mut icon = svg_with_shape("ratio-icon");
        icon.style.extend([
            declaration(sm::StyleProperty::Display, keyword("block")),
            declaration(sm::StyleProperty::Width, px(20.0)),
            declaration(
                sm::StyleProperty::AspectRatio,
                unproven_test_length("aspect-ratio: var(--missing-ratio)"),
            ),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(icon)]);
        let tree = layout_test_tree(root);
        assert_unknown_zero_replaced(&tree, "ratio-icon");
    }

    #[test]
    fn block_replaced_elements_split_inline_content_into_anonymous_blocks() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn chrome_image(id: &str) -> sm::Element {
            let mut image = element(id, "img", Vec::new());
            image.props.insert("width".to_owned(), literal("100"));
            image.props.insert("height".to_owned(), literal("50"));
            image
                .style
                .push(declaration(sm::StyleProperty::Display, keyword("block")));
            image
        }
        fn paragraph(id: &str, children: Vec<sm::Node>) -> sm::Element {
            let mut paragraph = element(id, "p", children);
            paragraph.style.extend([
                declaration(sm::StyleProperty::Width, px(300.0)),
                declaration(sm::StyleProperty::FontSize, px(10.0)),
                declaration(sm::StyleProperty::LineHeight, px(10.0)),
            ]);
            paragraph
        }

        // Chrome 158.0.8127.108 (headless, macOS, 2026-06-28), measured with
        // font:10px/10px monospace and p{width:300px;margin:0}: in
        // `before<img width=100 height=50 style=display:block>after`, Chrome
        // reports p 300x70 and img 100x50 at y=10. `<p><img ...></p>` reports
        // p 300x50 and img at y=0. Nesting the same content in a non-atomic
        // inline `<span>` produces the same split geometry.
        let direct = paragraph(
            "direct",
            vec![
                text("direct-before", "before"),
                sm::Node::Element(chrome_image("direct-image")),
                text("direct-after", "after"),
            ],
        );
        let only = paragraph("only", vec![sm::Node::Element(chrome_image("only-image"))]);
        let nested_inline = paragraph(
            "nested",
            vec![sm::Node::Element(element(
                "nested-span",
                "span",
                vec![
                    text("nested-before", "before"),
                    sm::Node::Element(chrome_image("nested-image")),
                    text("nested-after", "after"),
                ],
            ))],
        );
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(direct),
                sm::Node::Element(only),
                sm::Node::Element(nested_inline),
            ],
        );
        let tree = layout_test_tree(root);
        for (paragraph, image, paragraph_height, image_y) in [
            ("direct", "direct-image", 70.0, 10.0),
            ("only", "only-image", 50.0, 0.0),
            ("nested", "nested-image", 70.0, 10.0),
        ] {
            let paragraph_box = box_by_id(&tree, paragraph);
            let image_box = box_by_id(&tree, image);
            assert!(
                (paragraph_box.width - 300.0).abs() < 0.01,
                "{paragraph_box:?}"
            );
            assert!(
                (paragraph_box.height - paragraph_height).abs() < 0.01,
                "{paragraph}: {paragraph_box:?}"
            );
            assert!(
                (image_box.x - paragraph_box.x).abs() < 0.01,
                "{image_box:?}"
            );
            assert!(
                (image_box.y - paragraph_box.y - image_y).abs() < 0.01,
                "{image}: {image_box:?} in {paragraph_box:?}"
            );
            assert!((image_box.width - 100.0).abs() < 0.01, "{image_box:?}");
            assert!((image_box.height - 50.0).abs() < 0.01, "{image_box:?}");
            assert!(image_box.unresolved.is_empty(), "{image_box:?}");
        }
    }
    fn inline_percent_control(
        parent_width: Option<sm::StyleValue>,
        child_height: Option<sm::StyleValue>,
        child_sizing: &str,
        extra: Vec<sm::StyleDeclaration>,
    ) -> BoxTree {
        use sm::StyleProperty as P;
        let mut input = element("field", "input", vec![]);
        input.style.extend([
            declaration(P::Display, keyword("inline-block")),
            declaration(P::BoxSizing, keyword(child_sizing)),
            declaration(P::Width, length(50.0, sm::LengthUnit::Percent)),
            declaration(P::BorderLeftWidth, px(1.)),
            declaration(P::BorderRightWidth, px(1.)),
            declaration(P::PaddingStart, px(10.0)),
            declaration(P::PaddingEnd, px(6.0)),
            declaration(P::PaddingTop, px(3.0)),
            declaration(P::PaddingBottom, px(1.0)),
        ]);
        if let Some(height) = child_height {
            input.style.push(declaration(P::Height, height));
        }
        input.style.extend(extra);
        let mut host = element("host", "div", vec![sm::Node::Element(input)]);
        host.style.extend([
            declaration(P::Display, keyword("block")),
            declaration(P::BoxSizing, keyword("border-box")),
            declaration(P::PaddingStart, px(12.0)),
            declaration(P::PaddingEnd, px(8.0)),
        ]);
        if let Some(width) = parent_width {
            host.style.push(declaration(P::Width, width));
        }
        layout_test_tree(element("root", "div", vec![sm::Node::Element(host)]))
    }

    #[test]
    fn inline_percent_width_uses_the_definite_content_box_without_a_natural_size() {
        for (sizing, width, height) in [("border-box", 110., 32.), ("content-box", 128., 36.)] {
            let tree = inline_percent_control(Some(px(240.)), Some(px(32.)), sizing, vec![]);
            let host = box_by_id(&tree, "host");
            let field = box_by_id(&tree, "field");
            assert!(
                (field.width - width).abs() < 0.01 && (field.height - height).abs() < 0.01,
                "{field:?}"
            );
            assert!((field.x - host.x - 12.).abs() < 0.01, "{field:?}");
            assert!(
                host.unresolved.is_empty() && field.unresolved.is_empty(),
                "{host:?}"
            );
        }
    }

    #[test]
    fn inline_percent_width_keeps_unproven_bases_and_constraints_unknown() {
        use sm::StyleProperty as P;
        for (basis, height, extra) in [
            (None, Some(px(32.)), vec![]),
            (
                Some(length(80., sm::LengthUnit::Percent)),
                Some(px(32.)),
                vec![],
            ),
            (Some(px(240.)), None, vec![]),
            (
                Some(px(240.)),
                Some(px(32.)),
                vec![declaration(
                    P::PaddingBottom,
                    length(10., sm::LengthUnit::Percent),
                )],
            ),
            (
                Some(px(240.)),
                Some(px(32.)),
                vec![declaration(P::MinWidth, px(160.))],
            ),
            (
                Some(px(240.)),
                Some(px(32.)),
                vec![declaration(
                    P::PaddingEnd,
                    length(10., sm::LengthUnit::Percent),
                )],
            ),
        ] {
            let tree = inline_percent_control(basis, height, "border-box", extra);
            let field = box_by_id(&tree, "field");
            assert!(
                field
                    .unresolved
                    .iter()
                    .any(|s| s.starts_with(REPLACED_SIZE_UNKNOWN)),
                "{field:?}"
            );
        }
    }

    #[test]
    fn percentage_width_replaced_child_of_definite_atomic_inline_resolves_against_it() {
        fn literal_number(value: u64) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::Number(value.into()),
            }
        }
        let mut image = element("avatar-image", "img", Vec::new());
        image
            .props
            .insert("intrinsicWidth".to_owned(), literal_number(128));
        image
            .props
            .insert("intrinsicHeight".to_owned(), literal_number(128));
        image.style.extend([
            declaration(
                sm::StyleProperty::Width,
                length(100.0, sm::LengthUnit::Percent),
            ),
            declaration(sm::StyleProperty::Height, keyword("auto")),
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        ]);
        let mut avatar = element("avatar", "span", vec![sm::Node::Element(image)]);
        avatar.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-flex")),
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(40.0)),
            declaration(sm::StyleProperty::BoxSizing, keyword("border-box")),
        ]);
        let root = element("root", "div", vec![sm::Node::Element(avatar)]);
        let tree = layout_test_tree(root);
        let avatar_box = box_by_id(&tree, "avatar");
        let image_box = box_by_id(&tree, "avatar-image");
        assert!((avatar_box.width - 40.0).abs() < 0.01, "{avatar_box:?}");
        assert!((image_box.width - 40.0).abs() < 0.01, "{image_box:?}");
        assert!((image_box.height - 40.0).abs() < 0.01, "{image_box:?}");
        assert!((image_box.x - avatar_box.x).abs() < 0.01, "{image_box:?}");
        assert!((image_box.y - avatar_box.y).abs() < 0.01, "{image_box:?}");
        assert!(image_box.unresolved.is_empty(), "{image_box:?}");
        assert!(avatar_box.unresolved.is_empty(), "{avatar_box:?}");
    }

    #[test]
    fn block_display_svg_inside_atomic_inline_boxes_is_sized_from_css() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn icon(id: &str, width: f64) -> sm::Element {
            let mut icon = element(id, "svg", Vec::new());
            icon.props.insert("width".to_owned(), literal("1em"));
            icon.props.insert("height".to_owned(), literal("1em"));
            icon.props
                .insert("viewBox".to_owned(), literal("0 0 24 24"));
            icon.style.extend([
                declaration(sm::StyleProperty::Display, keyword("block")),
                declaration(sm::StyleProperty::Width, length(width, sm::LengthUnit::Rem)),
                declaration(
                    sm::StyleProperty::Height,
                    length(width, sm::LengthUnit::Rem),
                ),
                declaration(sm::StyleProperty::VerticalAlign, keyword("middle")),
            ]);
            icon
        }

        // Chrome 158 headless/macOS verification of the neutral fixture: a 20x20 block
        // SVG in an 8px-padding inline-block button gives a 36x36 button with the SVG at
        // content offset (8,8), not a 24px line-box height.
        let mut button = element(
            "button",
            "button",
            vec![sm::Node::Element(icon("button-icon", 1.25))],
        );
        button.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-block")),
            declaration(sm::StyleProperty::PaddingStart, px(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
            declaration(sm::StyleProperty::PaddingTop, px(8.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
            declaration(sm::StyleProperty::FontSize, px(16.0)),
            declaration(sm::StyleProperty::LineHeight, px(24.0)),
        ]);
        let button_case = element("button-case", "div", vec![sm::Node::Element(button)]);

        // The same fixture uses a 16x16 block SVG in an inline-flex badge. Flex items are
        // blockified rather than becoming inline boxes, but their definite replaced size is
        // still a sizing input to the atomic inline badge.
        let mut badge = element(
            "badge",
            "span",
            vec![
                sm::Node::Element(icon("badge-icon", 1.0)),
                text("badge-text", "abcdef"),
            ],
        );
        badge.style.extend([
            declaration(sm::StyleProperty::Display, keyword("inline-flex")),
            declaration(sm::StyleProperty::PaddingStart, px(12.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(12.0)),
            declaration(sm::StyleProperty::PaddingTop, px(4.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(4.0)),
            declaration(sm::StyleProperty::BorderLeftWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderTopWidth, px(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, px(1.0)),
            declaration(sm::StyleProperty::FontSize, px(14.0)),
            declaration(sm::StyleProperty::LineHeight, px(20.0)),
        ]);
        let badge_case = element("badge-case", "div", vec![sm::Node::Element(badge)]);
        let root = element(
            "root",
            "div",
            vec![
                sm::Node::Element(button_case),
                sm::Node::Element(badge_case),
            ],
        );
        let tree = layout_test_tree(root);

        let button_box = box_by_id(&tree, "button");
        let button_icon = box_by_id(&tree, "button-icon");
        assert!((button_box.width - 36.0).abs() < 0.01, "{button_box:?}");
        assert!((button_box.height - 36.0).abs() < 0.01, "{button_box:?}");
        assert!((button_icon.width - 20.0).abs() < 0.01, "{button_icon:?}");
        assert!((button_icon.height - 20.0).abs() < 0.01, "{button_icon:?}");
        assert!(
            (button_icon.x - button_box.x - 8.0).abs() < 0.01,
            "{button_icon:?} in {button_box:?}"
        );
        assert!(
            (button_icon.y - button_box.y - 8.0).abs() < 0.01,
            "{button_icon:?} in {button_box:?}"
        );
        assert!(button_box.unresolved.is_empty(), "{button_box:?}");
        assert!(button_icon.unresolved.is_empty(), "{button_icon:?}");

        let badge_box = box_by_id(&tree, "badge");
        let badge_icon = box_by_id(&tree, "badge-icon");
        assert!((badge_icon.width - 16.0).abs() < 0.01, "{badge_icon:?}");
        assert!((badge_icon.height - 16.0).abs() < 0.01, "{badge_icon:?}");
        assert!((badge_box.height - 30.0).abs() < 0.01, "{badge_box:?}");
        assert!(badge_box.width > 16.0 + 26.0, "{badge_box:?}");
        assert!(badge_icon.unresolved.is_empty(), "{badge_icon:?}");
        assert!(badge_box.unresolved.is_empty(), "{badge_box:?}");
    }

    #[test]
    fn block_display_svg_inside_atomic_content_uses_container_layout() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        fn icon(id: &str) -> sm::Element {
            let mut icon = element(id, "svg", Vec::new());
            icon.props
                .insert("viewBox".to_owned(), literal("0 0 24 24"));
            icon.style.extend([
                declaration(sm::StyleProperty::Display, keyword("block")),
                declaration(sm::StyleProperty::Width, px(20.0)),
                declaration(sm::StyleProperty::Height, px(20.0)),
            ]);
            icon
        }
        fn atomic(id: &str, display: &str, children: Vec<sm::Node>) -> sm::Node {
            let mut atomic = element(id, "span", children);
            atomic.style.extend([
                declaration(sm::StyleProperty::Display, keyword(display)),
                declaration(sm::StyleProperty::PaddingStart, px(8.0)),
                declaration(sm::StyleProperty::PaddingEnd, px(8.0)),
                declaration(sm::StyleProperty::PaddingTop, px(8.0)),
                declaration(sm::StyleProperty::PaddingBottom, px(8.0)),
                declaration(sm::StyleProperty::FontSize, px(16.0)),
                declaration(sm::StyleProperty::LineHeight, px(24.0)),
            ]);
            sm::Node::Element(atomic)
        }
        fn column(children: Vec<sm::Node>) -> sm::Node {
            let mut column = element("column", "span", children);
            column.style.extend([
                declaration(sm::StyleProperty::Display, keyword("inline-flex")),
                declaration(sm::StyleProperty::Direction, keyword("column")),
            ]);
            sm::Node::Element(column)
        }

        // In an inline-block the block SVG and the text are stacked as two block boxes
        // (CSS 2.1 §9.2.1.1); a nested inline wrapper is split by its block child; and a
        // column flex container stacks its items. The independent container layout proves
        // those placements instead of treating the atomic content as one flat inline run.
        let root = element(
            "root",
            "div",
            vec![
                atomic(
                    "with-text",
                    "inline-block",
                    vec![
                        sm::Node::Element(icon("with-text-icon")),
                        text("with-text-label", "Label"),
                    ],
                ),
                atomic(
                    "wrapped",
                    "inline-flex",
                    vec![sm::Node::Element(element(
                        "wrapper",
                        "span",
                        vec![
                            sm::Node::Element(icon("wrapped-icon")),
                            text("wrapped-label", "Label"),
                        ],
                    ))],
                ),
                column(vec![
                    sm::Node::Element(icon("column-icon")),
                    text("column-label", "Label"),
                ]),
                atomic(
                    "spaced",
                    "inline-block",
                    vec![
                        text("spaced-before", " \n  "),
                        sm::Node::Element(icon("spaced-icon")),
                        text("spaced-after", "\n"),
                    ],
                ),
            ],
        );
        let tree = layout_test_tree(root);
        for id in ["with-text-icon", "wrapped-icon", "column-icon"] {
            let icon = box_by_id(&tree, id);
            assert!(icon.unresolved.is_empty(), "{icon:?}");
        }

        let with_text = box_by_id(&tree, "with-text");
        let with_text_icon = box_by_id(&tree, "with-text-icon");
        assert!((with_text.width - 57.6).abs() < 0.01, "{with_text:?}");
        assert!((with_text.height - 60.0).abs() < 0.01, "{with_text:?}");
        assert!(
            (with_text_icon.x - with_text.x - 8.0).abs() < 0.01
                && (with_text_icon.y - with_text.y - 8.0).abs() < 0.01,
            "{with_text_icon:?} in {with_text:?}"
        );

        let wrapped = box_by_id(&tree, "wrapped");
        let wrapper = box_by_id(&tree, "wrapper");
        let wrapped_icon = box_by_id(&tree, "wrapped-icon");
        assert!((wrapped.width - 57.6).abs() < 0.01, "{wrapped:?}");
        assert!((wrapped.height - 60.0).abs() < 0.01, "{wrapped:?}");
        assert!(
            (wrapper.x - wrapped.x - 8.0).abs() < 0.01
                && (wrapper.y - wrapped.y - 8.0).abs() < 0.01
                && (wrapper.height - 44.0).abs() < 0.01,
            "{wrapper:?} in {wrapped:?}"
        );
        assert!(
            (wrapped_icon.x - wrapper.x).abs() < 0.01 && (wrapped_icon.y - wrapper.y).abs() < 0.01,
            "{wrapped_icon:?} in {wrapper:?}"
        );

        let column = box_by_id(&tree, "column");
        let column_icon = box_by_id(&tree, "column-icon");
        let column_label = box_by_id(&tree, "column-label");
        assert!((column.width - 41.6).abs() < 0.01, "{column:?}");
        assert!((column.height - 39.2).abs() < 0.01, "{column:?}");
        assert!(
            (column_icon.x - column.x).abs() < 0.01
                && (column_icon.y - column.y).abs() < 0.01
                && (column_label.y - column_icon.y - 20.0).abs() < 0.01,
            "{column_icon:?} and {column_label:?} in {column:?}"
        );

        // Collapsible white space beside the sole block child generates no box
        // (CSS 2.1 §9.2.2.1): the box is still the 36x36 the sole child proves.
        let spaced = box_by_id(&tree, "spaced");
        let spaced_icon = box_by_id(&tree, "spaced-icon");
        assert!(spaced_icon.unresolved.is_empty(), "{spaced_icon:?}");
        assert!((spaced.width - 36.0).abs() < 0.01, "{spaced:?}");
        assert!((spaced.height - 36.0).abs() < 0.01, "{spaced:?}");
    }

    #[test]
    fn auto_sized_atomic_inline_includes_nested_svg_replaced_size() {
        fn literal(value: &str) -> sm::Expr {
            sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }
        }
        // SVG 2 §8.12 makes the geometry attributes sizing inputs; CSS 2.1 §9.2.2 makes the
        // inline-block atomic in the parent line while its own content still sizes it.
        let mut icon = element("icon", "svg", Vec::new());
        icon.props.insert("width".to_owned(), literal("16"));
        icon.props.insert("height".to_owned(), literal("16"));
        let mut button = element("button", "button", vec![sm::Node::Element(icon)]);
        button.style = vec![
            declaration(sm::StyleProperty::Display, keyword("inline-block")),
            declaration(sm::StyleProperty::Position, keyword("relative")),
        ];
        let root = element("root", "div", vec![sm::Node::Element(button)]);
        let tree = layout_test_tree(root);
        let button_box = box_by_id(&tree, "button");
        let icon_box = box_by_id(&tree, "icon");
        assert!((button_box.width - 16.0).abs() < 0.01, "{button_box:?}");
        assert!((icon_box.width - 16.0).abs() < 0.01, "{icon_box:?}");
        assert!((icon_box.height - 16.0).abs() < 0.01, "{icon_box:?}");
        assert!(icon_box.unresolved.is_empty(), "{icon_box:?}");
    }

    #[test]
    fn absolutely_positioned_flex_child_inside_inline_flex_button_has_a_box() {
        let mut badge = element("badge", "span", vec![text("badge-text", "2")]);
        badge.style = vec![
            declaration(sm::StyleProperty::Display, keyword("flex")),
            declaration(sm::StyleProperty::Position, keyword("absolute")),
            declaration(sm::StyleProperty::Width, px(20.0)),
            declaration(sm::StyleProperty::Height, px(20.0)),
            declaration(sm::StyleProperty::Top, px(-4.0)),
            declaration(sm::StyleProperty::Right, px(-4.0)),
        ];
        let mut button = element(
            "button",
            "button",
            vec![text("button-text", "Open"), sm::Node::Element(badge)],
        );
        button.style = vec![
            declaration(sm::StyleProperty::Display, keyword("inline-flex")),
            declaration(sm::StyleProperty::Position, keyword("relative")),
            declaration(sm::StyleProperty::Width, px(40.0)),
            declaration(sm::StyleProperty::Height, px(24.0)),
            declaration(sm::StyleProperty::PaddingStart, px(5.0)),
            declaration(sm::StyleProperty::PaddingEnd, px(5.0)),
            declaration(sm::StyleProperty::PaddingTop, px(3.0)),
            declaration(sm::StyleProperty::PaddingBottom, px(3.0)),
        ];
        let root = element("root", "div", vec![sm::Node::Element(button)]);
        let tree = layout_test_tree(root);
        let badge_box = box_by_id(&tree, "badge");
        assert_eq!(badge_box.width, 20.0, "{badge_box:?}");
        assert_eq!(badge_box.height, 20.0, "{badge_box:?}");
        assert_eq!(badge_box.x, 34.0, "{badge_box:?}");
        assert_eq!(badge_box.y, -4.0, "{badge_box:?}");
    }
    fn multicol_card(id: &str, height: f64, avoid: bool) -> sm::Node {
        let mut card = element(id, "div", vec![text(&format!("{id}-text"), "card")]);
        card.style
            .push(declaration(sm::StyleProperty::Height, px(height)));
        if avoid {
            card.style.push(declaration(
                sm::StyleProperty::BreakInside,
                keyword("avoid"),
            ));
        }
        sm::Node::Element(card)
    }

    #[test]
    fn multicol_balances_whole_break_inside_avoid_boxes_in_flow_order() {
        let mut container = element(
            "columns",
            "div",
            vec![
                multicol_card("card-1", 100.0, true),
                multicol_card("card-2", 120.0, true),
                multicol_card("card-3", 80.0, true),
                multicol_card("card-4", 60.0, true),
                multicol_card("card-5", 40.0, true),
            ],
        );
        container.style.push(declaration(
            sm::StyleProperty::ColumnCount,
            sm::StyleValue::Number { value: 3.0 },
        ));
        container
            .style
            .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
        let tree = layout_test_tree(container);
        let container_box = box_by_id(&tree, "columns");
        assert!(
            (container_box.height - 180.0).abs() < 0.5,
            "{container_box:?}"
        );
        let expected = [
            ("card-1", 0.0, 0.0),
            ("card-2", 170.0, 0.0),
            ("card-3", 340.0, 0.0),
            ("card-4", 340.0, 80.0),
            ("card-5", 340.0, 140.0),
        ];
        for (id, x, y) in expected {
            let card = box_by_id(&tree, id);
            assert!(
                (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
                "{id}: expected ({x},{y}), got ({},{})",
                card.x,
                card.y
            );
            assert!((card.width - 160.0).abs() < 0.5, "{id}: {}", card.width);
            let line = card.text_lines.first().expect("card text line");
            assert!(
                line.x.abs() < 0.5 && line.y.abs() < 0.5 && line.baseline > 0.0,
                "{id} node-relative line: {line:?}"
            );
        }
    }

    #[test]
    fn multicol_balance_counts_margins_inside_columns_and_truncates_them_at_breaks() {
        let children = [100.0, 120.0, 80.0, 60.0, 40.0]
            .iter()
            .enumerate()
            .map(|(index, height)| {
                let mut card = element(&format!("margin-card-{}", index + 1), "div", Vec::new());
                card.style
                    .push(declaration(sm::StyleProperty::Height, px(*height)));
                card.style
                    .push(declaration(sm::StyleProperty::MarginBottom, px(12.0)));
                card.style.push(declaration(
                    sm::StyleProperty::BreakInside,
                    keyword("avoid"),
                ));
                sm::Node::Element(card)
            })
            .collect();
        let mut container = element("margin-columns", "div", children);
        container.style.push(declaration(
            sm::StyleProperty::ColumnCount,
            sm::StyleValue::Number { value: 3.0 },
        ));
        container
            .style
            .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
        let tree = layout_test_tree(container);
        let container_box = box_by_id(&tree, "margin-columns");
        assert!(
            (container_box.height - 204.0).abs() < 0.5,
            "{container_box:?}"
        );
        for (id, x, y) in [
            ("margin-card-1", 0.0, 0.0),
            ("margin-card-2", 170.0, 0.0),
            ("margin-card-3", 340.0, 0.0),
            ("margin-card-4", 340.0, 92.0),
            ("margin-card-5", 340.0, 164.0),
        ] {
            let card = box_by_id(&tree, id);
            assert!(
                (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
                "{id}: expected ({x},{y}), got ({},{})",
                card.x,
                card.y
            );
        }
    }

    #[test]
    fn multicol_column_fill_auto_uses_the_definite_column_height() {
        let children = [40.0, 50.0, 30.0]
            .iter()
            .enumerate()
            .map(|(index, height)| {
                let mut card = element(&format!("fill-card-{}", index + 1), "div", Vec::new());
                card.style
                    .push(declaration(sm::StyleProperty::Height, px(*height)));
                card.style.push(declaration(
                    sm::StyleProperty::BreakInside,
                    keyword("avoid"),
                ));
                sm::Node::Element(card)
            })
            .collect();
        let mut container = element("fill-columns", "div", children);
        container.style.extend([
            declaration(
                sm::StyleProperty::ColumnCount,
                sm::StyleValue::Number { value: 2.0 },
            ),
            declaration(sm::StyleProperty::ColumnFill, keyword("auto")),
            declaration(sm::StyleProperty::ColumnGap, px(10.0)),
            declaration(sm::StyleProperty::Height, px(100.0)),
        ]);
        let tree = layout_test_tree(container);
        assert!(
            (box_by_id(&tree, "fill-columns").height - 100.0).abs() < 0.5,
            "{tree:#?}"
        );
        for (id, x, y) in [
            ("fill-card-1", 0.0, 0.0),
            ("fill-card-2", 0.0, 40.0),
            ("fill-card-3", 255.0, 0.0),
        ] {
            let card = box_by_id(&tree, id);
            assert!(
                (card.x - x).abs() < 0.5 && (card.y - y).abs() < 0.5,
                "{id}: expected ({x},{y}), got ({},{})",
                card.x,
                card.y
            );
        }
    }

    #[test]
    fn multicol_column_width_drives_used_count_and_width() {
        let children = (1..=4)
            .map(|index| multicol_card(&format!("width-card-{index}"), 20.0, true))
            .collect();
        let mut container = element("width-columns", "div", children);
        container
            .style
            .push(declaration(sm::StyleProperty::ColumnWidth, px(100.0)));
        container
            .style
            .push(declaration(sm::StyleProperty::ColumnGap, px(10.0)));
        let tree = layout_test_tree(container);
        let first = box_by_id(&tree, "width-card-1");
        let fourth = box_by_id(&tree, "width-card-4");
        assert!((first.width - 117.5).abs() < 0.75, "{}", first.width);
        assert!((fourth.x - 382.5).abs() < 0.75, "{}", fourth.x);
    }

    #[test]
    fn multicol_single_breakable_child_stays_explicitly_unresolved() {
        let mut container = element(
            "single-breakable-columns",
            "div",
            vec![multicol_card("single-breakable", 50.0, false)],
        );
        container.style.push(declaration(
            sm::StyleProperty::ColumnCount,
            sm::StyleValue::Number { value: 2.0 },
        ));
        let tree = layout_test_tree(container);
        for id in ["single-breakable-columns", "single-breakable"] {
            let node = box_by_id(&tree, id);
            assert!(
                node.unresolved
                    .iter()
                    .any(|entry| entry.contains("breakable block content would fragment")),
                "{id}: {node:?}"
            );
        }
    }

    #[test]
    fn multicol_breakable_and_spanning_children_stay_explicitly_unresolved() {
        let mut spanning = element("spanner", "div", Vec::new());
        spanning
            .style
            .push(declaration(sm::StyleProperty::ColumnSpan, keyword("all")));
        spanning.style.push(declaration(
            sm::StyleProperty::BreakInside,
            keyword("avoid"),
        ));
        let mut container = element(
            "unresolved-columns",
            "div",
            vec![
                multicol_card("breakable", 50.0, false),
                sm::Node::Element(spanning),
            ],
        );
        container.style.push(declaration(
            sm::StyleProperty::ColumnCount,
            sm::StyleValue::Number { value: 2.0 },
        ));
        let tree = layout_test_tree(container);
        let container_box = box_by_id(&tree, "unresolved-columns");
        assert!(
            container_box
                .unresolved
                .iter()
                .any(|entry| entry.contains("multicol unresolved")),
            "{container_box:?}"
        );
        let breakable = box_by_id(&tree, "breakable");
        assert!(
            breakable
                .unresolved
                .iter()
                .any(|entry| entry.contains("fragment across columns")),
            "{breakable:?}"
        );
        let spanner = box_by_id(&tree, "spanner");
        assert!(
            spanner
                .unresolved
                .iter()
                .any(|entry| entry.contains("column-span all")),
            "{spanner:?}"
        );
    }
}

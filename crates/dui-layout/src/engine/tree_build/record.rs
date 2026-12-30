//! What the builder remembers about each box besides its solver style.

use crate::{
    containing_block::PositionedContainer,
    engine::{
        anchor,
        container_units::length_evidence::value_has_container_query,
        decoration_area, float_shape, glyph_space,
        inline::{
            items::{InlineItem, InlineToken},
            line_align::{LineAlign, Overlong},
            line_box::{InlineStrut, fallback_inline_strut},
        },
        line_clamp,
        list_marker::PreparedListMarker,
        multicol,
        output::{BlockEllipsisAnchor, EdgeSizes, TextLineFragment},
        scroll,
        style_values::{css_size_auto, keyword},
        table::BoxArea,
        text_box_edge::TextBoxEdge,
        truncation,
    },
    measure::TextStyle,
    style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use taffy::NodeId;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::engine) struct StyleOverrideFacts {
    pub(in crate::engine) grid_template_columns: bool,
    pub(in crate::engine) row_gap: bool,
    pub(in crate::engine) column_gap: bool,
    pub(in crate::engine) border_top_width: bool,
    pub(in crate::engine) border_right_width: bool,
    pub(in crate::engine) border_bottom_width: bool,
    pub(in crate::engine) border_left_width: bool,
}

pub(super) fn style_override_facts(style: &ComputedStyle) -> StyleOverrideFacts {
    let present = |property| {
        style.values.contains_key(&property) || style.unresolved_values.contains_key(&property)
    };
    StyleOverrideFacts {
        grid_template_columns: present(sm::StyleProperty::GridTemplateColumns),
        row_gap: present(sm::StyleProperty::RowGap),
        column_gap: present(sm::StyleProperty::ColumnGap),
        border_top_width: present(sm::StyleProperty::BorderTopWidth),
        border_right_width: present(sm::StyleProperty::BorderRightWidth),
        border_bottom_width: present(sm::StyleProperty::BorderBottomWidth),
        border_left_width: present(sm::StyleProperty::BorderLeftWidth),
    }
}

#[derive(Clone, Debug)]
pub(in crate::engine) struct Record {
    pub(in crate::engine) model_id: String,
    /// See [`BoxNode::image_view_box`].
    pub(in crate::engine) image_view_box: Option<BoxArea>,
    pub(in crate::engine) kind: String,
    pub(in crate::engine) tag: Option<String>,
    pub(in crate::engine) taffy: NodeId,
    pub(in crate::engine) parent: Option<NodeId>,
    pub(in crate::engine) unresolved: Vec<String>,
    pub(in crate::engine) inline_items: Vec<InlineItem>,
    pub(in crate::engine) inline_tokens: Vec<InlineToken>,
    pub(in crate::engine) list_marker: Option<PreparedListMarker>,
    pub(in crate::engine) inline_align: Option<String>,
    pub(in crate::engine) inline_align_last: Option<String>,
    pub(in crate::engine) inline_justify: glyph_space::Justify,
    pub(in crate::engine) inline_overlong: Overlong,
    pub(in crate::engine) inline_vertical_align: Option<String>,
    pub(in crate::engine) inline_no_wrap: bool,
    pub(in crate::engine) paint_transform: Option<crate::transform::TransformStyle>,
    pub(in crate::engine) order: i64,
    pub(in crate::engine) resolved_insets: Option<std::sync::Arc<crate::InsetExpressions>>,
    pub(in crate::engine) unresolved_values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    pub(in crate::engine) font_size: f64,
    pub(in crate::engine) font: FontUnitMetrics,
    pub(in crate::engine) container_strut: InlineStrut,
    pub(in crate::engine) effective_zoom: f64,
    pub(in crate::engine) positioned: bool,
    pub(in crate::engine) position: Option<String>,
    /// See [`needs_containing_block`].
    pub(in crate::engine) needs_containing_block: bool,
    pub(in crate::engine) float: Option<String>,
    pub(in crate::engine) transformed: bool,
    /// The positioned descendants this box is the containing block of.
    pub(in crate::engine) contains: crate::containing_block::PositionedContainer,
    /// The scroll container, snap and initial-target styles of the element, if any.
    pub(in crate::engine) scroll: Option<Box<scroll::ScrollStyle>>,
    /// The anchor names, scopes and anchored placement of the element, if any.
    pub(in crate::engine) anchor: Option<Box<anchor::AnchorStyle>>,
    /// Rendered in the top layer (`topLayer: auto`), against the viewport.
    pub(in crate::engine) top_layer: bool,
    /// The contents are laid out apart from the box, so a place that no inset gives counts
    /// from it.
    pub(in crate::engine) contents_apart: bool,
    /// Hidden by `placementVisibility`; set by the anchor pass.
    pub(in crate::engine) placement_hidden: bool,
    /// The model id of the default anchor the anchor pass placed the box against.
    pub(in crate::engine) placement_anchor: Option<String>,
    pub(in crate::engine) display: Option<String>,
    pub(in crate::engine) break_inside: Option<String>,
    pub(in crate::engine) fragmentation: multicol::FragmentStyle,
    pub(in crate::engine) wrap_shape: Option<float_shape::WrapInput>,
    pub(in crate::engine) column_span: Option<String>,
    pub(in crate::engine) column_count: Option<f64>,
    pub(in crate::engine) column_width: Option<f64>,
    pub(in crate::engine) column_fill: Option<String>,
    pub(in crate::engine) column_gap: Option<f64>,
    pub(in crate::engine) width_auto: Option<bool>,
    pub(in crate::engine) height_auto: Option<bool>,
    pub(in crate::engine) percentage_height_basis: bool,
    pub(in crate::engine) border_box: bool,
    pub(in crate::engine) scrollbar: EdgeSizes,
    pub(in crate::engine) scrollbar_content_shift: (f64, f64),
    pub(in crate::engine) scrollbar_inline_unknowns: Vec<String>,
    pub(in crate::engine) scrollbar_block_unknowns: Vec<String>,
    /// Whether the box has a vertical scrollbar waits for whether its contents overflow it.
    pub(in crate::engine) vertical_bar_open: bool,
    pub(in crate::engine) overflow_x: Option<String>,
    pub(in crate::engine) overflow_y: Option<String>,
    pub(in crate::engine) container_type: Option<String>,
    pub(in crate::engine) container_type_unknown: bool,
    pub(in crate::engine) overrides: StyleOverrideFacts,
    pub(in crate::engine) max_lines: Option<usize>,
    pub(in crate::engine) block_ellipsis: bool,
    pub(in crate::engine) clamp: line_clamp::Clamp,
    pub(in crate::engine) inline_truncation: bool,
    pub(in crate::engine) inline_truncation_overflow_x: Option<String>,
    pub(in crate::engine) inline_truncation_overflow_y: Option<String>,
    pub(in crate::engine) inline_rtl: bool,
    pub(in crate::engine) text_box_edge: TextBoxEdge,
    pub(in crate::engine) inline_container_style: TextStyle,
    pub(in crate::engine) inline_truncations: BTreeMap<usize, InlineTruncationLine>,
    pub(in crate::engine) truncation_position: truncation::Position,
    /// The declared `decorationArea`, resolved once the box is sized.
    pub(in crate::engine) decoration_area: Option<decoration_area::Spec>,
    /// The notch cut into one of the box's edges (`edgeCutout`), resolved once it is sized.
    pub(in crate::engine) edge_cutout: Option<crate::edge_cutout::Spec>,
}

#[derive(Clone, Debug, Default)]
pub(in crate::engine) struct InlineTruncationLine {
    pub(in crate::engine) fragments: Vec<TextLineFragment>,
    pub(in crate::engine) hidden_items: BTreeSet<usize>,
    pub(in crate::engine) anchor: Option<BlockEllipsisAnchor>,
    /// The ellipsis stands for the lines a line clamp hides.
    pub(in crate::engine) clamped: bool,
}

impl Record {
    /// A record of a box with no style of its own.
    pub(in crate::engine) fn unstyled(
        taffy: NodeId,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Self {
        Self {
            image_view_box: None,
            model_id: String::new(),
            kind: String::new(),
            tag: None,
            taffy,
            parent: None,
            unresolved: Vec::new(),
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker: None,
            inline_align: None,
            inline_align_last: None,
            inline_justify: Default::default(),
            inline_overlong: Default::default(),
            inline_vertical_align: None,
            inline_no_wrap: false,
            paint_transform: None,
            order: 0,
            resolved_insets: None,
            unresolved_values: BTreeMap::new(),
            font_size,
            font: env.font,
            container_strut: fallback_inline_strut(env.font.lh.unwrap_or(font_size * 1.2)),
            effective_zoom: env.zoom,
            positioned: false,
            position: None,
            needs_containing_block: true,
            float: None,
            transformed: false,
            contains: PositionedContainer::default(),
            scroll: None,
            anchor: None,
            top_layer: false,
            contents_apart: false,
            placement_hidden: false,
            placement_anchor: None,
            display: None,
            break_inside: None,
            fragmentation: multicol::FragmentStyle::default(),
            wrap_shape: None,
            column_span: None,
            column_count: None,
            column_width: None,
            column_fill: None,
            column_gap: None,
            width_auto: None,
            height_auto: None,
            percentage_height_basis: false,
            border_box: false,
            scrollbar: EdgeSizes::default(),
            scrollbar_content_shift: (0.0, 0.0),
            scrollbar_inline_unknowns: Vec::new(),
            scrollbar_block_unknowns: Vec::new(),
            vertical_bar_open: false,
            overflow_x: None,
            overflow_y: None,
            container_type: None,
            container_type_unknown: false,
            overrides: StyleOverrideFacts::default(),
            max_lines: None,
            block_ellipsis: false,
            clamp: line_clamp::Clamp::default(),
            inline_truncation: false,
            inline_truncation_overflow_x: None,
            inline_truncation_overflow_y: None,
            inline_rtl: false,
            text_box_edge: TextBoxEdge::default(),
            inline_container_style: TextStyle::default(),
            inline_truncations: BTreeMap::new(),
            truncation_position: truncation::Position::End,
            decoration_area: None,
            edge_cutout: None,
        }
    }

    pub(in crate::engine) fn line_align(&self) -> LineAlign {
        LineAlign::resolve(
            self.inline_align.as_deref(),
            self.inline_align_last.as_deref(),
            self.inline_rtl,
            self.inline_justify,
        )
        .overlong(self.inline_overlong)
    }
}

/// Whether the place or the size of an absolutely positioned box takes anything from its
/// containing block. Where both insets of an axis are `auto`, the box stands at its place in the
/// flow (CSS 2.2 §10.3.7, §10.6.4), and a size and edges in lengths have no other input.
pub(super) fn needs_containing_block(style: &ComputedStyle) -> bool {
    use sm::StyleProperty as P;
    let length = |value: &sm::StyleValue| matches!(value, sm::StyleValue::Length { unit, .. } if *unit != sm::LengthUnit::Percent);
    let word = |value: &sm::StyleValue| matches!(value, sm::StyleValue::Keyword { value } if value == "auto" || value == "none");
    let given = |property: &P| style.values.get(property);
    let flow_place = [P::Top, P::Right, P::Bottom, P::Left]
        .iter()
        .filter_map(given)
        .all(word);
    let own_size = [P::Width, P::Height]
        .iter()
        .all(|property| given(property).is_some_and(length));
    let own_edges = [
        P::MinWidth,
        P::MaxWidth,
        P::MinHeight,
        P::MaxHeight,
        P::MarginTop,
        P::MarginBottom,
        P::MarginStart,
        P::MarginEnd,
        P::PaddingTop,
        P::PaddingBottom,
        P::PaddingStart,
        P::PaddingEnd,
    ]
    .iter()
    .filter_map(given)
    .all(|value| length(value) || word(value));
    !(flow_place && own_size && own_edges)
}

pub(super) fn css_size_auto_with_pending(
    style: &ComputedStyle,
    property: sm::StyleProperty,
) -> Option<bool> {
    if let Some(value) = style.unresolved_values.get(&property)
        && (value_has_container_query(value)
            || matches!(value, sm::StyleValue::LengthExpression { .. }))
    {
        return Some(false);
    }
    css_size_auto(&style.values, property)
}

pub(in crate::engine) fn record_geometry_unproven(record: &Record) -> bool {
    record.unresolved.iter().any(|entry| {
        crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
    })
}

pub(in crate::engine) fn record_layout_env(
    base: LayoutEnvironment,
    record: &Record,
) -> LayoutEnvironment {
    let mut env = base;
    env.font = record.font;
    env.zoom = record.effective_zoom;
    env
}

pub(in crate::engine) fn record_unresolved(record: &mut Record, reason: &str) {
    if !record.unresolved.iter().any(|entry| entry == reason) {
        record.unresolved.push(reason.to_owned());
    }
}

/// CSS Overflow 4 §block-ellipsis (inherited): only `ellipsis` inserts an ellipsis.
pub(in crate::engine) fn block_ellipsis(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::BlockEllipsis) == Some("ellipsis")
}

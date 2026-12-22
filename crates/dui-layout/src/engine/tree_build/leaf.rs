//! Adds a box without child boxes: its text, its lines and its record.

use super::{
    builder::Builder,
    item_context::ItemContext,
    record::{Record, block_ellipsis, css_size_auto_with_pending, style_override_facts},
    table_role::{TableRole, caption_side_bottom, table_role_from_display},
};
use crate::{
    containing_block::PositionedContainer,
    engine::{
        anchor, bidi,
        box_style::{BoxContainment, hold_positioned_descendants, taffy_style},
        constraint_layout,
        container_units::axis::ScrollbarGutterRisk,
        element_style::default_display,
        fitting_alternative, float_shape, glyph_space, hyphenation,
        inline::{
            items::{InlineItem, InlineToken},
            line_box::inline_strut_metrics,
            tokens::{anywhere_min_width, has_anywhere, has_soft_break},
            white_space::collapse_leaf_white_space,
        },
        inline_align, intrinsic_limits,
        leaf_context::{IntrinsicSize, LeafContext, TextIndent},
        line_clamp,
        line_clamp::{LINE_CLAMP_UNTOKENIZED, line_clamp_lines},
        list_marker::PreparedListMarker,
        max_items_per_line, multicol, natural_ratio,
        percentages::length_evidence::height_basis_uses_percentage,
        reasons::{push_scrollbar_reason, push_unresolved_once, split_scrollbar_unresolved},
        safe_area, scroll,
        scrollbar_layout::{apply_scrollbar_layout, scrollbar_layout_plan},
        slot_placement,
        style_values::{computed_lengths_px, keyword, number, physical_float_side},
        text_rules,
        text_style::specified_font_size_of,
        truncation,
        writing_mode::WritingModeOrientation,
    },
    measure::TextStyle,
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Dimension, Size},
};

pub(in crate::engine) struct LeafSpec<'a> {
    pub(in crate::engine) id: String,
    pub(in crate::engine) kind: String,
    pub(in crate::engine) tag: Option<String>,
    pub(in crate::engine) style: &'a ComputedStyle,
    pub(in crate::engine) text: String,
    pub(in crate::engine) text_style: TextStyle,
    pub(in crate::engine) intrinsic: Option<IntrinsicSize>,
    pub(in crate::engine) inline_items: Vec<InlineItem>,
    pub(in crate::engine) inline_tokens: Vec<InlineToken>,
    pub(in crate::engine) list_marker: Option<PreparedListMarker>,
    pub(in crate::engine) inline_align: Option<String>,
    pub(in crate::engine) parent: Option<NodeId>,
    pub(in crate::engine) measure_insets: Size<f64>,
}

impl<'a> Builder<'a> {
    /// Whether the box being built takes transforms. Flex and grid items and the root have a
    /// block-level display whatever is declared (CSS Display 3 §2.7, §2.8).
    pub(in crate::engine) fn transformable(
        &self,
        id: &str,
        style: &ComputedStyle,
        tag: Option<&str>,
    ) -> bool {
        let blockified = self.child_item_context != ItemContext::Flow
            || self.root_id.as_deref().is_some_and(|root| root == id);
        crate::transform::transformable(style, tag, blockified)
    }

    /// Remember the placement styles that later passes apply: the safe area a box extends
    /// into ([`safe_area`]), its edge constraints ([`constraint_layout`]), its popover arrow
    /// ([`crate::popover_arrow`]), the most items in its lines ([`max_items_per_line`]) and
    /// the axes it shows its first fitting child along ([`fitting_alternative`]), and its bar
    /// slot ([`slot_placement`]).
    pub(in crate::engine) fn note_placement(&mut self, id: &str, style: &ComputedStyle) {
        if let Some(ignore) = safe_area::Ignore::of(&style.values) {
            self.safe_area_ignores.insert(id.to_owned(), ignore);
        }
        if let Some(constrained) = constraint_layout::Constrained::of(&style.values) {
            self.edge_constraints.insert(id.to_owned(), constrained);
        }
        if let Some(edge) = keyword(&style.values, sm::StyleProperty::PopoverArrowEdge)
            .filter(|edge| *edge != "none")
        {
            let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
            let wanted = crate::popover_arrow::Wanted {
                edge: edge.to_owned(),
                rtl,
            };
            self.popover_arrows.insert(id.to_owned(), wanted);
        }
        if let Some(limit) = max_items_per_line::of(&style.values) {
            self.max_items_per_line.insert(id.to_owned(), limit);
        }
        if let Some(axes) = fitting_alternative::Axes::of(&style.values) {
            self.fitting_alternatives.insert(id.to_owned(), axes);
        }
        if let Some(slot) = slot_placement::Slot::of(&style.values) {
            self.slots.insert(id.to_owned(), slot);
        }
        if crate::pixel_snapping::rounds(keyword(&style.values, sm::StyleProperty::PixelSnapping)) {
            self.pixel_snapped.insert(id.to_owned());
        }
    }

    /// The positioned descendants this box holds (see [`crate::containing_block`]).
    pub(in crate::engine) fn positioned_container(
        &self,
        id: &str,
        style: &ComputedStyle,
        tag: Option<&str>,
    ) -> PositionedContainer {
        use crate::containing_block::HolderKind;
        let kind = if tag == Some("html") && self.root_id.as_deref() == Some(id) {
            HolderKind::DocumentRoot
        } else if self.transformable(id, style, tag) {
            HolderKind::Atomic
        } else {
            HolderKind::Inline
        };
        crate::containing_block::positioned_container(&style.values, &style.unresolved_values, kind)
    }

    pub(in crate::engine) fn leaf(&mut self, spec: LeafSpec<'_>) -> NodeId {
        let LeafSpec {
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
            measure_insets,
        } = spec;
        let mut taffy_style = taffy_style(style, self.env, tag.as_deref().unwrap_or("span"), true);
        self.take_optical_insets(&id, style, &mut taffy_style);
        let transformable = self.transformable(&id, style, tag.as_deref());
        self.note_placement(&id, style);
        let contains = self.positioned_container(&id, style, tag.as_deref());
        if contains.absolute {
            hold_positioned_descendants(&mut taffy_style);
        }
        let orientation = self
            .writing_mode_evidence
            .get(&id)
            .copied()
            .unwrap_or(WritingModeOrientation::Horizontal);
        let scrollbar_plan = scrollbar_layout_plan(style, self.scrollbar_environment, orientation);
        apply_scrollbar_layout(&scrollbar_plan, &mut taffy_style);
        if scrollbar_plan.inline_unknown || scrollbar_plan.block_unknown {
            self.scrollbar_gutter_risks.insert(
                id.clone(),
                ScrollbarGutterRisk {
                    inline: scrollbar_plan.inline_unknown,
                    block: scrollbar_plan.block_unknown,
                },
            );
        }
        if let Some(natural) = intrinsic.and_then(IntrinsicSize::pair) {
            natural_ratio::apply(&mut taffy_style, natural);
        }
        self.child_item_context.resolve_row_basis(&mut taffy_style);
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(tag.as_deref().unwrap_or("div")));
        self.child_item_context.resolve_block_minimum(
            &mut taffy_style,
            display,
            tag.as_deref().unwrap_or("div"),
        );
        // A box inside text that does not wrap can wrap again.
        let no_wrap = matches!(text_style.white_space.as_str(), "nowrap" | "pre")
            && !has_soft_break(&inline_tokens);
        let preserve_boundary_space = self.child_item_context != ItemContext::Flow
            && matches!(display, "inline" | "inline-block" | "inline-flex");
        let text =
            collapse_leaf_white_space(&text, &text_style.white_space, preserve_boundary_space);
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
            // The anonymous item's inline start: a row runs in the inline direction, which
            // `row-reverse` turns around; a column's cross axis is the inline axis.
            let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
            let start_right = rtl ^ (flex_row && reversed_row);
            let side = |right: bool| if right { "right" } else { "left" }.to_owned();
            match keyword(&style.values, property) {
                Some("center" | "spaceAround" | "spaceEvenly") if flex_row => {
                    Some("center".to_owned())
                }
                Some("center") => Some("center".to_owned()),
                Some("end" | "flex-end") => Some(side(!start_right)),
                // At the start the text's own alignment decides, unless the start is not
                // the line's start edge.
                Some("start" | "flex-start" | "stretch" | "normal" | "spaceBetween") | None
                    if start_right != rtl =>
                {
                    Some(side(start_right))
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
        // `justify-content` places the whole text item, so the last line follows it.
        let inline_align_last = if flex_horizontal_align.is_some() {
            None
        } else {
            keyword(&style.values, sm::StyleProperty::TextAlignLast)
                .filter(|value| *value != "auto")
                .map(str::to_owned)
        };
        let inline_justify = glyph_space::Justify::of(style);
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
        // CSS 2.1 §10.8.1: every line box starts with the block's strut.
        let mut container_strut = inline_strut_metrics(
            &text_style,
            container_normal_line_height,
            inline_align::relative_line_height(style),
            text_rules::TextRules::of(style, self.env).leading_share,
            self.measurer,
        );
        // CSS Inline 3 §text-box-trim applies to block containers and inline boxes. The
        // text of a flex or grid container sits in an anonymous item that does not inherit
        // it.
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(tag.as_deref().unwrap_or("span")));
        let mut baseline_offset_reason = None;
        if text_rules::trims_its_lines(display) {
            let trim = text_rules::BoxTrim::of(style, &text_style, self.measurer);
            container_strut.trim = trim
                .with_baseline_offsets(style, self.env, font_size)
                .unwrap_or_else(|reason| {
                    baseline_offset_reason = Some(reason);
                    trim
                });
            container_strut.trim.limit = leaf_max_lines;
        }
        let font_padding = text_rules::font_padding(style, &text_style, self.measurer);
        container_strut.trim.padding = font_padding.unwrap_or_default();
        // Line and paragraph spacing belong to the block, not to its first token.
        let rules = text_rules::TextRules::of(style, self.env);
        container_strut.spacing = (rules.line_spacing, rules.paragraph_spacing);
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
        let containment = BoxContainment::of(style, self.env, font_size);
        if containment.layout {
            self.layout_contained.insert(id.clone());
        }
        let context = LeafContext {
            text,
            style: text_style.clone(),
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
            longest_line: keyword(&style.values, sm::StyleProperty::TextWidthBasis)
                == Some("longest-line"),
            measure_insets,
            inline_tokens: inline_tokens.clone(),
            text_indent: text_indent.clone(),
            no_content: kind == "placeholder",
            max_lines: leaf_max_lines,
            // The registry keeps this value a whole number of at least zero.
            min_lines: number(&style.values, sm::StyleProperty::MinLines).unwrap_or(0.0) as u32,
            contained_size: containment.leaf_size(),
        };
        if context.longest_line && taffy_style.size.width.is_auto() {
            // Flutter `RenderParagraph` is as wide as its painter, in a block too.
            taffy_style.size.width = Dimension::fit_content();
        }
        let node = self
            .tree
            .new_leaf_with_context(taffy_style, context)
            .expect("allocate leaf");
        self.intrinsic_limits
            .extend(intrinsic_limits::IntrinsicLimits::of(node, style));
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
        let (mut unresolved, scroll_indicator_evidence) =
            split_scrollbar_unresolved(style.unresolved.clone());
        for reason in baseline_offset_reason.into_iter().chain(font_padding.err()) {
            unresolved.push(reason.to_owned());
        }
        for reason in bidi::unresolved(&inline_tokens) {
            push_unresolved_once(&mut unresolved, reason);
        }
        let mut scrollbar_inline_unknowns = scrollbar_plan.inline_reasons.clone();
        let mut scrollbar_block_unknowns = scrollbar_plan.block_reasons.clone();
        if scrollbar_plan.inline_unknown {
            for entry in &scroll_indicator_evidence {
                push_scrollbar_reason(&mut scrollbar_inline_unknowns, entry);
            }
        }
        if scrollbar_plan.block_unknown {
            for entry in &scroll_indicator_evidence {
                push_scrollbar_reason(&mut scrollbar_block_unknowns, entry);
            }
        }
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
        if inline_tokens.iter().any(|token| token.unhyphenated) {
            unresolved.push(hyphenation::NO_PATTERNS.to_owned());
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
        if !no_wrap
            && inline_tokens
                .iter()
                .flat_map(|token| &token.segments)
                .any(|segment| text_rules::needs_dictionary(&segment.text))
        {
            unresolved.push(text_rules::DICTIONARY_WORDS.to_owned());
        }
        if clamp_untokenized {
            unresolved.push(LINE_CLAMP_UNTOKENIZED.to_owned());
        }
        let item = self.child_item_context != ItemContext::Flow;
        self.records.push(Record {
            image_view_box: None,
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
            inline_align_last,
            inline_justify,
            inline_vertical_align,
            inline_no_wrap: no_wrap,
            paint_transform: crate::transform::TransformStyle::of(
                &style.values,
                self.env,
                font_size,
                item,
            )
            .filter(|_| transformable),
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
            float: physical_float_side(style),
            transformed: transformable
                && crate::transform::transform_stacking_context(&style.values),
            contains,
            scroll: scroll::ScrollStyle::of(style, self.env, font_size),
            anchor: anchor::AnchorStyle::of(style, self.env, font_size),
            top_layer: keyword(&style.values, sm::StyleProperty::TopLayer) == Some("auto"),
            placement_hidden: false,
            placement_anchor: None,
            display: leaf_display,
            break_inside: keyword(&style.values, sm::StyleProperty::BreakInside).map(str::to_owned),
            fragmentation: multicol::FragmentStyle::of(&style.values, self.env, font_size),
            wrap_shape: float_shape::WrapInput::of(&style.values, self.env, font_size),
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
            scrollbar: scrollbar_plan.edges,
            scrollbar_content_shift: scrollbar_plan.content_shift,
            scrollbar_inline_unknowns,
            scrollbar_block_unknowns,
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
            clamp: line_clamp::Clamp::of_leaf(style),
            inline_truncation: keyword(&style.values, sm::StyleProperty::InlineTruncation)
                == Some("ellipsis"),
            inline_truncation_overflow_x: keyword(&style.values, sm::StyleProperty::OverflowX)
                .map(str::to_owned),
            inline_truncation_overflow_y: keyword(&style.values, sm::StyleProperty::OverflowY)
                .map(str::to_owned),
            inline_rtl: keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl"),
            inline_container_style: text_style.clone(),
            inline_truncations: BTreeMap::new(),
            truncation_position: truncation::Position::of(style),
        });
        node
    }
}

//! Adds a box without child boxes: its text, its lines and its record.

use super::{
    box_frame::RecordInput,
    builder::Builder,
    item_context::{self, ItemContext},
    record::{Record, block_ellipsis},
    table_role::table_role_from_display,
};
use crate::{
    engine::{
        bidi,
        box_style::BoxContainment,
        element_style::default_display,
        glyph_space, hyphenation,
        inline::{
            items::{InlineItem, InlineToken},
            line_align::Overlong,
            line_box::{InlineStrut, inline_strut_metrics},
            tokens::{anywhere_min_width, has_anywhere, has_soft_break},
            white_space::collapse_leaf_white_space,
        },
        inline_align, intrinsic_limits,
        leaf_context::{IntrinsicSize, LeafContext, TextIndent},
        line_clamp,
        line_clamp::{LINE_CLAMP_UNTOKENIZED, line_clamp_lines},
        line_strut,
        list_marker::PreparedListMarker,
        natural_ratio,
        reasons::{push_unresolved_once, split_scrollbar_unresolved},
        style_values::{keyword, number, signed_non_percent_style_length_px},
        text_rules,
        text_style::specified_font_size_of,
        text_width_rounding, truncation,
    },
    measure::TextStyle,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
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

/// Alignment of the only anonymous text item in a flex or grid container.
#[derive(Default)]
struct ItemText {
    horizontal: Option<String>,
    vertical: Option<String>,
}

impl ItemText {
    fn of(style: &ComputedStyle, display: &str) -> Self {
        if matches!(display, "grid" | "inline-grid") {
            use sm::StyleProperty as P;
            // Without specified tracks on this axis, content alignment positions
            // the single auto track. Only a stretched
            // track has spare room in which to align its anonymous item.
            let specified =
                |p| style.values.contains_key(&p) || style.unresolved_values.contains_key(&p);
            let axis = |content, items, tracks: &[P]| {
                if specified(P::GridTemplateAreas) || tracks.iter().copied().any(specified) {
                    return None;
                }
                let position = match keyword(&style.values, content) {
                    None | Some("normal" | "stretch") => keyword(&style.values, items),
                    explicit => explicit,
                };
                match position {
                    Some("center" | "spaceAround" | "spaceEvenly") => Some("center".to_owned()),
                    Some("end" | "flex-end") => Some("end".to_owned()),
                    Some("start" | "flex-start" | "spaceBetween") => Some("start".to_owned()),
                    _ => None,
                }
            };
            return Self {
                horizontal: axis(
                    P::JustifyContent,
                    P::JustifyItems,
                    &[
                        P::GridTemplateColumns,
                        P::GridAutoColumns,
                        P::GridColumnMinimum,
                    ],
                ),
                vertical: axis(
                    P::AlignContent,
                    P::AlignItems,
                    &[P::GridTemplateRows, P::GridAutoRows],
                ),
            };
        }
        if !matches!(display, "flex" | "inline-flex") {
            return Self::default();
        }
        let direction = keyword(&style.values, sm::StyleProperty::Direction);
        let flex_row = !matches!(direction, Some("column" | "column-reverse"));
        Self {
            horizontal: Self::horizontal(style, direction, flex_row),
            vertical: Self::vertical(style, direction, flex_row),
        }
    }

    fn horizontal(
        style: &ComputedStyle,
        direction: Option<&str>,
        flex_row: bool,
    ) -> Option<String> {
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
            Some("center" | "spaceAround" | "spaceEvenly") if flex_row => Some("center".to_owned()),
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
    }

    fn vertical(style: &ComputedStyle, direction: Option<&str>, flex_row: bool) -> Option<String> {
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
    }
}

/// Where the lines of a leaf are in it.
struct LinePlacement {
    horizontal: Option<String>,
    last: Option<String>,
    vertical: Option<String>,
    overlong: Overlong,
}

impl LinePlacement {
    /// The place of the lines in a box of this `display`, whose text is aligned by `align`.
    fn of(style: &ComputedStyle, display: &str, align: Option<String>) -> Self {
        let item_text = ItemText::of(style, display);
        // Alignment places the whole text item, so the last line follows it.
        let last = if item_text.horizontal.is_some() {
            None
        } else {
            keyword(&style.values, sm::StyleProperty::TextAlignLast)
                .filter(|value| *value != "auto")
                .map(str::to_owned)
        };
        // The item is as wide as its longest line, so the container places that line with it
        // and lets it overflow both edges (CSS Box Alignment 3, "unsafe" by default).
        let overlong = match Overlong::of(style) {
            Overlong::Start if item_text.horizontal.is_some() => Overlong::Aligned,
            own => own,
        };
        Self {
            horizontal: item_text.horizontal.or(align),
            last,
            overlong,
            vertical: item_text.vertical,
        }
    }
}

/// Whether the box has a greatest width and no width.
fn only_limits_width(style: &ComputedStyle) -> bool {
    !style.values.contains_key(&sm::StyleProperty::Width)
        && style.values.get(&sm::StyleProperty::MaxWidth).is_some_and(
            |value| !matches!(value, sm::StyleValue::Keyword { value } if value == "none"),
        )
}

/// The strut every line of a leaf starts with, and why its height is not proven.
struct LeafStrut {
    strut: InlineStrut,
    normal_line_height: Option<f64>,
    reasons: Vec<&'static str>,
}

/// The indent of the first line, or a reason why there is none.
fn text_indent(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> (Option<TextIndent>, Option<&'static str>) {
    let indent = style
        .values
        .get(&sm::StyleProperty::TextIndent)
        .cloned()
        .map(|value| TextIndent {
            value,
            env,
            font_size,
        });
    if keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl")
        && indent.as_ref().is_some_and(TextIndent::nonzero)
    {
        // The engine's inline fragmenter is physical-left to physical-right. Do not
        // pretend that this is the inline-start (right) edge required in RTL.
        return (
            None,
            Some("textIndent: inline-start indentation in rtl direction is unsupported"),
        );
    }
    let unresolved = indent
        .as_ref()
        .is_some_and(|indent| indent.px(Some(0.0), true).is_none());
    (
        indent,
        unresolved.then_some("textIndent: length is unresolved"),
    )
}

/// A non-text leaf can declare a baseline measured directly from its frame.
/// Keep a conflicting second edge, or an unresolved length, visible to the caller.
fn leaf_baseline(style: &ComputedStyle, env: LayoutEnvironment, font_size: f64) -> Option<f64> {
    if matches!(
        style.values.get(&sm::StyleProperty::LastBaselineOffset),
        Some(sm::StyleValue::Length { .. })
    ) {
        return None;
    }
    signed_non_percent_style_length_px(
        style.values.get(&sm::StyleProperty::FirstBaselineOffset),
        env,
        font_size,
    )
    .filter(|v| v.is_finite() && *v >= 0.0)
}

/// Why the lines of these tokens may break elsewhere in Chrome.
fn line_break_reasons(tokens: &[InlineToken], wraps: bool) -> Vec<String> {
    let mut reasons = Vec::new();
    if tokens.iter().any(|token| token.unhyphenated) {
        reasons.push(hyphenation::NO_PATTERNS.to_owned());
    }
    if tokens.iter().any(|token| token.unknown_mark) {
        reasons.push(
            "invisibleCharacterMarks: no measured mark for this character or shaping context"
                .to_owned(),
        );
    }
    if tokens.iter().any(|token| token.unsupported_word_break) {
        reasons.push("wordBreak: non-ASCII break-all opportunities are unresolved".to_owned());
    }
    if wraps
        && tokens
            .iter()
            .any(|token| has_anywhere(token) && anywhere_min_width(token).is_none())
    {
        reasons.push("overflow-wrap anywhere has unproven intrinsic breaks".to_owned());
    }
    if wraps
        && tokens
            .iter()
            .flat_map(|token| &token.segments)
            .any(|segment| text_rules::needs_dictionary(&segment.text))
    {
        reasons.push(text_rules::DICTIONARY_WORDS.to_owned());
    }
    reasons
}

impl Builder<'_> {
    /// CSS 2.1 §10.8.1: every line box starts with the block's strut.
    fn leaf_strut(
        &mut self,
        style: &ComputedStyle,
        text: &TextStyle,
        display: &str,
        max_lines: Option<usize>,
    ) -> LeafStrut {
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let normal_line_height = if text.line_height.is_none() {
            self.env.font.lh
        } else {
            None
        };
        let share = text_rules::TextRules::of(style, self.env).leading_share;
        let mut reasons = Vec::new();
        let custom = line_strut::custom_strut(style, text, self.env, share, self.measurer);
        let mut strut = match custom {
            Some(Ok(strut)) => strut,
            own => {
                reasons.extend(own.and_then(Result::err));
                inline_strut_metrics(
                    text,
                    normal_line_height,
                    inline_align::relative_line_height(style),
                    share,
                    self.measurer,
                )
            }
        };
        strut.exact = line_strut::exact(style);
        // A custom strut can specify a line height independently of the text.
        strut.round_from_bottom |=
            matches!(share, text_rules::Share::FromBottom(_)) && text.line_height.is_some();
        // CSS Inline 3 §text-box-trim applies to block containers and inline boxes. The
        // text of a flex or grid container sits in an anonymous item that does not inherit
        // it.
        if text_rules::trims_its_lines(display) {
            let trim = text_rules::BoxTrim::of(style, text, self.measurer);
            strut.trim = trim
                .with_baseline_offsets(style, self.env, font_size)
                .unwrap_or_else(|reason| {
                    reasons.push(reason);
                    trim
                });
            strut.trim.limit = max_lines;
        }
        super::super::line_height_mode::apply(&mut strut, style, text, share, self.measurer);
        let font_padding = text_rules::font_padding(style, text, self.measurer);
        strut.trim.padding = font_padding.unwrap_or_default();
        reasons.extend(font_padding.err());
        // Line and paragraph spacing belong to the block, not to its first token.
        let rules = text_rules::TextRules::of(style, self.env);
        let between = super::super::line_height_multiple::between(
            style,
            strut.trim.padding.0,
            (self.env.zoom, self.measurer.device_scale()),
        );
        strut.spacing = (rules.line_spacing + between.lines, rules.paragraph_spacing);
        strut.under_first = between.under_first;
        LeafStrut {
            strut,
            normal_line_height,
            reasons,
        }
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
        let (mut solver, frame) = self.box_frame(&id, style, tag.as_deref(), true);
        self.note_placement(&id, style);
        if let Some(natural) = intrinsic.and_then(IntrinsicSize::pair) {
            natural_ratio::apply(&mut solver, natural);
        }
        let fills_room = intrinsic.is_some_and(|intrinsic| intrinsic.only_ratio)
            && natural_ratio::fill_room(&mut solver);
        let own_display = keyword(&style.values, sm::StyleProperty::Display)
            .or_else(|| tag.as_deref().map(default_display));
        let display = own_display.unwrap_or_else(|| default_display("div"));
        self.child_item_context.resolve_row_basis(&mut solver);
        self.child_item_context.resolve_block_minimum(
            &mut solver,
            display,
            tag.as_deref().unwrap_or("div"),
        );
        item_context::resolve_ratio_maximum(&mut solver, tag.as_deref().unwrap_or("div"));
        item_context::resolve_ratio_minimum(&mut solver, tag.as_deref().unwrap_or("div"));
        // A box inside text that does not wrap can wrap again.
        let no_wrap = matches!(text_style.white_space.as_str(), "nowrap" | "pre")
            && !has_soft_break(&inline_tokens);
        let preserve_boundary_space = self.child_item_context != ItemContext::Flow
            && matches!(display, "inline" | "inline-block" | "inline-flex");
        let text =
            collapse_leaf_white_space(&text, &text_style.white_space, preserve_boundary_space);
        let placed = LinePlacement::of(style, display, inline_align);
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let max_lines = line_clamp_lines(style, own_display);
        let clamp_untokenized = max_lines.is_some()
            && inline_tokens.is_empty()
            && !text.is_empty()
            && !self.undisplayed;
        let strut = self.leaf_strut(
            style,
            &text_style,
            own_display.unwrap_or_else(|| default_display("span")),
            max_lines,
        );
        let (text_indent, indent_reason) = text_indent(style, self.env, font_size);
        let containment = BoxContainment::of(style, self.env, font_size);
        if containment.layout {
            self.layout_contained.insert(id.clone());
        }
        let no_lines = text.is_empty() && inline_tokens.is_empty() && inline_items.is_empty();
        let context = LeafContext {
            text,
            style: text_style.clone(),
            container_normal_line_height: strut.normal_line_height,
            container_strut: strut.strut,
            intrinsic,
            float_rects: Vec::new(),
            floats_on_line: 0.0,
            replaced_shrink_to_available: intrinsic.is_some() && only_limits_width(style),
            no_wrap,
            longest_line: keyword(&style.values, sm::StyleProperty::TextWidthBasis)
                == Some("longest-line"),
            fills_last_line: max_lines.is_some()
                && truncation::Position::of(style) != truncation::Position::End,
            width_unit: text_width_rounding::unit(style, self.measurer),
            whole_height: keyword(&style.values, sm::StyleProperty::PixelSnapping)
                == Some("text-point"),
            measure_insets,
            inline_tokens: inline_tokens.clone(),
            text_indent: text_indent.clone(),
            no_content: kind == "placeholder",
            max_lines,
            // The registry keeps this value a whole number of at least zero.
            min_lines: number(&style.values, sm::StyleProperty::MinLines).unwrap_or(0.0) as u32,
            contained_size: containment.leaf_size(),
            first_baseline: None,
            control_baseline: None,
        };
        if context.longest_line && solver.size.width.is_auto() {
            // Flutter `RenderParagraph` is as wide as its painter, in a block too.
            solver.size.width = Dimension::fit_content();
        }
        let node = self
            .tree
            .new_leaf_with_context(solver, context)
            .expect("allocate leaf");
        if fills_room {
            self.room_filling_drawings.insert(u64::from(node));
        }
        self.intrinsic_limits
            .extend(intrinsic_limits::IntrinsicLimits::of(node, style));
        let role = tag.as_deref().and_then(|tag| {
            table_role_from_display(keyword(&style.values, sm::StyleProperty::Display), tag)
        });
        self.note_table_role(node, role, style);
        let (mut unresolved, scroll_indicator_evidence) =
            split_scrollbar_unresolved(style.unresolved.clone());
        unresolved.extend(strut.reasons.iter().map(|reason| (*reason).to_owned()));
        for reason in bidi::unresolved(&inline_tokens) {
            push_unresolved_once(&mut unresolved, reason);
        }
        unresolved.extend(indent_reason.map(str::to_owned));
        unresolved.extend(line_break_reasons(&inline_tokens, !no_wrap));
        if (intrinsic.is_some() || no_lines) && text_rules::has_baseline_offset(style) {
            if no_lines && let Some(distance) = leaf_baseline(style, self.env, font_size) {
                self.box_rules.entry(id.clone()).or_default().leaf_baseline = Some(distance);
            } else {
                unresolved.push(text_rules::BASELINE_OFFSET_NO_TEXT.to_owned());
            }
        }
        if clamp_untokenized {
            unresolved.push(LINE_CLAMP_UNTOKENIZED.to_owned());
        }
        let record = self.record(RecordInput {
            id,
            kind,
            tag,
            node,
            parent,
            style,
            font_size,
            frame: &frame,
            unresolved,
            scroll_indicator_evidence,
        });
        self.records.push(Record {
            inline_items,
            inline_tokens,
            list_marker,
            inline_align: placed.horizontal,
            inline_align_last: placed.last,
            inline_justify: glyph_space::Justify::of(style),
            inline_overlong: placed.overlong,
            inline_vertical_align: placed.vertical,
            inline_no_wrap: no_wrap,
            container_strut: strut.strut,
            max_lines,
            block_ellipsis: block_ellipsis(style),
            clamp: line_clamp::Clamp::of_leaf(style),
            inline_truncation: keyword(&style.values, sm::StyleProperty::InlineTruncation)
                == Some("ellipsis"),
            inline_truncation_overflow_x: keyword(&style.values, sm::StyleProperty::OverflowX)
                .map(str::to_owned),
            inline_truncation_overflow_y: keyword(&style.values, sm::StyleProperty::OverflowY)
                .map(str::to_owned),
            inline_rtl: keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl"),
            text_box_edge: crate::engine::text_box_edge::TextBoxEdge::of(style),
            inline_container_style: text_style,
            truncation_position: truncation::Position::of(style),
            ..record
        });
        node
    }
}

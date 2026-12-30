//! What boxes with and without child boxes share: their solver style, scrollbars and record.

use super::{
    builder::Builder,
    item_context::ItemContext,
    record::{Record, css_size_auto_with_pending, needs_containing_block, style_override_facts},
};
use crate::{
    containing_block::PositionedContainer,
    engine::{
        anchor,
        box_rules::BoxRules,
        box_style::{hold_positioned_descendants, taffy_style},
        constraint_layout,
        container_units::axis::ScrollbarGutterRisk,
        decoration_area,
        element_style::{compute_element_style, default_display},
        fitting_alternative, float_shape, lane_grid, max_items_per_line, multicol,
        percentages::length_evidence::height_basis_uses_percentage,
        quarter_turns,
        reasons::push_scrollbar_reason,
        safe_area, scroll,
        scrollbar_layout::{
            ScrollbarLayoutPlan, apply_scrollbar_layout, scrollbar_layout_plan, viewport_gutter,
        },
        slot_placement,
        style_values::{
            computed_lengths_px, keyword, number, physical_float_side,
            signed_non_percent_style_length_px,
        },
        text_style::specified_font_size_of,
        writing_mode::WritingModeOrientation,
    },
    pixel_snapping::PixelSnapping,
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{NodeId, Style};

/// What is known about a box before it has a node in the solver tree.
pub(super) struct BoxFrame {
    transformable: bool,
    contains: PositionedContainer,
    scrollbars: ScrollbarLayoutPlan,
}

pub(super) struct RecordInput<'a> {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) tag: Option<String>,
    pub(super) node: NodeId,
    pub(super) parent: Option<NodeId>,
    pub(super) style: &'a ComputedStyle,
    pub(super) font_size: f64,
    pub(super) frame: &'a BoxFrame,
    pub(super) unresolved: Vec<String>,
    /// The unresolved scroll indicator styles, which matter where a scrollbar is unknown.
    pub(super) scroll_indicator_evidence: Vec<String>,
}

impl Builder<'_> {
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
            let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
            let length = |property| {
                let value = style.values.get(&property);
                signed_non_percent_style_length_px(value, self.env, font_size)
            };
            let wanted = crate::popover_arrow::Wanted {
                edge: edge.to_owned(),
                rtl,
                base: length(sm::StyleProperty::PopoverArrowWidth),
                height: length(sm::StyleProperty::PopoverArrowHeight),
                offset: length(sm::StyleProperty::PopoverArrowOffset),
            };
            self.popover_arrows.insert(id.to_owned(), wanted);
        }
        if let Some(stack) = lane_grid::Stack::of(&style.values) {
            self.lane_grids.insert(id.to_owned(), stack);
        }
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let device = self.measurer.device_scale();
        if let Some(rules) = BoxRules::of(style, self.env, font_size, device) {
            self.box_rules.insert(id.to_owned(), rules);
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
        let snapping = PixelSnapping::of(keyword(&style.values, sm::StyleProperty::PixelSnapping));
        if !snapping.is_auto() {
            self.pixel_snapping.insert(id.to_owned(), snapping);
        }
        if let Some(wheel) = crate::wheel::Wheel::of(&style.values) {
            self.wheels.insert(id.to_owned(), wheel);
        }
        if let Some(copies) =
            crate::repeated_copies::Replicator::of(&style.values, self.env, font_size)
        {
            self.replicators.insert(id.to_owned(), copies);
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

    /// Takes note of the gutter that the root element of a page asks of the viewport, before
    /// any length of the page is resolved.
    pub(in crate::engine) fn note_viewport_gutter(
        &mut self,
        root: &sm::Node,
        inherited: &ComputedStyle,
    ) {
        let sm::Node::Element(root) = root else {
            return;
        };
        if root.tag != "html" {
            return;
        }
        let style = compute_element_style(root, inherited, self.env);
        let orientation = self
            .writing_mode_evidence
            .get(&root.id)
            .copied()
            .unwrap_or(WritingModeOrientation::Horizontal);
        let font_size = specified_font_size_of(&style, self.env, self.env.root_font_size);
        let asked = (&style, self.env, font_size);
        self.viewport_gutter = viewport_gutter(asked, self.scrollbar_environment, orientation);
        self.env.viewport_gutter = self
            .viewport_gutter
            .as_ref()
            .map_or(0.0, sm::ViewportGutter::width);
        self.body_scrolls_viewport = [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY]
            .iter()
            .all(|property| {
                !style.unresolved_values.contains_key(property)
                    && matches!(
                        keyword(&style.values, *property),
                        None | Some("visible" | "initial" | "unset")
                    )
            });
    }

    /// Whether the overflow of a box is that of the viewport: for the root element of a page, and
    /// for its body where the overflow of the root is `visible` (CSS Overflow 3 §3.3).
    fn scrolls_viewport(&self, id: &str, tag: Option<&str>) -> bool {
        tag == Some("html") && self.root_id.as_deref() == Some(id)
            || self.body_scrolls_viewport && tag == Some("body")
    }

    /// The solver style of a box, with the room for its scrollbars.
    pub(super) fn box_frame(
        &mut self,
        id: &str,
        style: &ComputedStyle,
        tag: Option<&str>,
        leaf: bool,
    ) -> (Style, BoxFrame) {
        let mut solver = taffy_style(style, self.env, tag.unwrap_or("span"), leaf);
        self.take_optical_insets(id, style, &mut solver);
        quarter_turns::free_size(quarter_turns::of(&style.values), &mut solver);
        let transformable = self.transformable(id, style, tag);
        let contains = self.positioned_container(id, style, tag);
        if contains.absolute {
            hold_positioned_descendants(&mut solver);
        }
        let orientation = self
            .writing_mode_evidence
            .get(id)
            .copied()
            .unwrap_or(WritingModeOrientation::Horizontal);
        let font_size = specified_font_size_of(style, self.env, self.env.root_font_size);
        let asked = (style, self.env, font_size);
        let mut scrollbars = scrollbar_layout_plan(asked, self.scrollbar_environment, orientation);
        if self.scrolls_viewport(id, tag) {
            if orientation == WritingModeOrientation::Horizontal {
                scrollbars = scrollbars.of_viewport();
            }
            // `scrollbarGutter` of the body itself does not reach the viewport.
            if let Some(gutter) = &self.viewport_gutter {
                scrollbars = scrollbars.without_vertical();
                scrollbars.inline_unknown = !gutter.reasons.is_empty();
                scrollbars.inline_reasons =
                    gutter.reasons.iter().map(ToString::to_string).collect();
            }
        }
        apply_scrollbar_layout(&scrollbars, &mut solver);
        if scrollbars.inline_unknown || scrollbars.block_unknown {
            self.scrollbar_gutter_risks.insert(
                id.to_owned(),
                ScrollbarGutterRisk {
                    inline: scrollbars.inline_unknown,
                    block: scrollbars.block_unknown,
                },
            );
        }
        let frame = BoxFrame {
            transformable,
            contains,
            scrollbars,
        };
        (solver, frame)
    }

    /// The record of a box, as far as its style and frame decide it.
    pub(super) fn record(&self, input: RecordInput<'_>) -> Record {
        let RecordInput {
            id,
            kind,
            tag,
            node,
            parent,
            style,
            font_size,
            frame,
            mut unresolved,
            scroll_indicator_evidence,
        } = input;
        if self.root_id.as_deref() == Some(id.as_str())
            && let Some(gutter) = &self.viewport_gutter
        {
            unresolved.extend(gutter.reasons.iter().map(ToString::to_string));
        }
        let scrollbars = &frame.scrollbars;
        let unknowns = |unknown: bool, reasons: &[String]| {
            let mut reasons = reasons.to_vec();
            if unknown {
                for entry in &scroll_indicator_evidence {
                    push_scrollbar_reason(&mut reasons, entry);
                }
            }
            reasons
        };
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .or_else(|| tag.as_deref().map(default_display))
            .map(str::to_owned);
        Record {
            model_id: id,
            kind,
            tag,
            parent,
            unresolved,
            display,
            scrollbar_inline_unknowns: unknowns(
                scrollbars.inline_unknown,
                &scrollbars.inline_reasons,
            ),
            scrollbar_block_unknowns: unknowns(scrollbars.block_unknown, &scrollbars.block_reasons),
            paint_transform: crate::transform::TransformStyle::of(
                &style.values,
                self.env,
                font_size,
                self.child_item_context != ItemContext::Flow,
            )
            .filter(|_| frame.transformable),
            order: number(&style.values, sm::StyleProperty::Order)
                .unwrap_or(0.0)
                .round() as i64,
            unresolved_values: style.unresolved_values.clone(),
            font: self.env.font,
            effective_zoom: self.env.zoom,
            positioned: !matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                None | Some("static")
            ),
            position: keyword(&style.values, sm::StyleProperty::Position).map(str::to_owned),
            needs_containing_block: needs_containing_block(style),
            float: physical_float_side(style),
            transformed: frame.transformable
                && crate::transform::transform_stacking_context(&style.values),
            contains: frame.contains,
            scroll: scroll::ScrollStyle::of(style, self.env, font_size),
            anchor: anchor::AnchorStyle::of(style, self.env, font_size),
            top_layer: keyword(&style.values, sm::StyleProperty::TopLayer) == Some("auto"),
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
            scrollbar: scrollbars.edges,
            scrollbar_content_shift: scrollbars.content_shift,
            vertical_bar_open: scrollbars.inline_unknown && scrollbars.vertical_by_overflow,
            overflow_x: keyword(&style.values, sm::StyleProperty::OverflowX).map(str::to_owned),
            overflow_y: keyword(&style.values, sm::StyleProperty::OverflowY).map(str::to_owned),
            container_type: keyword(&style.values, sm::StyleProperty::ContainerType)
                .map(str::to_owned),
            container_type_unknown: style
                .unresolved_values
                .contains_key(&sm::StyleProperty::ContainerType),
            overrides: style_override_facts(style),
            decoration_area: decoration_area::spec(style, self.env),
            edge_cutout: crate::edge_cutout::spec(style, self.env, font_size),
            ..Record::unstyled(node, self.env, font_size)
        }
    }
}

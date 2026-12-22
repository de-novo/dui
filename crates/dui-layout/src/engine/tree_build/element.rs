//! Builds the box of an element and its children.

use super::{
    builder::Builder,
    item_context::{ItemContext, capped_column_minimum},
    leaf::LeafSpec,
    record::{Record, css_size_auto_with_pending, style_override_facts},
    table_role::{TableRole, caption_side_bottom, table_role},
};
use crate::{
    engine::{
        anchor, balance,
        box_style::{BoxContainment, hold_positioned_descendants, taffy_style},
        container_units::{
            axis::ScrollbarGutterRisk, length_evidence::mark_container_query_lengths,
        },
        containment, controls,
        controls::form_control_intrinsic_size,
        element_style::{
            blockify_out_of_flow, compute_element_style, default_display, replaced_element_tag,
        },
        float_shape,
        font_metric_evidence::mark_unknown_font_metrics,
        initial_letter,
        inline::{
            content::{SHADOW_ROOT_UNKNOWN, inline_content_for},
            display::{contents_child_hoists_as_independent_box, display_contents_flattens_tag},
            flow_children::{fills_inline_line, flow_starts_with_inline_content, inline_only},
            item_bounds::inline_item_inside_laid_out_subtree,
            line_box::fallback_inline_strut,
        },
        intrinsic_limits,
        leaf_context::IntrinsicSize,
        line_clamp,
        list_marker::{list_marker_geometry_entry, list_marker_token, prepare_list_marker},
        list_marker_shape, margin_trim,
        model_text::subtree_text,
        multicol, orthogonal,
        percentages::length_evidence::{
            height_basis_uses_percentage, mark_percentage_length_expressions,
        },
        pretty,
        reasons::{push_scrollbar_reason, push_unresolved_once, split_scrollbar_unresolved},
        replaced::{
            lengths::{
                REPLACED_SIZE_UNKNOWN, neutralize_replaced_size, unproven_replaced_size_reason,
            },
            natural_size::replaced_intrinsic,
        },
        scroll,
        scrollbar_layout::{apply_scrollbar_layout, scrollbar_layout_plan},
        style_values::{computed_lengths_px, keyword, number, physical_float_side},
        table, text_fit, text_rules,
        text_style::{font_environment, specified_font_size_of, text_style},
        truncation, units,
        writing_mode::{WritingModeOrientation, vertical_writing_mode_reason},
        zoom::{apply_element_zoom, positive_zoom},
    },
    measure::TextStyle,
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Dimension, Display, LengthPercentageAuto, Size},
};

impl<'a> Builder<'a> {
    pub(in crate::engine) fn build_element(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        if let Some(nodes) = orthogonal::build(self, element, inherited, parent) {
            return nodes;
        }
        let mut style = compute_element_style(element, inherited, self.env);
        if element.shadow_tree_is_unresolved() {
            push_unresolved_once(&mut style.unresolved, SHADOW_ROOT_UNKNOWN);
        }
        if let Some(reason) = self
            .writing_mode_evidence
            .get(&element.id)
            .copied()
            .and_then(vertical_writing_mode_reason)
            .or_else(|| self.writing_mode_reach.get(&element.id).copied())
        {
            push_unresolved_once(&mut style.unresolved, reason);
        }
        let parent_env = self.env;
        initial_letter::apply_letter(element, &mut style, inherited, parent_env, self.measurer);
        let zoomed_env = apply_element_zoom(&mut style, parent_env);
        let is_root = !self.root_element_seen;
        self.root_element_seen = true;
        if is_root {
            self.root_id = Some(element.id.clone());
        }
        let (element_env, element_line_height) = font_environment(
            &mut style,
            inherited,
            zoomed_env,
            self.measurer,
            (self.root_line_height, self.root_font_units),
            is_root,
        );
        if is_root && element_line_height.is_some() {
            self.root_line_height = element_line_height;
        }
        initial_letter::apply_host(element, &mut style, element_line_height);
        if is_root {
            self.root_font_units = element_env.font.root;
        }
        units::enter_container(&mut style, &element.id, self.containers);
        blockify_out_of_flow(element, &mut style);
        if table::internal(table_role(element, &style))
            && (self.child_item_context != ItemContext::Flow
                || physical_float_side(&style).is_some()
                || matches!(
                    keyword(&style.values, sm::StyleProperty::Position),
                    Some("absolute" | "fixed")
                ))
        {
            style.values.insert(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "block".to_owned(),
                },
            );
        }
        self.env = element_env;
        // First, because layout can still resolve these once the container has a size.
        mark_container_query_lengths(&mut style);
        mark_unknown_font_metrics(&mut style, self.env.font);
        mark_percentage_length_expressions(&mut style);
        let font_size = specified_font_size_of(&style, self.env, self.env.root_font_size);
        let leading_share = text_rules::TextRules::of(&style, self.env).leading_share;
        let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
        let mut list_marker =
            match prepare_list_marker(element, self.env, leading_share, rtl, self.measurer) {
                Ok(marker) => marker,
                Err(reason) => {
                    push_unresolved_once(
                        &mut style.unresolved,
                        &list_marker_geometry_entry(element, &reason),
                    );
                    None
                }
            };
        if let Some(marker) = list_marker.as_mut()
            && let Some(reason) = list_marker_shape::apply(marker, &style, self.env, font_size)
        {
            push_unresolved_once(
                &mut style.unresolved,
                &list_marker_geometry_entry(element, reason),
            );
        }
        if list_marker.as_ref().is_some_and(|marker| marker.outside)
            && (style.unresolved_values).contains_key(&sm::StyleProperty::WritingDirection)
        {
            push_unresolved_once(
                &mut style.unresolved,
                &list_marker_geometry_entry(
                    element,
                    "the side of an outside marker follows an unproven direction",
                ),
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
            self.env = parent_env;
            return Vec::new();
        }
        let part = role.map(|role| table::Part::of(element, &style, self.env, role, self.measurer));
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
            && inline_only(element.visual_children(), &style, self.env);
        let all_text = !element.visual_children().is_empty()
            && element
                .visual_children()
                .iter()
                .all(|child| matches!(child, sm::Node::Text(_)));
        let no_children = element.visual_children().is_empty();
        let intrinsic = if replaced_size_unknown.is_some() {
            Some(IntrinsicSize::full(0.0, 0.0))
        } else if controls::sized(element, &style) {
            // A control has no intrinsic aspect ratio. Evaluate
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
            replaced_intrinsic(element, &style, self.env)
                .map(|(width, height)| IntrinsicSize::full(width * zoom, height * zoom))
        };
        if (all_text || no_children || inline_group) && !table::holds_parts(role) {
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
                inline_tokens.insert(0, list_marker_token(marker, &style, self.measurer));
            }
            // Multi-column layout fragments these lines into column boxes whose
            // per-column breaking this pass does not model, so no strategy applies.
            let multicol = [
                sm::StyleProperty::ColumnCount,
                sm::StyleProperty::ColumnWidth,
            ]
            .iter()
            .any(|property| style.values.contains_key(property));
            text_fit::plan(
                text_fit::Rule::of(&style, self.env),
                &items,
                &mut inline_tokens,
            );
            if !text_fit::limits_height(&style, self.env) {
                style.unresolved.push(text_fit::HEIGHT.to_owned());
            }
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
                        | "table-cell"
                        | "table-caption"
                );
            let node = self.leaf(LeafSpec {
                id: element.id.clone(),
                kind: "element".to_owned(),
                tag: Some(element.tag.clone()),
                style: &style,
                text,
                text_style,
                intrinsic,
                inline_items: items,
                inline_tokens,
                list_marker,
                inline_align: align,
                parent,
                measure_insets: Size {
                    width: 0.0,
                    height: 0.0,
                },
            });
            if no_content && let Some(context) = self.tree.get_node_context_mut(node) {
                context.no_content = true;
            }
            self.record_image_view_box(element, &style, node);
            if let Some(part) = part {
                self.table_parts.insert(u64::from(node), part);
            }
            self.env = parent_env;
            return vec![node];
        }
        let mut children = Vec::new();
        let mut taffy_style = taffy_style(&style, self.env, &element.tag, false);
        self.take_optical_insets(&element.id, &style, &mut taffy_style);
        let transformable = self.transformable(&element.id, &style, Some(&element.tag));
        let contains = self.positioned_container(&element.id, &style, Some(&element.tag));
        if contains.absolute {
            hold_positioned_descendants(&mut taffy_style);
        }
        let orientation = self
            .writing_mode_evidence
            .get(&element.id)
            .copied()
            .unwrap_or(WritingModeOrientation::Horizontal);
        let scrollbar_plan = scrollbar_layout_plan(&style, self.scrollbar_environment, orientation);
        apply_scrollbar_layout(&scrollbar_plan, &mut taffy_style);
        if scrollbar_plan.inline_unknown || scrollbar_plan.block_unknown {
            self.scrollbar_gutter_risks.insert(
                element.id.clone(),
                ScrollbarGutterRisk {
                    inline: scrollbar_plan.inline_unknown,
                    block: scrollbar_plan.block_unknown,
                },
            );
        }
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
        if let Some(role) = role.filter(|role| table::holds_parts(Some(*role))) {
            // The solver's rows are flex and grid boxes, but a cell is no item of them.
            self.child_item_context = ItemContext::Flow;
            let nodes: Vec<&sm::Node> = element.visual_children().iter().collect();
            children.extend(self.build_table_children(&nodes, &style, role));
        } else if full_line {
            for child in element.visual_children() {
                children.extend(self.build_node(child, &style, child_parent_placeholder));
            }
        } else if let Some(content) = self.build_generated_content(element, &style) {
            children.extend(content);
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
        if keyword(&style.values, sm::StyleProperty::Direction) == Some("overlay") {
            // Every child shares the one cell, whatever its own grid placement says.
            for &child in &ordered_children {
                let mut item = self.tree.style(child).expect("built overlay item").clone();
                item.grid_column = taffy::style_helpers::line(1);
                item.grid_row = taffy::style_helpers::line(1);
                self.tree
                    .set_style(child, item)
                    .expect("place overlay item");
            }
        }
        if previous_context == ItemContext::Flow && taffy_style.display == Display::Flex {
            for &child in &ordered_children {
                if let Some(height) = capped_column_minimum(&self.tree, &taffy_style, child) {
                    let mut item = self.tree.style(child).expect("built flex item").clone();
                    item.min_size.height = LengthPercentageAuto::length(height);
                    self.tree
                        .set_style(child, item)
                        .expect("set automatic minimum");
                    self.capped_column_items.insert(u64::from(child));
                }
            }
        }
        let node = self
            .tree
            .new_with_children(taffy_style, &ordered_children)
            .expect("allocate element");
        self.intrinsic_limits
            .extend(intrinsic_limits::IntrinsicLimits::of(node, &style));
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
        let (mut unresolved, scroll_indicator_evidence) =
            split_scrollbar_unresolved(style.unresolved.clone());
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
        // The first and last formatted lines of a box with block children are inside those
        // children; trimming through them is not laid out.
        if keyword(&style.values, sm::StyleProperty::TextBoxTrim).is_some_and(|trim| trim != "none")
            && text_rules::trims_its_lines(
                keyword(&style.values, sm::StyleProperty::Display)
                    .unwrap_or_else(|| default_display(&element.tag)),
            )
        {
            unresolved.push(TEXT_BOX_TRIM_BLOCK_CHILDREN.to_owned());
        }
        if [
            sm::StyleProperty::FirstBaselineOffset,
            sm::StyleProperty::LastBaselineOffset,
        ]
        .into_iter()
        .any(|property| {
            matches!(
                style.values.get(&property),
                Some(sm::StyleValue::Length { .. })
            )
        }) {
            unresolved.push(text_rules::BASELINE_OFFSET_BLOCK_CHILDREN.to_owned());
        }
        let containment = BoxContainment::of(&style, self.env, font_size);
        if containment.layout {
            self.layout_contained.insert(element.id.clone());
        }
        if let Some(trim) = margin_trim::Trim::of(&style.values) {
            self.margin_trims.push((node, trim));
        }
        self.note_placement(&element.id, &style);
        if let Some(size) = containment.size {
            self.size_contained.insert(u64::from(node), size);
        } else if containment.inline.is_some() {
            unresolved.push(containment::INLINE_SIZE_UNSUPPORTED.to_owned());
        }
        self.records.push(Record {
            image_view_box: None,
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
            inline_align_last: None,
            inline_justify: Default::default(),
            inline_vertical_align: None,
            inline_no_wrap: false,
            paint_transform: crate::transform::TransformStyle::of(
                &style.values,
                self.env,
                font_size,
                self.child_item_context != ItemContext::Flow,
            )
            .filter(|_| transformable),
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
            transformed: transformable
                && crate::transform::transform_stacking_context(&style.values),
            contains,
            scroll: scroll::ScrollStyle::of(&style, self.env, font_size),
            anchor: anchor::AnchorStyle::of(&style, self.env, font_size),
            top_layer: keyword(&style.values, sm::StyleProperty::TopLayer) == Some("auto"),
            placement_hidden: false,
            placement_anchor: None,
            display: Some(
                keyword(&style.values, sm::StyleProperty::Display)
                    .unwrap_or_else(|| default_display(&element.tag))
                    .to_owned(),
            ),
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
            width_auto: css_size_auto_with_pending(&style, sm::StyleProperty::Width),
            height_auto: css_size_auto_with_pending(&style, sm::StyleProperty::Height),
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
            overrides: style_override_facts(&style),
            max_lines: None,
            block_ellipsis: false,
            clamp: line_clamp::Clamp::of_block(&style, &element.tag),
            inline_truncation: false,
            inline_truncation_overflow_x: None,
            inline_truncation_overflow_y: None,
            inline_rtl: false,
            inline_container_style: TextStyle::default(),
            inline_truncations: BTreeMap::new(),
            truncation_position: truncation::Position::End,
        });
        if let Some(part) = part {
            self.table_parts.insert(u64::from(node), part);
        }
        if role == Some(TableRole::Table) {
            self.tables.push(node);
        }
        self.env = parent_env;
        vec![node]
    }
}

const TEXT_BOX_TRIM_BLOCK_CHILDREN: &str =
    "textBoxTrim: trimming the first and last lines inside block children is not laid out yet";

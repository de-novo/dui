//! The style, list marker and natural size of an element, before its box is built.

use super::{
    builder::Builder,
    item_context::ItemContext,
    record::css_size_auto_with_pending,
    table_role::{TableRole, table_role},
};
use crate::{
    engine::{
        container_units::length_evidence::mark_container_query_lengths,
        controls,
        controls::form_control_intrinsic_size,
        element_style::{blockify_out_of_flow, compute_element_style, default_display},
        font_metric_evidence::{mark_unknown_font_metrics, note_unproven_viewport_lengths},
        initial_letter,
        inline::content::SHADOW_ROOT_UNKNOWN,
        leaf_context::IntrinsicSize,
        list_marker::{PreparedListMarker, list_marker_geometry_entry, prepare_list_marker},
        list_marker_shape,
        percentages::length_evidence::mark_percentage_length_expressions,
        reasons::push_unresolved_once,
        replaced::{
            lengths::REPLACED_SIZE_UNKNOWN,
            natural_size::{has_only_a_ratio, replaced_intrinsic},
        },
        style_values::{keyword, physical_float_side},
        table, text_rules,
        text_style::font_environment,
        units,
        writing_mode::vertical_writing_mode_reason,
        zoom::{apply_element_zoom, positive_zoom},
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::NodeId;

/// An element whose box is being built. The environment of the builder is the one of its style.
pub(super) struct ElementBox<'e> {
    pub(super) element: &'e sm::Element,
    pub(super) style: ComputedStyle,
    pub(super) font_size: f64,
    pub(super) role: Option<TableRole>,
    pub(super) part: Option<table::Part>,
    pub(super) list_marker: Option<PreparedListMarker>,
    pub(super) intrinsic: Option<IntrinsicSize>,
    pub(super) parent: Option<NodeId>,
}

impl ElementBox<'_> {
    pub(super) fn display(&self) -> &str {
        display(self.element, &self.style)
    }

    /// Takes the marker away because the layout cannot place it.
    pub(super) fn drop_list_marker(&mut self, reason: &str) {
        push_unresolved_once(
            &mut self.style.unresolved,
            &list_marker_geometry_entry(self.element, reason),
        );
        self.list_marker = None;
    }
}

pub(super) fn display<'s>(element: &sm::Element, style: &'s ComputedStyle) -> &'s str {
    keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag))
}

impl Builder<'_> {
    /// Computes the style of an element and makes its environment the one of the builder.
    pub(super) fn enter_element(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
    ) -> ComputedStyle {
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
        if self
            .viewport_gutter
            .as_ref()
            .is_some_and(|gutter| !gutter.reasons.is_empty())
        {
            note_unproven_viewport_lengths(&mut style);
        }
        style
    }

    /// The marker of a list item. A reason why it has none is added to the style.
    pub(super) fn list_marker(
        &mut self,
        element: &sm::Element,
        style: &mut ComputedStyle,
        font_size: f64,
    ) -> Option<PreparedListMarker> {
        let bullet = super::super::native_bullet::with_marker(element, style, font_size);
        let element = bullet.as_ref().unwrap_or(element);
        let leading_share = text_rules::TextRules::of(style, self.env).leading_share;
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
            && let Some(reason) = list_marker_shape::apply(marker, style, self.env, font_size)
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
        list_marker
    }

    /// The size the element has without its CSS size: that of its picture or control.
    pub(super) fn intrinsic_size(
        &mut self,
        element: &sm::Element,
        style: &mut ComputedStyle,
    ) -> Option<IntrinsicSize> {
        if !controls::sized(element, style) {
            let zoom = positive_zoom(self.env.zoom);
            return replaced_intrinsic(element, style, self.env).map(|(width, height)| {
                IntrinsicSize {
                    only_ratio: has_only_a_ratio(element),
                    ..IntrinsicSize::full(width * zoom, height * zoom)
                }
            });
        }
        // A control has no intrinsic aspect ratio. Evaluate
        // only the automatic axes: a definite CSS size never needs the intrinsic
        // axis and must not inherit its unknown reason.
        let width_auto = css_size_auto_with_pending(style, sm::StyleProperty::Width) == Some(true);
        let height_auto =
            css_size_auto_with_pending(style, sm::StyleProperty::Height) == Some(true);
        // A share of the parent's width is automatic while the parent asks for the width of its
        // contents (CSS Sizing 3 §5.2.1), so the control's own width still counts there.
        let width_share = matches!(
            style.values.get(&sm::StyleProperty::Width),
            Some(sm::StyleValue::Length {
                unit: sm::LengthUnit::Percent,
                ..
            })
        );
        if !width_auto && !height_auto && !width_share {
            return None;
        }
        let control = form_control_intrinsic_size(element, style, self.env, self.measurer);
        let shared_width = control
            .width
            .clone()
            .ok()
            .or(control.fallback_width)
            .filter(|_| width_share);
        let mut proven = |auto: bool, axis: &str, size: Result<f64, String>| {
            if !auto {
                return None;
            }
            size.map_err(|reason| {
                push_unresolved_once(
                    &mut style.unresolved,
                    &format!("{REPLACED_SIZE_UNKNOWN}: {axis}: {reason}"),
                );
            })
            .ok()
        };
        // Even when neither axis is proven, the control keeps the existing
        // zero-box measure fallback. The missing axes remain unknown evidence;
        // they are never written as proven zero dimensions.
        Some(IntrinsicSize {
            width: shared_width
                .or_else(|| proven(width_auto, "width", control.width))
                .or(control.fallback_width.filter(|_| width_auto)),
            height: proven(height_auto, "height", control.height),
            only_ratio: false,
            proportional: controls::kind_of(element) == Some(crate::controls::InputKind::Image),
        })
    }
}

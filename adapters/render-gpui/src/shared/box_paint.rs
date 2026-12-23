//! Paints the parts of one box: background, borders, image, lines and outline.

use super::{
    background::paint_fill,
    border_image,
    border_sides::{Stroke, border_sides, outline},
    borders::{paint_border, paint_ring},
    box_extras, box_shadow, box_shape,
    clips::with_clip,
    control_text, control_value, corner_fill,
    decorated_box::{around_legend, decorated_box},
    drawing::Part,
    fragment_parts, gap_rule,
    image_paint::{paint_image_node, paint_missing},
    light_shadow, line_style, native_paint,
    painter::{SharedPainter, hidden},
    popover_arrow,
    radii::{EllipticalRadii, elliptical_radii, inset},
    row_stripes, scroll_indicators, shadow_outline,
    style_values::{Rect, Values, edges, frame, keyword, with_opacity},
};
use crate::{
    hsla,
    paint_order::{Painted, Styles},
};
use dui_layout::{BorderSide, BoxNode};
use gpui::{App, Bounds, Edges, Window, point, px, size};

impl<'a> SharedPainter<'a> {
    /// Draw the shadow, background and borders of an inline box, one line at a time. The box
    /// is sliced where it wraps: its side borders and rounded corners are only at its real
    /// ends (CSS Fragmentation 3 §box-decoration-break `slice`), unless it is cloned.
    pub(super) fn paint_inline_box(
        &self,
        node: &'a BoxNode,
        parent_opacity: f32,
        window: &mut Window,
        cx: &App,
    ) {
        let Some(last) = node.inline_fragments.len().checked_sub(1) else {
            return;
        };
        let values = self.values(node);
        let opacity = self.opacity(node).unwrap_or(parent_opacity);
        if opacity <= 0. || hidden(&values) {
            return;
        }
        let outlined = self.paint_text_background(node, &values, opacity, window);
        // A cloned box is a whole box on every line (layout gave each fragment its edges).
        let clone = keyword(&values, "boxDecorationBreak") == Some("clone");
        for index in 0..=last {
            let (part, visible) = fragment_parts::inline_part(node, index, clone);
            let rect = frame(&part);
            let paint = |window: &mut Window| {
                let radii = elliptical_radii(&values, rect);
                let shadows = box_shadow::layers(&values, self.css_pixel(&node.id), opacity);
                self.paint_light_shadow(node, &values, (rect, radii), opacity, window);
                shadow_outline::paint(self, node, &values, (rect, radii), &shadows, window);
                corner_fill::paint(&values, (rect, radii), opacity, window);
                // A text-clipped background paints through the glyphs; see `paint_fragment`.
                if !outlined && !crate::glyph_paint::clips_text(&values) {
                    paint_fill(&part, &values, self.env, opacity, window);
                }
                let (padding, padding_radii) = inset(rect, radii, edges(part.border));
                box_shadow::paint_inset(window, rect, (padding, padding_radii), &shadows);
                self.paint_border_lines(&part, &values, opacity, window);
            };
            // A cloned part is a whole box with its own edges, so nothing is cut.
            if last == 0 || clone {
                paint(window);
                continue;
            }
            let mask = crate::transform::local_mask(window);
            let clip = fragment_parts::inline_clip(
                &node.inline_fragments[index],
                visible,
                mask,
                window.scale_factor(),
            );
            with_clip(window, clip, Default::default(), paint);
        }
        self.paint_drawing_side(&Painted { node, opacity }, Part::Under, window, cx);
    }

    /// The shadow a raised box casts from its light source, under its other shadows.
    fn paint_light_shadow(
        &self,
        node: &BoxNode,
        values: &Values,
        (rect, radii): (Rect, EllipticalRadii),
        opacity: f32,
        window: &mut Window,
    ) {
        let outline = light_shadow::Outline::Rounded(rect, radii);
        light_shadow::paint(window, values, &outline, self.scene(&node.id, opacity));
    }

    /// Where the box `id` stands for its light source.
    pub(super) fn scene(&self, id: &str, opacity: f32) -> light_shadow::Scene {
        light_shadow::Scene {
            unit: self.css_pixel(id),
            opacity,
            window: (self.env.width, self.env.height),
        }
    }

    /// Draw the shadow, background and borders of a block box split over columns, one
    /// fragment at a time (CSS Fragmentation 3 §box-decoration-break).
    fn paint_block_box(&self, node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
        let Some(last) = node.block_fragments.len().checked_sub(1) else {
            return;
        };
        let clone = keyword(values, "boxDecorationBreak") == Some("clone");
        for index in 0..=last {
            let (part, visible) = fragment_parts::block_part(node, index, clone);
            let mut clip = crate::transform::local_mask(window);
            if !clone && index > 0 {
                clip.size.height = clip.bottom() - visible.top();
                clip.origin.y = visible.top();
            }
            if !clone && index < last {
                clip.size.height = visible.bottom() - clip.top();
            }
            let rect = frame(&part);
            // The part has no children or lines of its own; the box's content counts.
            let content = !node.children.is_empty() || !node.text_lines.is_empty();
            with_clip(window, clip, Default::default(), |window| {
                let radii = elliptical_radii(values, rect);
                let shadows = box_shadow::layers(values, self.css_pixel(&node.id), opacity);
                self.paint_light_shadow(node, values, (rect, radii), opacity, window);
                shadow_outline::paint(self, node, values, (rect, radii), &shadows, window);
                corner_fill::paint(values, (rect, radii), opacity, window);
                if !crate::effects::paint_background(
                    &part,
                    values,
                    self.env,
                    (opacity, self.scale),
                    content,
                    window,
                ) {
                    paint_fill(&part, values, self.env, opacity, window);
                }
                let (padding, padding_radii) = inset(rect, radii, edges(part.border));
                box_shadow::paint_inset(window, rect, (padding, padding_radii), &shadows);
                self.paint_border_lines(&part, values, opacity, window);
            });
        }
    }

    /// The borders that the cells of a table share. Each line looks like the side of the
    /// element it belongs to.
    pub(super) fn paint_table_lines(&self, of: &Painted<'a>, window: &mut Window) {
        for line in of.node.collapsed_borders.iter().flatten() {
            let Some(values) = self.context.styles.get(&line.node_id) else {
                continue;
            };
            let mut widths = Edges::default();
            let side = match line.side {
                BorderSide::Top => {
                    widths.top = px(line.height as f32);
                    0
                }
                BorderSide::Right => {
                    widths.right = px(line.width as f32);
                    1
                }
                BorderSide::Bottom => {
                    widths.bottom = px(line.height as f32);
                    2
                }
                BorderSide::Left => {
                    widths.left = px(line.width as f32);
                    3
                }
            };
            let sides = border_sides(values, widths);
            let rect = Bounds::new(
                point(
                    px((of.node.x + line.x) as f32),
                    px((of.node.y + line.y) as f32),
                ),
                size(px(line.width as f32), px(line.height as f32)),
            );
            let Stroke { style, color, .. } = sides[side];
            let Some(halves) = line_style::shared_halves(style, color) else {
                paint_ring(rect, Default::default(), sides, of.opacity, window);
                continue;
            };
            let upright = matches!(line.side, BorderSide::Left | BorderSide::Right);
            for (index, color) in halves.into_iter().enumerate() {
                let mut half = rect;
                if upright {
                    half.size.width *= 0.5;
                    half.origin.x += half.size.width * index as f32;
                } else {
                    half.size.height *= 0.5;
                    half.origin.y += half.size.height * index as f32;
                }
                crate::transform::fill_rect(
                    window,
                    half,
                    Default::default(),
                    with_opacity(hsla(color), of.opacity),
                );
            }
        }
    }

    /// The border image when one is drawn, the border lines otherwise.
    fn paint_border_lines(
        &self,
        node: &BoxNode,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) {
        if node.collapsed_borders.is_some() {
            return;
        }
        let border = [
            node.border.top,
            node.border.right,
            node.border.bottom,
            node.border.left,
        ]
        .map(|width| width as f32);
        let unit = self.css_pixel(&node.id);
        around_legend(node, window, &mut |window| {
            if !border_image::paint(
                window,
                frame(node),
                border,
                values,
                self.env,
                (opacity, unit),
            ) {
                paint_border(node, values, opacity, window);
            }
        });
    }

    /// Whether the box itself draws anything around its content.
    pub(super) fn decorates(&self, of: &Painted<'a>) -> bool {
        let node = of.node;
        // The block container draws an inline box, line by line, under its text.
        of.opacity > 0.0
            && node.kind != "text"
            && node.inline_fragments.is_empty()
            // An empty box still casts its shadow.
            && (node.width > 0.0
                || node.height > 0.0
                || self.style(node).is_some_and(box_shadow::casts))
    }

    pub(super) fn paint_decoration(&self, of: &Painted<'a>, window: &mut Window) {
        let opacity = of.opacity;
        let node = &*decorated_box(of.node);
        let rect = frame(node);
        if node.kind == "placeholder" {
            paint_missing(rect, window);
            return;
        }
        let values = self.values(node);
        let values = values.as_ref();
        if hidden(values) {
            return;
        }
        // Avoid submitting off-band boxes when a rounded clip has multiple bands.
        if !box_shadow::casts(values)
            && !values.contains_key("filter")
            && !values.contains_key("borderImage")
            && !values.contains_key("boxShape")
            && !rect.intersects(&crate::transform::local_mask(window))
        {
            return;
        }
        if box_extras::hidden_empty_cell(node, values, self.context) {
            return;
        }
        if !node.block_fragments.is_empty() && self.native(node, values).is_none() {
            self.paint_block_box(node, values, opacity, window);
            return;
        }
        if (box_shape::applies(values) || node.edge_cutout.is_some())
            && self.paint_box_shape(node, values, opacity, window)
        {
            return;
        }
        let radii = elliptical_radii(values, rect);
        let shadows = box_shadow::layers(values, self.css_pixel(&node.id), opacity);
        self.paint_light_shadow(node, values, (rect, radii), opacity, window);
        shadow_outline::paint(self, node, values, (rect, radii), &shadows, window);
        corner_fill::paint(values, (rect, radii), opacity, window);
        // A value bar is painted between the background and an inset shadow.
        let bar = self
            .context
            .nodes
            .get(&node.id)
            .filter(|entry| control_value::is_bar(entry));
        if let Some(entry) = bar.filter(|entry| control_value::native(entry, values)) {
            let look = (self.env, self.dark(&node.id));
            control_value::paint(node, entry, values, look, opacity, window);
            box_shadow::paint_inset(window, rect, (rect, radii), &shadows);
            return;
        }
        if bar.is_none()
            && let Some(entry) = self.native(node, values)
        {
            self.paint_native_control(node, entry, values, opacity, window);
            return;
        }
        let content = !node.children.is_empty()
            || !node.text_lines.is_empty()
            || !node.inline_ellipses.is_empty()
            || bar.is_some()
            || self.is_image(node);
        let mut fill = |window: &mut Window| {
            if !crate::effects::paint_background(
                node,
                values,
                self.env,
                (opacity, self.scale),
                content,
                window,
            ) {
                paint_fill(node, values, self.env, opacity, window);
            }
        };
        match self.cells_of_row(node, values) {
            _ if self.background_is_covered(node, values) => {}
            Some(cells) => {
                for cell in cells {
                    with_clip(window, cell, Default::default(), &mut fill);
                }
            }
            None => fill(window),
        }
        row_stripes::paint(self, node, values, (rect, radii), opacity, window);
        popover_arrow::paint(node, values, opacity, window);
        let (padding, padding_radii) = inset(rect, radii, edges(node.border));
        box_shadow::paint_inset(window, rect, (padding, padding_radii), &shadows);
        self.paint_border_lines(node, values, opacity, window);
        if let Some(entry) = bar {
            let look = (self.env, self.dark(&node.id));
            control_value::paint(node, entry, values, look, opacity, window);
        }
        // Gap decorations are painted just above the border (CSS Gaps 1).
        gap_rule::paint(node, values, (opacity, self.scale), window);
        if let Some(entry) = self.context.nodes.get(&node.id) {
            native_paint::paint_particles(node, entry, self.scale, opacity, window);
        }
    }

    pub(super) fn paint_scroll_indicators(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        if !hidden(&values) {
            scroll_indicators::paint(of.node, &values, of.opacity, window);
        }
    }

    pub(super) fn paint_resize_handle(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        if !hidden(&values) {
            box_extras::paint_resize_handle(of.node, &values, (of.opacity, self.scale), window);
        }
    }

    pub(super) fn paint_image(&self, of: &Painted<'a>, window: &mut Window, cx: &App) {
        let values = self.values(of.node);
        if hidden(&values) || !frame(of.node).intersects(&crate::transform::local_mask(window)) {
            return;
        }
        if let Some(entry) = self.context.nodes.get(&of.node.id) {
            paint_image_node(self, of.node, entry, &values, of.opacity, (window, cx));
        }
    }

    /// The inline boxes of a block container, outer ones first.
    pub(super) fn paint_inline_boxes(
        &self,
        parent: &'a BoxNode,
        opacity: f32,
        window: &mut Window,
        cx: &App,
    ) {
        for child in &parent.children {
            if child.inline_fragments.is_empty() || self.raised.borrow().contains(&child.id) {
                continue;
            }
            self.paint_inline_box(child, opacity, window, cx);
            let opacity = self.opacity(child).unwrap_or(opacity);
            self.paint_inline_boxes(child, opacity, window, cx);
        }
    }

    /// The lines of a block container that belong to one raised inline box, or to none.
    pub(super) fn paint_lines(
        &self,
        container: &BoxNode,
        raised: Option<&str>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (index, fragment) in container.text_lines.iter().enumerate() {
            if control_text::is_stand_in(fragment) {
                continue;
            }
            let mask = crate::transform::local_mask(window);
            let baseline = px((container.y + fragment.baseline) as f32);
            let extent = px((fragment.height + fragment.style.font.size) as f32);
            if !fragment.list_marker
                && (baseline + extent < mask.top() || baseline - extent > mask.bottom())
            {
                continue;
            }
            if self
                .raised_box(container, fragment.node_id.as_deref())
                .as_deref()
                == raised
            {
                self.paint_selectable_fragment(container, (index, fragment), opacity, window, cx);
            }
        }
    }

    pub(super) fn paint_outline(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        let rect = frame(of.node);
        // An empty box still has an outline (CSS UI 4 §5).
        if hidden(&values) || box_extras::hidden_empty_cell(of.node, &values, self.context) {
            return;
        }
        if keyword(&values, "outlineStyle") == Some("auto") {
            let shape = (&*values, rect, elliptical_radii(&values, rect));
            self.paint_focus_ring(of.node, shape, of.opacity, window);
            return;
        }
        if self.paint_text_outline(of.node, &values, of.opacity, window) {
            return;
        }
        if let Some((outer, radii, stroke)) = outline(
            &values,
            rect,
            elliptical_radii(&values, rect),
            self.css_pixel(&of.node.id),
        ) {
            paint_ring(outer, radii, [stroke; 4], of.opacity, window);
        }
    }
}

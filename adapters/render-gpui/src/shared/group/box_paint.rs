//! The CPU drawing of a group's box steps: shadows, backgrounds, borders, outlines, text
//! decorations, images and glyph runs, at dui-layout geometry.

use super::{
    super::{box_extras, box_shadow, glyph_baseline},
    Drawer, Glyphs,
    blending::{clip_into, over_into, sub_raster, work},
    plan::{line_area, own},
    raised_shadow,
};
use crate::{
    effects,
    glyph_tone::Tone,
    paint_order::Styles as _,
    raster,
    raster::{Pixel, Raster},
    shared::{
        border_sides::{border_sides, outline},
        decorated_box::decorated_box,
        fragment_parts::{inline_clip, inline_part},
        image_paint::fitted_picture,
        images::Image,
        inline_drawing,
        painter::hidden,
        pixel_snapping::FINEST,
        radii::{EllipticalRadii, elliptical_radii, inset},
        style_values::{Rect, Values, color_value, edges, frame, keyword},
        text_runs::line_glyphs,
        text_selection::Highlight,
    },
};
use dui_layout::{BoxNode, PixelSnapping};
use gpui::{point, px};
use serde_json::Value;

impl Drawer<'_, '_> {
    /// The shadows, background and border of a box. Those of a box that is not put on whole
    /// pixels cover the pixels at their edges in part.
    pub(super) fn decoration(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        let grid = out.place.zoom;
        if node.pixel_snapping == PixelSnapping::None {
            out.place.zoom = FINEST;
        }
        let drawn = self.decorate(out, node, alpha);
        out.place.zoom = grid;
        drawn
    }

    fn decorate(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        let node = &*decorated_box(node);
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let empty = Values::new();
        let raw = own(self.painter, node).unwrap_or(&empty);
        if !raised_shadow::is_apart(self.painter, node) {
            self.elevation_shadow(out, node, &values, alpha)?;
        }
        if let Some(shapes) = self.painter.shapes(node, &values) {
            return self.shaped_decoration(out, (node, &shapes), (&values, raw), alpha);
        }
        let rect = self.at(frame(node));
        let radii = elliptical_radii(&values, rect);
        let shadows = box_shadow::own_layers(&values, self.painter.css_pixel(&node.id), 1.0);
        for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
            self.outer_shadow(out, rect, radii, shadow, alpha);
        }
        if box_extras::hidden_empty_cell(node, &values, self.painter.context) {
            return Some(());
        }
        if let Some(mut background) = sub_raster(out, rect) {
            self.in_model(&mut background, rect, |raster, rect| {
                effects::background(raster, rect, raw, self.painter.env)
            })?;
            over_into(out, &background, alpha);
        }
        let (padding, padding_radii) = inset(rect, radii, edges(node.border));
        for shadow in shadows.iter().filter(|shadow| shadow.inset) {
            self.inset_shadow(out, (padding, padding_radii), shadow, alpha);
        }
        let sides = border_sides(&values, edges(node.border));
        if let Some(side) = sides.iter().find(|side| side.width > px(0.0)) {
            let ink = raster::color_pixel(side.color).map(|value| value * alpha);
            fill_ring(
                out,
                (rect, radii),
                Some((padding, padding_radii)),
                |pixel, share| raster::over(pixel, ink.map(|value| value * share)),
            );
        }
        Some(())
    }

    /// The backgrounds, borders and shadows of the inline boxes in `parent`, outer ones first,
    /// as [`SharedPainter::paint_inline_boxes`] paints them.
    pub(super) fn inline_boxes(
        &self,
        out: &mut Raster,
        parent: &BoxNode,
        (opacity, base): (f32, f32),
    ) -> Option<()> {
        for child in self.painter.inline_boxes(parent) {
            let opacity = self.painter.opacity(child).unwrap_or(opacity);
            self.inline_box(out, child, self.alpha(opacity, base))?;
            self.inline_boxes(out, child, (opacity, base))?;
        }
        Some(())
    }

    /// The decoration of one inline box, line by line: cut where the box goes on in another
    /// line, unless it is cloned.
    pub(super) fn inline_box(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        if alpha <= 0.0 {
            return Some(());
        }
        let clone = keyword(&self.painter.values(node), "boxDecorationBreak") == Some("clone");
        for (index, fragment) in node.inline_fragments.iter().enumerate() {
            let (part, visible) = inline_part(node, index, clone);
            if clone || node.inline_fragments.len() == 1 {
                self.decoration(out, &part, alpha)?;
                continue;
            }
            let area = self.at(inline_clip(fragment, visible, self.shown(out), out.scale));
            let Some(mut inside) = sub_raster(out, area) else {
                continue;
            };
            over_into(&mut inside, out, 1.0);
            self.decoration(&mut inside, &part, alpha)?;
            clip_into(out, &inside, area, EllipticalRadii::default());
        }
        Some(())
    }

    /// The lines of a block container that belong to the raised inline box `raised`, or
    /// to none.
    pub(super) fn lines(
        &self,
        out: &mut Raster,
        container: &BoxNode,
        raised: Option<&str>,
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        for (index, fragment) in container.text_lines.iter().enumerate() {
            if self
                .painter
                .raised_box(container, fragment.node_id.as_deref())
                .as_deref()
                == raised
            {
                self.fragment(out, container, (index, fragment), base, glyphs)?;
            }
        }
        Some(())
    }

    /// The text of a form control that shows nothing else.
    pub(super) fn field(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        alpha: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let Some(text) = glyphs.field(self.painter, node) else {
            return Some(());
        };
        let field = self.at(text.field);
        let Some(mut inside) = sub_raster(out, field) else {
            return Some(());
        };
        over_into(&mut inside, out, 1.0);
        let color = (text.color)
            .or_else(|| color_value(&values, "textFillColor"))
            .or_else(|| color_value(&values, "color"))
            .unwrap_or(0x000000ff);
        for fragment in text.fragments(node) {
            let ink = (color, alpha * text.opacity, None);
            self.ink(&mut inside, node, &fragment, ink, glyphs)?;
        }
        clip_into(out, &inside, field, EllipticalRadii::default());
        Some(())
    }

    pub(super) fn outline(&self, out: &mut Raster, node: &BoxNode, alpha: f32) {
        let values = self.painter.values(node);
        if hidden(&values) {
            return;
        }
        let rect = self.at(frame(node));
        if let Some((outer, outer_radii, stroke)) = outline(
            &values,
            rect,
            elliptical_radii(&values, rect),
            self.painter.scale,
        ) {
            let inner = inset(outer, outer_radii, gpui::Edges::all(stroke.width));
            let ink = raster::color_pixel(stroke.color).map(|value| value * alpha);
            fill_ring(out, (outer, outer_radii), Some(inner), |pixel, share| {
                raster::over(pixel, ink.map(|value| value * share))
            });
        }
    }

    pub(super) fn outer_shadow(
        &self,
        out: &mut Raster,
        rect: Rect,
        radii: EllipticalRadii,
        shadow: &gpui::BoxShadow,
        alpha: f32,
    ) {
        let shape = (rect + shadow.offset).dilate(shadow.spread_radius);
        if shape.is_empty() {
            return;
        }
        let shape_radii = box_shadow::spread_radii(radii, shadow.spread_radius.into(), rect, shape);
        // CSS Backgrounds 3 §7.1: the blur is a Gaussian with half the blur radius as its
        // standard deviation.
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let reach = px(deviation * 3.0 + 1.0);
        // The blur needs the whole shape near `out`, not only the part inside it.
        let Some(mut layer) = work(
            out,
            shape.dilate(reach).intersect(&out.bounds().dilate(reach)),
        ) else {
            return;
        };
        let ink = raster::premultiply(shadow_color(shadow)).map(|value| value * alpha);
        layer.for_each_in(shape, shape_radii, |pixel, _, share| {
            raster::mix(pixel, ink, share)
        });
        if deviation > 0.0 {
            let blurred = deviation * layer.scale;
            crate::effect_group::blur_near(&mut layer, blurred, out);
        }
        // Drawn only outside the border box.
        layer.for_each_in(rect, radii, |pixel, _, share| {
            raster::mix(pixel, [0.0; 4], share)
        });
        over_into(out, &layer, 1.0);
    }

    pub(super) fn inset_shadow(
        &self,
        out: &mut Raster,
        (padding, radii): (Rect, EllipticalRadii),
        shadow: &gpui::BoxShadow,
        alpha: f32,
    ) {
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let reach = px(deviation * 3.0 + 1.0);
        let Some(mut layer) = work(
            out,
            padding.dilate(reach).intersect(&out.bounds().dilate(reach)),
        ) else {
            return;
        };
        let ink = raster::premultiply(shadow_color(shadow)).map(|value| value * alpha);
        layer.pixels.fill(ink);
        let hole = (padding + shadow.offset).dilate(-shadow.spread_radius);
        if !hole.is_empty() {
            let hole_radii =
                box_shadow::spread_radii(radii, -f32::from(shadow.spread_radius), padding, hole);
            layer.for_each_in(hole, hole_radii, |pixel, _, share| {
                raster::mix(pixel, [0.0; 4], share)
            });
        }
        if deviation > 0.0 {
            let blurred = deviation * layer.scale;
            crate::effect_group::blur_near(&mut layer, blurred, out);
        }
        // Drawn only inside the padding box.
        let mut inside = layer.empty_like();
        clip_into(&mut inside, &layer, padding, radii);
        over_into(out, &inside, 1.0);
    }

    pub(super) fn image(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        entry: &Value,
        alpha: f32,
    ) -> Option<()> {
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let rect = self.at(frame(node));
        let (padding, radii) = inset(rect, elliptical_radii(&values, rect), edges(node.border));
        let (area, radii) = inset(padding, radii, edges(node.padding));
        if area.is_empty() {
            return Some(());
        }
        if entry.get("symbol").is_some() {
            use crate::shared::symbol_image::{Target, picture};
            // Opacity applies to the completed group, once. The glyph may overhang its em box.
            if let Some(ink) = picture(
                self.painter,
                entry,
                &values,
                area,
                1.0,
                Target::Group(out.scale),
            )
            .ok()?
            {
                image_into(out, &ink, (ink.1, EllipticalRadii::default()), alpha)?;
            }
            return Some(());
        }
        if entry.get("tag").and_then(Value::as_str) == Some("svg") {
            // Rasterized at the device size of the raster, as the GPU path does.
            let content = (
                f32::from(area.size.width) / self.painter.scale,
                f32::from(area.size.height) / self.painter.scale,
            );
            let place = (out.snapped(area), content, out.scale);
            for picture in inline_drawing::tiles(self.painter, entry, &values, place, 1.0) {
                image_into(out, &picture, (area, radii), alpha)?;
            }
            return Some(());
        }
        let picture = fitted_picture(
            self.painter,
            (node, entry),
            &values,
            (area, 1.0),
            |_| out.scale,
            |image, _| image,
        )?;
        let picture = (picture.0, out.snapped(picture.1));
        image_into(out, &picture, (area, radii), alpha)
    }

    pub(super) fn fragment(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        (index, fragment): (usize, &dui_layout::TextLineFragment),
        base: f32,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let context = self.painter.context;
        let text = line_glyphs(&fragment.text);
        if text.is_empty() {
            return Some(());
        }
        let empty = Values::new();
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let owner = context.styles.get(owner_id).unwrap_or(&empty);
        if hidden(owner) {
            return Some(());
        }
        let opacity = context
            .opacities
            .get(owner_id)
            .or_else(|| context.opacities.get(&node.id))
            .copied()
            .unwrap_or(base);
        let alpha = self.alpha(opacity, base);
        let highlight = context.highlight(node, (index, fragment));
        // Shaping and drawing the glyphs of a line costs much more than all else here.
        let apart = !line_area(node, fragment).intersects(&self.shown(out));
        if alpha <= 0.0 || apart && highlight.is_none() {
            return Some(());
        }
        let fallback = context.styles.get(&node.id).unwrap_or(&empty);
        let color = color_value(owner, "textFillColor")
            .or_else(|| color_value(owner, "color"))
            .or_else(|| color_value(fallback, "color"))
            .unwrap_or(0x000000ff);
        let highlight = context.highlight(node, (index, fragment));
        self.ink(out, node, fragment, (color, alpha, highlight), glyphs)
    }

    /// The glyphs of a line in one colour, and its selected part in the colours of that.
    fn ink(
        &self,
        out: &mut Raster,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        (color, alpha, highlight): (u32, f32, Option<Highlight<'_>>),
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let text = line_glyphs(&fragment.text);
        if text.is_empty() {
            return Some(());
        }
        // The glyphs stand where the GPU path puts them: the line keeps its place inside a
        // device pixel along it, and its baseline is on a whole device row.
        let (start, baseline) = out.device(
            f32::from(self.shift.x) + (node.x + fragment.x) as f32,
            f32::from(self.shift.y) + (node.y + fragment.baseline) as f32,
        );
        let (line, ascent) =
            glyphs.line(fragment, &text, (out.scale, (start - start.floor()) as f32))?;
        let origin = (
            start.floor() as i32 - out.left,
            glyph_baseline::row(baseline) - (ascent * out.scale).round() as i32 - out.top,
        );
        let (column, row) = (origin.0 + line.left, origin.1 + line.top);
        let ink = raster::color_pixel(color).map(|value| value * alpha);
        let tone = Tone::of_color(color);
        // The selected glyphs, between these device columns, take the `::selection` colour
        // over the highlight; the CPU draws no style of selected text beyond these two.
        let mut selected = None;
        if let Some(highlight) = &highlight {
            let found = highlight.found;
            let page = |x: f64| f32::from(self.shift.x) + (node.x + x) as f32;
            let device = |x: f64| out.device(page(x), 0.0).0.round() as i32 - out.left;
            selected = Some((
                (device(found.glyphs.0), device(found.glyphs.1)),
                highlight
                    .style
                    .and_then(|style| color_value(style, "color"))
                    .map_or((ink, tone), |color| {
                        let ink = raster::color_pixel(color).map(|value| value * alpha);
                        (ink, Tone::of_color(color))
                    }),
            ));
            if let Some(background) = highlight.background {
                let area = self.at(gpui::Bounds {
                    origin: point(
                        px((node.x + found.left) as f32),
                        px((node.y + found.top) as f32),
                    ),
                    size: gpui::size(
                        px((found.right - found.left).max(0.0) as f32),
                        px((found.bottom - found.top).max(0.0) as f32),
                    ),
                });
                let fill = raster::color_pixel(background).map(|value| value * alpha);
                fill_ring(
                    out,
                    (area, EllipticalRadii::default()),
                    None,
                    |pixel, share| raster::over(pixel, fill.map(|value| value * share)),
                );
            }
        }
        for (x, y, coverage) in line.mask.enumerate_pixels() {
            let (x, y) = (column + x as i32, row + y as i32);
            if x < 0 || y < 0 || x >= out.width || y >= out.height {
                continue;
            }
            let (ink, tone) = match selected {
                Some(((start, end), chosen)) if x >= start && x < end => chosen,
                Some(_) | None => (ink, tone),
            };
            let coverage = match self.resampled {
                true => f32::from(coverage.0[0]) / 255.0,
                false => tone.share(coverage.0[0]),
            };
            let index = (y * out.width + x) as usize;
            raster::over(&mut out.pixels[index], ink.map(|value| value * coverage));
        }
        for picture in &line.pictures {
            picture.paint(out, origin, ink[3]);
        }
        Some(())
    }
}

/// Puts an image into the rectangle beside it, cut to the rounded `area`.
pub(super) fn image_into(
    out: &mut Raster,
    (image, draw): &(Image, Rect),
    (area, radii): (Rect, EllipticalRadii),
    alpha: f32,
) -> Option<()> {
    let source = image.size(0);
    let width = u32::try_from(source.width.0).ok()?;
    let height = u32::try_from(source.height.0).ok()?;
    let bytes = image.as_bytes(0)?;
    let clip = area.intersect(draw);
    let (draw_width, draw_height) = (f32::from(draw.size.width), f32::from(draw.size.height));
    if draw_width <= 0.0 || draw_height <= 0.0 {
        return Some(());
    }
    out.for_each_in(clip, radii, |pixel, (x, y), share| {
        let u = (x - f32::from(draw.left())) / draw_width * width as f32;
        let v = (y - f32::from(draw.top())) / draw_height * height as f32;
        let texel = sample_bgra(bytes, width, height, u, v);
        raster::over(pixel, texel.map(|value| value * alpha * share));
    });
    Some(())
}

/// Paints every pixel of the rounded `outer` area outside the rounded `inner` one with
/// its share of the ring, antialiased as Chrome draws a rounded ring.
pub(in crate::shared) fn fill_ring(
    raster: &mut Raster,
    (outer, radii): (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    mut paint: impl FnMut(&mut Pixel, f32),
) {
    let outer = raster.shape(outer, radii);
    let inner = inner.map(|(inner, radii)| raster.shape(inner, radii));
    let [left, top, right, bottom] = outer.touched();
    for row in top.max(raster.top)..bottom.min(raster.top + raster.height) {
        for column in left.max(raster.left)..right.min(raster.left + raster.width) {
            let hole = inner
                .as_ref()
                .map_or(0.0, |inner| inner.share(raster, column, row));
            if hole >= 1.0 {
                continue;
            }
            let share = (outer.share(raster, column, row) - hole).max(0.0) as f32;
            if share > 0.0 {
                let index = (row - raster.top) * raster.width + column - raster.left;
                paint(&mut raster.pixels[index as usize], share);
            }
        }
    }
}

/// Bilinear sample of straight BGRA bytes at `(x, y)` in image pixels, premultiplied.
pub(super) fn sample_bgra(bytes: &[u8], width: u32, height: u32, x: f32, y: f32) -> Pixel {
    let (w, h) = (width as i32, height as i32);
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let texel = |column: i32, row: i32| -> Pixel {
        let (column, row) = (column.clamp(0, w - 1), row.clamp(0, h - 1));
        let index = ((row * w + column) * 4) as usize;
        match bytes.get(index..index + 4) {
            Some(&[blue, green, red, alpha]) => {
                raster::premultiply([red, green, blue, alpha].map(|byte| f32::from(byte) / 255.0))
            }
            _ => [0.0; 4],
        }
    };
    let (x0, y0) = (x0 as i32, y0 as i32);
    let mix = |a: Pixel, b: Pixel, t: f32| -> Pixel {
        [0, 1, 2, 3].map(|channel| a[channel] + (b[channel] - a[channel]) * t)
    };
    mix(
        mix(texel(x0, y0), texel(x0 + 1, y0), fx),
        mix(texel(x0, y0 + 1), texel(x0 + 1, y0 + 1), fx),
        fy,
    )
}

fn shadow_color(shadow: &gpui::BoxShadow) -> Pixel {
    let rgba = shadow.color.to_rgb();
    [rgba.r, rgba.g, rgba.b, rgba.a]
}

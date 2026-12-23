//! The CPU drawing of a group's box steps: shadows, backgrounds, borders, outlines, text
//! decorations, images and glyph runs, at dui-layout geometry.

use super::{
    super::{box_extras, box_shadow, clip_coverage, light_shadow},
    Drawer, Glyphs,
    blending::{clip_into, over_into, sub_raster, work},
    plan::own,
};
use crate::{
    effects, raster,
    raster::{Pixel, Raster},
    shared::{
        border_sides::{border_sides, outline},
        decorated_box::decorated_box,
        image_paint::fitted_rect,
        painter::hidden,
        radii::{EllipticalRadii, elliptical_radii, inset},
        style_values::{Rect, Values, color_value, edges, frame, keyword},
        text_runs::line_glyphs,
    },
};
use dui_layout::BoxNode;
use gpui::{Pixels, point, px};
use serde_json::Value;

impl Drawer<'_, '_> {
    /// The shadows, background and border of a box.
    pub(super) fn decoration(&self, out: &mut Raster, node: &BoxNode, alpha: f32) -> Option<()> {
        let node = &*decorated_box(node);
        let values = self.painter.values(node);
        if hidden(&values) {
            return Some(());
        }
        let empty = Values::new();
        let raw = own(self.painter, node).unwrap_or(&empty);
        let rect = self.at(frame(node));
        let radii = elliptical_radii(&values, rect);
        let shadows = box_shadow::layers(&values, self.painter.css_pixel(&node.id), 1.0);
        let outline = light_shadow::Outline::Rounded(frame(node), radii);
        let scene = self.painter.scene(&node.id, 1.0);
        light_shadow::draw_into(out, &values, (&outline, self.shift), (scene, alpha))?;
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
        layer.for_each_in(shape, shape_radii, |pixel, _, _| *pixel = ink);
        if deviation > 0.0 {
            let scale = layer.scale;
            crate::effect_group::apply(
                &mut layer,
                &[crate::color_filter::Step::Blur(deviation)],
                scale,
                0,
            );
        }
        // Drawn only outside the border box.
        layer.for_each_in(rect, radii, |pixel, _, _| *pixel = [0.0; 4]);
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
            layer.for_each_in(hole, hole_radii, |pixel, _, _| *pixel = [0.0; 4]);
        }
        if deviation > 0.0 {
            let scale = layer.scale;
            crate::effect_group::apply(
                &mut layer,
                &[crate::color_filter::Step::Blur(deviation)],
                scale,
                0,
            );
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
        let context = self.painter.context;
        let env = self.painter.env;
        let (image, draw) = if entry.get("tag").and_then(Value::as_str) == Some("svg") {
            // Rasterized at the device size of the raster, as the GPU path does.
            let side = |length: Pixels| raster::svg_side(f32::from(length), out.scale);
            let image = context.svg(
                entry,
                env,
                (
                    side(area.size.width),
                    side(area.size.height),
                    out.scale * self.painter.scale,
                ),
                (f32::from(area.size.width), f32::from(area.size.height)),
                (
                    color_value(&values, "color"),
                    keyword(&values, "fontFamily")
                        .map(crate::shared::font_families::svg_font_family),
                ),
                1.0,
            )?;
            (image, area)
        } else {
            let adjust = super::super::image_content::adjust(&values);
            let image = context.adjusted_image(entry, env, 1.0, adjust)?;
            let pixels = image.size(0);
            let draw = fitted_rect(
                area,
                (pixels.width.0 as f32, pixels.height.0 as f32),
                &values,
                env,
                self.painter.scale,
            )?;
            (image, draw)
        };
        let source = image.size(0);
        let (Ok(width), Ok(height)) = (
            u32::try_from(source.width.0),
            u32::try_from(source.height.0),
        ) else {
            return None;
        };
        let bytes = image.as_bytes(0)?;
        let clip = area.intersect(&draw);
        let (draw_width, draw_height) = (f32::from(draw.size.width), f32::from(draw.size.height));
        if draw_width <= 0.0 || draw_height <= 0.0 {
            return Some(());
        }
        out.for_each_in(clip, radii, |pixel, x, y| {
            let u = (x - f32::from(draw.left())) / draw_width * width as f32;
            let v = (y - f32::from(draw.top())) / draw_height * height as f32;
            let texel = sample_bgra(bytes, width, height, u, v);
            raster::over(pixel, texel.map(|value| value * alpha));
        });
        Some(())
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
        if alpha <= 0.0 {
            return Some(());
        }
        let fallback = context.styles.get(&node.id).unwrap_or(&empty);
        let color = color_value(owner, "textFillColor")
            .or_else(|| color_value(owner, "color"))
            .or_else(|| color_value(fallback, "color"))
            .unwrap_or(0x000000ff);
        // The glyphs stand where the GPU path puts them: the line keeps its place inside a
        // device pixel along it, and its baseline is on a whole device row.
        let start = (f32::from(self.shift.x) + (node.x + fragment.x) as f32) * out.scale;
        let (mask, left, top, ascent) =
            glyphs.coverage(fragment, &text, (out.scale, start - start.floor()))?;
        let baseline = (f32::from(self.shift.y) + (node.y + fragment.baseline) as f32) * out.scale;
        let column = start.floor() as i32 + left - out.left;
        let row =
            round_half_toward_zero(baseline) - (ascent * out.scale).round() as i32 + top - out.top;
        let ink = raster::color_pixel(color).map(|value| value * alpha);
        let highlight = context.highlight(node, (index, fragment));
        // The selected glyphs, between these device columns, take the `::selection` colour
        // over the highlight; the CPU draws no style of selected text beyond these two.
        let mut selected = None;
        if let Some(highlight) = &highlight {
            let found = highlight.found;
            let page = |x: f64| f32::from(self.shift.x) + (node.x + x) as f32;
            let device = |x: f64| (page(x) * out.scale).round() as i32 - out.left;
            selected = Some((
                (device(found.glyphs.0), device(found.glyphs.1)),
                highlight
                    .style
                    .and_then(|style| color_value(style, "color"))
                    .map_or(ink, |color| {
                        raster::color_pixel(color).map(|value| value * alpha)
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
        for (x, y, coverage) in mask.enumerate_pixels() {
            let (x, y) = (column + x as i32, row + y as i32);
            if x < 0 || y < 0 || x >= out.width || y >= out.height {
                continue;
            }
            let ink = match selected {
                Some(((start, end), chosen)) if x >= start && x < end => chosen,
                Some(_) | None => ink,
            };
            let coverage = f32::from(coverage.0[0]) / 255.0;
            let index = (y * out.width + x) as usize;
            raster::over(&mut out.pixels[index], ink.map(|value| value * coverage));
        }
        Some(())
    }
}

/// Paints every pixel of the rounded `outer` area outside the rounded `inner` one with
/// its share of the ring, antialiased as Chrome draws a rounded ring.
pub(super) fn fill_ring(
    raster: &mut Raster,
    (outer, radii): (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    mut paint: impl FnMut(&mut Pixel, f32),
) {
    let side = 1.0 / f64::from(raster.scale);
    let share = |column: i32, row: i32| {
        let at = (f64::from(column) * side, f64::from(row) * side);
        let outside = clip_coverage::rounded_share((outer, radii), at, side);
        let hole = inner.map_or(0.0, |inner| clip_coverage::rounded_share(inner, at, side));
        (outside - hole).max(0.0) as f32
    };
    let rows = device_span(outer.top(), outer.bottom(), raster.scale);
    for device_row in rows.0.max(raster.top)..rows.1.min(raster.top + raster.height) {
        let (start, end) = crate::shared::clips::clip_row(outer, radii, device_row, raster.scale);
        let (hole_start, hole_end) = inner.map_or((0, 0), |(inner, inner_radii)| {
            crate::shared::clips::clip_row(inner, inner_radii, device_row, raster.scale)
        });
        let columns = device_span(outer.left(), outer.right(), raster.scale);
        let row = device_row - raster.top;
        for device_column in columns.0.max(raster.left)..columns.1.min(raster.left + raster.width) {
            // Pixels a step away from every edge are wholly in the ring or the hole.
            let near = |edge: i32| (device_column - edge).abs() <= 1;
            let settled = !(near(start) || near(end - 1) || near(hole_start) || near(hole_end - 1))
                && device_row > rows.0
                && device_row + 1 < rows.1;
            let share = if settled {
                let ring = device_column >= start && device_column < end;
                let hole = device_column >= hole_start && device_column < hole_end;
                f32::from(u8::from(ring && !hole))
            } else {
                share(device_column, device_row)
            };
            if share > 0.0 {
                let index = (row * raster.width + device_column - raster.left) as usize;
                paint(&mut raster.pixels[index], share);
            }
        }
    }
}

/// The device pixels `[first, end)` that the span from `start` to `end` touches.
fn device_span(start: Pixels, end: Pixels, scale: f32) -> (i32, i32) {
    (
        (f32::from(start) * scale).floor() as i32,
        (f32::from(end) * scale).ceil() as i32,
    )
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

/// `value` rounded to a whole number, halves toward zero, as GPUI places a glyph's baseline.
fn round_half_toward_zero(value: f32) -> i32 {
    (value.abs() - 0.5).ceil().copysign(value) as i32
}

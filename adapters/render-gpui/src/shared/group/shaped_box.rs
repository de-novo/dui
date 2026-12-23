//! The CPU drawing of a box that is not a rounded rectangle: its shadows, background and
//! border follow the outline of a `boxShape` or of an edge cutout
//! ([`crate::shared::box_shape`]).

use super::{
    super::{
        blur_style::BlurStyle,
        box_shadow,
        box_shape::{self, Shapes},
        clip_coverage, light_shadow,
    },
    Drawer,
    blending::{over_into, sub_raster, work},
};
use crate::{
    effects, raster,
    raster::{Pixel, Raster},
    shared::{
        border_sides::border_sides,
        clip_path::Area,
        style_values::{Values, edges},
    },
};
use dui_layout::BoxNode;
use gpui::{Hsla, px};

fn ink(color: Hsla, alpha: f32) -> Pixel {
    let color = color.to_rgb();
    raster::premultiply([color.r, color.g, color.b, color.a]).map(|value| value * alpha)
}

impl Drawer<'_, '_> {
    /// The shadows, background and border of a box along `shapes`.
    pub(super) fn shaped_decoration(
        &self,
        out: &mut Raster,
        (node, shapes): (&BoxNode, &Shapes),
        (values, raw): (&Values, &Values),
        alpha: f32,
    ) -> Option<()> {
        if let Some(outline) = shapes.outline()
            && !super::own_shadow::behind(self.painter, node)
        {
            let scene = self.painter.scene(&node.id, 1.0);
            light_shadow::draw_into(out, values, (&outline, self.shift), (scene, alpha))?;
        }
        let blur = BlurStyle::of(values);
        let shadows = box_shadow::layers(values, self.painter.css_pixel(&node.id), 1.0);
        for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
            if blur == BlurStyle::Normal {
                self.shaped_shadow(out, shapes, shadow, alpha);
            }
        }
        let fill = self.at(shapes.fill.bounds());
        if let Some(mut background) = sub_raster(out, fill) {
            let rect = self.at(crate::shared::style_values::frame(node));
            self.in_model(&mut background, rect, |raster, rect| {
                effects::background(raster, rect, raw, self.painter.env)
            })?;
            self.keep(&mut background, &shapes.fill, None);
            over_into(out, &background, alpha);
        }
        for shadow in shadows.iter().filter(|shadow| shadow.inset) {
            if box_shadow::is_band(shadow) {
                let hole = box_shape::inside_band(&shapes.inner, shadow.spread_radius);
                if let Some(mut band) = sub_raster(out, self.at(shapes.inner.bounds())) {
                    band.pixels.fill(ink(shadow.color, alpha));
                    self.keep(&mut band, &shapes.inner, Some(&hole));
                    over_into(out, &band, 1.0);
                }
            } else if let Area::Rounded(rect, radii) = &shapes.inner {
                self.inset_shadow(out, (self.at(*rect), *radii), shadow, alpha);
            }
        }
        let stroke = border_sides(values, edges(node.border))[0];
        if stroke.width > px(0.0)
            && let Some(mut border) = sub_raster(out, self.at(shapes.outer.bounds()))
        {
            border
                .pixels
                .fill(raster::color_pixel(stroke.color).map(|value| value * alpha));
            self.keep(&mut border, &shapes.outer, Some(&shapes.inner));
            over_into(out, &border, 1.0);
        }
        Some(())
    }

    /// An outer shadow of the box: its outline moved and grown, blurred, and painted only
    /// outside it.
    fn shaped_shadow(
        &self,
        out: &mut Raster,
        shapes: &Shapes,
        shadow: &gpui::BoxShadow,
        alpha: f32,
    ) {
        let cast = shapes.cast(shadow);
        let deviation = f32::from(shadow.blur_radius) / 2.0;
        let reach = px(deviation * 3.0 + 1.0);
        let near = out.bounds().dilate(reach);
        let area = self.at(cast.bounds()).dilate(reach).intersect(&near);
        let Some(mut layer) = work(out, area) else {
            return;
        };
        layer.pixels.fill(ink(shadow.color, alpha));
        self.keep(&mut layer, &cast, None);
        if deviation > 0.0 {
            let blurred = deviation * layer.scale;
            crate::effect_group::blur(&mut layer, [blurred; 2]);
        }
        clip_coverage::cut(&mut layer, &shapes.outer, -self.shift);
        over_into(out, &layer, 1.0);
    }

    /// Keeps the part of `raster` inside `area` and outside `hole`.
    pub(super) fn keep(&self, raster: &mut Raster, area: &Area, hole: Option<&Area>) {
        clip_coverage::ring(raster, area, hole, -self.shift);
    }
}

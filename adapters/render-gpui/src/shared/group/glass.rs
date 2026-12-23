//! Glass (`surfaceMaterial` `glass` and `glass-clear`): what is behind the box, blurred and
//! bent at its edge, under a see-through color, with a light along the edge and a shadow.
//!
//! The numbers are those of the layers macOS 26.5 makes for SwiftUI's `glassEffect`, and the
//! pixels of a window confirm them. Most depend on the shorter side of the surface:
//!
//! - A point `d` inside the edge shows the point `amount * (1 - √(1 - (1 - d / height)²))`
//!   farther in, as a quarter circle would bend it.
//! - The colors, and the wide blur of what is around large glass, follow [`glass_color`].
//! - Within a point of the edge the light shares `√(1 - d)` times the cosine of the angle
//!   between the edge and the diagonal from the top left to the bottom right corner.
//! - The shadow is black, 8 points down and 16 soft.
//! - A tint takes its lightness from the glass under it (see [`tint`]).
//!
//! In a window that is not active glass keeps only its blur and its color. One thing is left
//! out: over a dark background macOS can turn glass of up to 64 points in a light window into
//! dark glass, with the labels on it. When it does depends on what was there before.
//!
//! [`glass_color`]: super::glass_color

use super::{
    Drawer, Raster, Rect, Values,
    blending::{over_into, sub_raster, work},
    glass_color::{Bleed, Face, Levels, highlight, luminance, tint},
    glass_shapes::{Joined, outlines},
    plan::own,
};
use crate::{
    effect_group,
    gradient::to_display_p3,
    raster::{Pixel, over, premultiply},
    shared::{
        painter::SharedPainter,
        style_values::{color_value, keyword},
    },
};
use dui_layout::BoxNode;
use gpui::{Pixels, Point, point, px};

/// The glass of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Glass {
    clear: bool,
    active: bool,
    /// Red, green, blue and alpha from 0 to 1.
    tint: Option<[f32; 4]>,
}

/// How a surface with this shorter side looks, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    face: Face,
    bleed: Option<Bleed>,
    /// The standard deviation of the blur.
    blur: f32,
    /// How far in the edge shows, and how deep the bend goes.
    amount: f32,
    height: f32,
    /// The opacity of the shadow.
    shadow: f32,
    /// Whether the edge is lit.
    lit: bool,
}

const SHADOW_DROP: f32 = 8.0;
const SHADOW_SOFTNESS: f32 = 16.0;
/// The most pixels the deviation of a blur takes.
const FINEST: f32 = 12.0;

impl Glass {
    pub(super) fn of(values: &Values) -> Option<Self> {
        let clear = match keyword(values, "surfaceMaterial")? {
            "glass" => false,
            "glass-clear" => true,
            _ => return None,
        };
        Some(Self {
            clear,
            // A card shows an active window.
            active: keyword(values, "materialActivity") != Some("inactive"),
            tint: color_value(values, "surfaceMaterialTint")
                .map(|color| color.to_be_bytes().map(|part| f32::from(part) / 255.0)),
        })
    }

    /// How far beside itself a surface with this shorter side sees, in points.
    pub(super) fn sees(self, short: f32) -> f32 {
        let look = self.look(short, false);
        look.bleed
            .map_or(3.0 * look.blur, |bleed| bleed.amount + bleed.reach())
    }

    fn face(self, short: f32, dark: bool) -> Face {
        // Surfaces up to 64 points are more opaque.
        let small = short <= 64.0;
        let (white, black, fill, opacity) = match (self.clear, self.active, dark, small) {
            (true, true, _, _) => (1.15, 0.075, 1.0, 0.0),
            (true, false, false, _) => (0.95, 0.2, 1.0, 0.1),
            (true, false, true, _) => (0.8, 0.05, 1.0, 0.05),
            (false, true, false, true) => (1.03, 0.85, 1.0, 0.25),
            (false, true, false, false) => (1.03, 0.5, 1.0, 0.4),
            (false, true, true, true) => (0.45, 0.1, 0.0, 0.25),
            (false, true, true, false) => (0.6, 0.2, 0.0, 0.4),
            (false, false, false, true) => (0.97, 0.8, 1.0, 0.25),
            (false, false, false, false) => (0.95, 0.5, 1.0, 0.35),
            (false, false, true, true) => (0.5, 0.1, 0.0, 0.25),
            (false, false, true, false) => (0.6, 0.2, 0.0, 0.35),
        };
        Face {
            levels: Levels {
                white,
                black,
                saturation: if self.clear && self.active { 1.06 } else { 1.0 },
            },
            fill,
            opacity,
            hold: if self.active { 0.97 } else { 1.0 },
        }
    }

    fn look(self, short: f32, dark: bool) -> Look {
        // Blurs grow from a side of 48 to one of 160 points.
        let grown = short.clamp(48.0, 160.0) - 48.0;
        let (amount, height) = if self.clear {
            (short, 0.36 * short)
        } else {
            (0.8 * short, 0.25 * short)
        };
        let shadow = match (self.active && !self.clear, dark, short <= 64.0) {
            (false, _, _) => 0.0,
            (true, false, true) => 0.069,
            (true, false, false) => 0.103,
            (true, true, _) => {
                let left = 1.0 - ((short - 64.0) / 96.0).clamp(0.0, 1.0);
                0.034 + 0.121 * (1.0 - left * left)
            }
        };
        Look {
            face: self.face(short, dark),
            bleed: Bleed::of(short, dark).filter(|_| self.active && !self.clear),
            blur: match (self.clear, self.active) {
                (true, true) => 1.0,
                (true, false) => 5.0 + grown * 5.0 / 72.0,
                (false, true) => 4.0 / 3.0 + grown / 42.0,
                (false, false) => 2.0 + grown / 56.0,
            },
            amount: amount.min(60.0),
            height: height.min(20.0),
            shadow,
            lit: self.active,
        }
    }
}

/// Whether the box shows glass.
pub(in crate::shared) fn is_drawn(values: &Values) -> bool {
    Glass::of(values).is_some()
}

/// The color of `source` at a painted point, mixed from the four pixels around it.
fn sampled(source: &Raster, (x, y): (f32, f32)) -> [f32; 3] {
    let (x, y) = source.device(x, y);
    let (column, row) = (
        (x - f64::from(source.left) - 0.5) as f32,
        (y - f64::from(source.top) - 0.5) as f32,
    );
    let (left, top) = (column.floor(), row.floor());
    let (across, down) = (column - left, row - top);
    let mut mixed = Pixel::default();
    for (dx, dy, share) in [
        (0, 0, (1.0 - across) * (1.0 - down)),
        (1, 0, across * (1.0 - down)),
        (0, 1, (1.0 - across) * down),
        (1, 1, across * down),
    ] {
        let column = (left as i32 + dx).clamp(0, source.width - 1);
        let row = (top as i32 + dy).clamp(0, source.height - 1);
        let pixel = source.pixels[(row * source.width + column) as usize];
        for (sum, value) in mixed.iter_mut().zip(pixel) {
            *sum += value * share;
        }
    }
    let [red, green, blue, alpha] = mixed;
    [red, green, blue].map(|part| if alpha > 0.0 { part / alpha } else { 0.0 })
}

/// How far in a point `depth` inside the edge shows, or how far out for the bleed.
fn bent(depth: f32, height: f32, amount: f32) -> f32 {
    let near = (1.0 - depth / height).clamp(0.0, 1.0);
    amount * (1.0 - (1.0 - near * near).sqrt())
}

/// `out` over `area` in Display P3, blurred by `deviation`. A wide blur is worked out on larger
/// pixels.
fn blurred(out: &Raster, area: Rect, deviation: f32) -> Option<Raster> {
    let scale = out.scale.min(FINEST / deviation.max(f32::EPSILON));
    let mut source = if scale < out.scale {
        gathered(out, area, scale)?
    } else {
        let mut source = sub_raster(out, area)?;
        over_into(&mut source, out, 1.0);
        source
    };
    for pixel in &mut source.pixels {
        let [red, green, blue, alpha] = *pixel;
        if alpha > 0.0 {
            let [red, green, blue] = to_display_p3([red, green, blue].map(|part| part / alpha));
            *pixel = premultiply([red, green, blue, alpha]);
        }
    }
    effect_group::blur(&mut source, [deviation * scale; 2]);
    Some(source)
}

/// The mean of the pixels of `out` in each larger pixel; those beyond it repeat its edge.
fn gathered(out: &Raster, area: Rect, scale: f32) -> Option<Raster> {
    let mut source = Raster::new(area, scale)?;
    let mut counts = vec![0.0_f32; source.pixels.len()];
    for row in 0..out.height {
        for column in 0..out.width {
            let (x, y) = out.centre(column, row);
            let Some(index) = source.pixel_at(x, y) else {
                continue;
            };
            counts[index] += 1.0;
            let pixel = out.pixels[(row * out.width + column) as usize];
            for (sum, part) in source.pixels[index].iter_mut().zip(pixel) {
                *sum += part;
            }
        }
    }
    for (pixel, count) in source.pixels.iter_mut().zip(&counts) {
        *pixel = pixel.map(|part| part / count.max(1.0));
    }
    let bounds = out.bounds();
    let inset = 0.5 / out.scale;
    let within = |value: f32, from: Pixels, to: Pixels| {
        let (from, to) = (f32::from(from) + inset, f32::from(to) - inset);
        value.clamp(from, to.max(from))
    };
    for index in (0..counts.len()).filter(|index| counts[*index] == 0.0) {
        let (row, column) = (index as i32 / source.width, index as i32 % source.width);
        let (x, y) = source.centre(column, row);
        let edge = (
            within(x, bounds.left(), bounds.right()),
            within(y, bounds.top(), bounds.bottom()),
        );
        if let Some(edge) = source.pixel_at(edge.0, edge.1) {
            source.pixels[index] = source.pixels[edge];
        }
    }
    Some(source)
}

/// A surface on a raster.
pub(super) struct Surface<'a> {
    pub(super) glass: Glass,
    pub(super) outline: &'a Joined,
    /// Moves layout geometry onto the raster.
    pub(super) shift: Point<Pixels>,
    /// The painted pixels in a point.
    pub(super) unit: f32,
    pub(super) dark: bool,
}

/// What a surface shows: what is behind it, and the wide blur of what is around it.
struct Sources {
    behind: Raster,
    around: Option<(Bleed, Raster)>,
}

/// The area a surface paints into.
pub(super) fn reach(glass: Glass, outline: &Joined, unit: f32) -> Rect {
    let bounds = outline.bounds();
    if !glass.active || glass.clear {
        return bounds;
    }
    let shadow = bounds + point(px(0.0), px(SHADOW_DROP * unit));
    bounds.union(&shadow.dilate(px(3.0 * SHADOW_SOFTNESS * unit)))
}

impl Surface<'_> {
    /// The distance to the outline in points, negative inside, and the direction out of it.
    fn distance(&self, (x, y): (f32, f32)) -> (f32, [f32; 2]) {
        let shift = self.shift;
        let (distance, out) = self
            .outline
            .distance((x - f32::from(shift.x), y - f32::from(shift.y)));
        (distance / self.unit, out)
    }

    /// The share of a pixel of `raster` the surface covers.
    fn cover(&self, distance: f32, raster: &Raster) -> f32 {
        (0.5 - distance * raster.scale * self.unit).clamp(0.0, 1.0)
    }

    /// The shadow, whole, also where the surface covers it.
    fn shadow(&self, layer: &Raster) -> Option<Raster> {
        let area = reach(self.glass, self.outline, self.unit) + self.shift;
        let mut shadow = work(layer, area)?;
        for row in 0..shadow.height {
            for column in 0..shadow.width {
                let (x, y) = shadow.centre(column, row);
                let (distance, _) = self.distance((x, y - SHADOW_DROP * self.unit));
                let alpha = self.cover(distance, &shadow);
                shadow.pixels[(row * shadow.width + column) as usize][3] = alpha;
            }
        }
        let deviation = SHADOW_SOFTNESS * self.unit * shadow.scale;
        effect_group::blur(&mut shadow, [deviation; 2]);
        Some(shadow)
    }

    /// The color of the glass at a point `depth` points inside its edge.
    fn color(
        &self,
        look: &Look,
        sources: &Sources,
        at: (f32, f32),
        depth: f32,
        out: [f32; 2],
    ) -> [f32; 3] {
        let beside = |by: f32| {
            let by = by * self.unit;
            (at.0 + out[0] * by, at.1 + out[1] * by)
        };
        let inward = bent(depth, look.height, look.amount);
        let around = sources.around.as_ref().map(|(bleed, source)| {
            let outward = bent(depth, bleed.amount, bleed.amount);
            (*bleed, sampled(source, beside(outward)))
        });
        let behind = sampled(&sources.behind, beside(-inward));
        let mut color = look.face.over(behind, around, depth);
        if let Some([red, green, blue, alpha]) = self.glass.tint.filter(|_| self.glass.active) {
            let tinted = tint([red, green, blue], luminance(color), self.dark);
            for (part, tinted) in color.iter_mut().zip(tinted) {
                *part += (tinted - *part) * alpha;
            }
        }
        if look.lit && depth < 1.0 {
            let along = (out[0] + out[1]).abs() * std::f32::consts::FRAC_1_SQRT_2;
            let share = along * (1.0 - depth).sqrt();
            let lit = highlight(color, self.dark);
            for (part, light) in color.iter_mut().zip(lit) {
                *part += (light - *part) * share;
            }
        }
        color
    }

    /// Draws the surface into `layer`, over what `out` holds.
    pub(super) fn draw(&self, layer: &mut Raster, out: &Raster) {
        let bounds = self.outline.bounds();
        let short = f32::from(bounds.size.width.min(bounds.size.height)) / self.unit;
        let look = self.glass.look(short, self.dark);
        let blur = look.blur * self.unit;
        let area = bounds + self.shift;
        let Some(behind) = blurred(out, area.dilate(px(3.0 * blur)), blur) else {
            return;
        };
        let around = look.bleed.and_then(|bleed| {
            let wide = (bleed.amount + bleed.reach()) * self.unit;
            let source = blurred(out, area.dilate(px(wide)), bleed.blur * self.unit)?;
            Some((bleed, source))
        });
        let sources = Sources { behind, around };
        let shadow = (look.shadow > 0.0).then(|| self.shadow(layer)).flatten();
        for row in 0..layer.height {
            for column in 0..layer.width {
                let at = layer.centre(column, row);
                let (distance, outward) = self.distance(at);
                let cover = self.cover(distance, layer);
                let mut pixel = Pixel::default();
                if cover < 1.0
                    && let Some(shadow) = &shadow
                    && let Some(index) = shadow.pixel_at(at.0, at.1)
                {
                    pixel[3] = shadow.pixels[index][3] * look.shadow * (1.0 - cover);
                }
                if cover > 0.0 {
                    let [red, green, blue] =
                        self.color(&look, &sources, at, (-distance).max(0.0), outward);
                    let glass = premultiply([red, green, blue, cover]);
                    for (sum, part) in pixel.iter_mut().zip(glass) {
                        *sum += part;
                    }
                }
                over(
                    &mut layer.pixels[(row * layer.width + column) as usize],
                    pixel,
                );
            }
        }
    }
}

impl Drawer<'_, '_> {
    /// Draws the glass of `node` into its layer, unless the box it is joined to draws it.
    pub(super) fn glass(&self, layer: &mut Raster, out: &Raster, node: &BoxNode, glass: Glass) {
        if let Some(outline) = self.painter.groups.glass.borrow().get(&node.id) {
            let surface = Surface {
                glass,
                outline,
                shift: self.shift,
                unit: self.painter.css_pixel(&node.id),
                dark: self.painter.dark(&node.id),
            };
            surface.draw(layer, out);
        }
    }
}

impl SharedPainter<'_> {
    /// Notes the outlines of the glass in the tree of `root`.
    pub(in crate::shared) fn find_glass(&self, root: &BoxNode) {
        *self.groups.glass.borrow_mut() = outlines(self, root);
    }

    /// The area the glass of a box paints into.
    pub(super) fn glass_area(&self, node: &BoxNode) -> Option<Rect> {
        let glass = Glass::of(own(self, node)?)?;
        let outlines = self.groups.glass.borrow();
        let outline = outlines.get(&node.id)?;
        Some(reach(glass, outline, self.css_pixel(&node.id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGULAR: Glass = Glass {
        clear: false,
        active: true,
        tint: None,
    };

    fn levels(color: [f32; 3]) -> [i32; 3] {
        color.map(|part| (part * 255.0).round() as i32)
    }

    fn close(got: [f32; 3], wanted: [i32; 3], by: i32) {
        let near = levels(got)
            .iter()
            .zip(wanted)
            .all(|(got, wanted)| (got - wanted).abs() <= by);
        assert!(near, "{:?} is not {wanted:?}", levels(got));
    }

    /// The middle of glass over one color, in windows of macOS 26.5.
    #[test]
    fn glass_has_the_colors_of_macos() {
        const HOST: &str = include_str!("../../../../../fixtures/native-glass/colors.json");
        let host: serde_json::Value = serde_json::from_str(HOST).expect("fixture");
        let parts = |value: &serde_json::Value| -> [i32; 3] {
            std::array::from_fn(|at| value[at].as_i64().expect("a level") as i32)
        };
        let rows = host["colors"].as_array().expect("colors");
        assert!(rows.len() > 150);
        for row in rows {
            let glass = Glass {
                clear: row["clear"] == true,
                active: row["active"] == true,
                tint: None,
            };
            let short = row["side"].as_f64().expect("a side") as f32;
            let look = glass.look(short, row["dark"] == true);
            let behind = to_display_p3(parts(&row["behind"]).map(|part| part as f32 / 255.0));
            let around = look.bleed.map(|bleed| (bleed, behind));
            close(
                look.face.over(behind, around, 20.0),
                parts(&row["shown"]),
                3,
            );
        }
    }

    #[test]
    fn a_tint_follows_the_glass_under_it() {
        let red = [1.0, 0.0, 0.0];
        let orange = [0.8, 0.4, 0.2];
        close(tint(red, 235.0 / 255.0, false), [247, 0, 0], 1);
        close(tint(orange, 235.0 / 255.0, false), [198, 98, 48], 1);
        close(tint(red, 0.594, false), [214, 0, 0], 1);
        close(tint(orange, 0.594, false), [170, 81, 37], 1);
        close(tint(red, 0.594, true), [251, 23, 23], 2);
        close(tint(orange, 0.594, true), [205, 114, 69], 2);
        close(tint([0.5; 3], 0.594, true), [133, 133, 133], 2);
    }

    #[test]
    fn blurs_and_bends_grow_with_the_shorter_side() {
        let small = REGULAR.look(40.0, false);
        assert_eq!((small.amount, small.height), (32.0, 10.0));
        let large = REGULAR.look(100.0, false);
        assert_eq!((large.amount, large.height), (60.0, 20.0));
        assert!((large.blur - 2.571).abs() < 0.01);
        assert!((REGULAR.look(400.0, false).blur - 4.0).abs() < 1e-5);
    }
}

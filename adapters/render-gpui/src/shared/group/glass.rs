//! Glass (`surfaceMaterial` `glass` and `glass-clear`): what is behind the box, blurred and
//! bent at its edge, under a see-through color, with a light along the edge and a shadow.
//!
//! The numbers are those of the layers macOS 26.5 makes for SwiftUI's `glassEffect`, and the
//! pixels of a window confirm them. Most depend on the shorter side of the surface:
//!
//! - A point `d` inside the edge shows the point `amount * (1 - √(1 - (1 - d / height)²))`
//!   farther in, as a quarter circle would bend it.
//! - A channel `c` becomes `0.97 * mix(black + (white - black) * c, fill, opacity)`. The factor
//!   goes to 1 from a point to half a point inside the edge.
//! - Within a point of the edge the light shares `√(1 - d)` times the cosine of the angle
//!   between the edge and the diagonal from the top left to the bottom right corner.
//! - The shadow is black, 8 points down and 16 soft.
//! - A tint takes its lightness from the glass under it (see [`tint`]).
//!
//! In a window that is not active glass keeps only its blur and its color. Two faint layers are
//! left out: near the edge of large glass macOS adds up to half of a wide blur of what is
//! around it, and it measures the brightness behind a real window.

use super::{
    Drawer, Raster, Rect, Values,
    blending::{over_into, sub_raster, work},
    glass_shapes::{Joined, outlines},
    plan::own,
};
use crate::{
    effect_group,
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

/// The color glass makes of what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    saturation: f32,
    /// What white and black become.
    white: f32,
    black: f32,
    /// The grey over it, and its opacity.
    fill: f32,
    opacity: f32,
    /// The brightness white is held at. The hold lets go within a point of the edge.
    hold: f32,
}

/// How a surface with this shorter side looks, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    face: Face,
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
/// The most opaque shadow of dark glass was measured at a shorter side of 120.
const LARGEST_DARK_SHADOW: f32 = 0.1335;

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

    /// How far beside itself a surface sees, in points: the reach of its widest blur.
    pub(super) fn sees(self) -> f32 {
        3.0 * self.look(160.0, false).blur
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
            saturation: if self.clear && self.active { 1.06 } else { 1.0 },
            white,
            black,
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
            (true, false, true) => 0.08,
            (true, false, false) => 0.11,
            (true, true, true) => 0.04,
            (true, true, false) => (0.04 + (short - 64.0) * 0.0018).min(LARGEST_DARK_SHADOW),
        };
        Look {
            face: self.face(short, dark),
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

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

impl Face {
    /// What it makes of a color `depth` points inside the edge.
    fn over(self, color: [f32; 3], depth: f32) -> [f32; 3] {
        let hold = 1.0 + (self.hold - 1.0) * (2.0 * depth - 1.0).clamp(0.0, 1.0);
        let grey = luminance(color);
        color.map(|part| {
            let vivid = grey + self.saturation * (part - grey);
            let part = self.black + (self.white - self.black) * vivid;
            let mixed = part + (self.fill - part) * self.opacity;
            (mixed * hold).clamp(0.0, 1.0)
        })
    }
}

/// `color` with its lightness and saturation (HSL) times these, not held inside the range of
/// the screen before the channels are.
fn shaded(color: [f32; 3], lightness: f32, saturation: f32) -> [f32; 3] {
    let most = color.into_iter().fold(f32::MIN, f32::max);
    let least = color.into_iter().fold(f32::MAX, f32::min);
    let middle = (most + least) / 2.0;
    let room = |lightness: f32| 1.0 - (2.0 * lightness - 1.0).abs();
    let share = if room(middle) > 0.0 {
        saturation * room((middle * lightness).min(1.0)) / room(middle)
    } else {
        0.0
    };
    color.map(|part| (middle * lightness + (part - middle) * share).clamp(0.0, 1.0))
}

/// The color a tint has over glass with this luminance. The tint itself stands over light glass
/// in a light window and over dark glass, of luminance 0.15, in a dark one; toward the other
/// end it gets darker or lighter. A grey only gets a little lighter with the glass.
fn tint(color: [f32; 3], glass: f32, dark: bool) -> [f32; 3] {
    const DARK_GLASS: f32 = 0.15;
    let [red, green, blue] = color;
    if red == green && green == blue {
        return color.map(|part| 0.95 * part + (0.1 - 0.05 * part) * glass);
    }
    let (from, to) = if dark {
        (color, shaded(color, 1.1417, 0.932))
    } else {
        (shaded(color, 0.6, 1.2), color)
    };
    let share = (glass - DARK_GLASS) / (1.0 - DARK_GLASS);
    [0, 1, 2].map(|at| (from[at] + (to[at] - from[at]) * share).clamp(0.0, 1.0))
}

/// What the light along the edge makes of the glass under it.
fn highlight([red, green, blue]: [f32; 3], dark: bool) -> [f32; 3] {
    let (rows, offset) = if dark {
        (
            [
                [2.6492, -1.1803, -0.1189],
                [-0.3507, 1.8199, -0.1192],
                [-0.3509, -1.1799, 2.8809],
            ],
            0.15,
        )
    } else {
        (
            [
                [1.2024, -1.0014, -0.1010],
                [-0.2976, 0.4987, -0.1011],
                [-0.2977, -1.0012, 1.3989],
            ],
            0.9,
        )
    };
    rows.map(|[r, g, b]| (r * red + g * green + b * blue + offset).clamp(0.0, 1.0))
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
        source: &Raster,
        at: (f32, f32),
        depth: f32,
        out: [f32; 2],
    ) -> [f32; 3] {
        let near = (1.0 - depth / look.height).clamp(0.0, 1.0);
        let moved = look.amount * (1.0 - (1.0 - near * near).sqrt()) * self.unit;
        let color = sampled(source, (at.0 - out[0] * moved, at.1 - out[1] * moved));
        let mut color = look.face.over(color, depth);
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
        let around = (bounds + self.shift).dilate(px(3.0 * blur));
        let Some(mut source) = sub_raster(out, around) else {
            return;
        };
        over_into(&mut source, out, 1.0);
        let deviation = blur * source.scale;
        effect_group::blur(&mut source, [deviation; 2]);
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
                        self.color(&look, &source, at, (-distance).max(0.0), outward);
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

    /// The middle of glass over an even grey, in windows of macOS 26.5.
    #[test]
    fn glass_has_the_colors_of_macos() {
        let clear = Glass {
            clear: true,
            ..REGULAR
        };
        let resting = Glass {
            active: false,
            ..REGULAR
        };
        for (glass, short, dark, behind, shown) in [
            (REGULAR, 40.0, false, 0, 220),
            (REGULAR, 40.0, false, 255, 253),
            (REGULAR, 80.0, false, 0, 174),
            (REGULAR, 80.0, false, 162, 224),
            (REGULAR, 40.0, true, 0, 19),
            (REGULAR, 40.0, true, 232, 78),
            (clear, 40.0, false, 0, 19),
            (clear, 40.0, false, 162, 188),
            (resting, 40.0, false, 0, 217),
            (resting, 80.0, true, 255, 99),
        ] {
            let face = glass.look(short, dark).face;
            close(face.over([behind as f32 / 255.0; 3], 20.0), [shown; 3], 1);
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

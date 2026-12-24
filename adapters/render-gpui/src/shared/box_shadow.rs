//! Box shadows (CSS Backgrounds 3 §7).
//!
//! An outer shadow is the border box moved by its offset and grown by its spread, painted
//! only outside the border box. An inset shadow is painted only inside the padding box,
//! above the background, around a hole that is the padding box moved by the offset and
//! shrunk by the spread. Layers are painted back to front.
//!
//! The corner radii of a shadow shape follow §7.2: growing by a spread `s` adds `s` to a
//! radius `r`, less while `r < s`, so a square corner stays square, but in full on a box
//! that is mostly corner, so a circle stays a circle; shrinking subtracts and stops at zero.
//!
//! A shadow without blur is the exact shape. A blurred shadow is drawn by GPUI's
//! rounded-rectangle shadow where that is the same shape: every corner is a quarter circle,
//! and the hole of an inset shadow has the radii GPUI gives it. Any other one, with
//! elliptical or shaped corners, is a mask blurred here.

use super::{
    blur_style::BlurStyle,
    radii::{EllipticalRadii, EllipticalRadius, corner_inset, rounded_rectangle_path, scale_radii},
    shadow_edges,
    style_values::{Rect, Values, color_value, keyword, length_px_value},
};
use crate::{RValue, raster::Raster};
use gpui::{Bounds, Corners, Hsla, Pixels, RenderImage, Window, point, px};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

mod corners;

/// Whether every layer of the box's shadow list is one the painter draws.
pub(super) fn paints(values: &Values) -> bool {
    keyword(values, "boxShadow")
        .is_some_and(|list| crate::parse_box_shadow(list, 1., 1.).1.is_empty())
}

/// The parts of a single outer shadow the model keeps as separate values.
pub(super) const PARTS: [&str; 5] = [
    "shadowX",
    "shadowY",
    "shadowBlur",
    "shadowSpread",
    "shadowColor",
];

/// Whether the box has a shadow, its elevation's included.
pub(super) fn casts(values: &Values) -> bool {
    let raised = values
        .get("elevation")
        .and_then(crate::px_length_value)
        .is_some_and(|height| height > 0.0);
    raised
        || match values.get("boxShadow") {
            Some(RValue::Keyword(list)) => list != "none",
            Some(_) => false,
            None => PARTS.iter().any(|part| values.contains_key(*part)),
        }
}

/// The shadow layers of a box, back to front: the elevation's shadows under the box's own.
pub(super) fn layers(values: &Values, scale: f32, opacity: f32) -> Vec<gpui::BoxShadow> {
    let mut layers = super::elevation::layers(values, scale, opacity);
    layers.extend(own_layers(values, scale, opacity));
    layers.retain(shows);
    layers
}

/// Whether a shadow has a color. Utility classes give every box shadows without one.
fn shows(shadow: &gpui::BoxShadow) -> bool {
    shadow.color.a > 0.0
}

/// The box's own shadow layers, back to front. Without a shadow list, the separate shadow
/// values make one outer shadow: a length left out is zero and a color left out is the
/// text color (CSS Backgrounds 3 §7.1). `values` have the painted `scale` already; the
/// list does not.
pub(super) fn own_layers(values: &Values, scale: f32, opacity: f32) -> Vec<gpui::BoxShadow> {
    if let Some(list) = keyword(values, "boxShadow") {
        let mut layers = crate::parse_box_shadow(list, scale, opacity).0;
        layers.retain(shows);
        return layers;
    }
    if values.contains_key("boxShadow") || !PARTS.iter().any(|part| values.contains_key(*part)) {
        return Vec::new();
    }
    let length = |name| px(length_px_value(values, name).unwrap_or(0.0));
    let color = color_value(values, "shadowColor")
        .or_else(|| color_value(values, "color"))
        .unwrap_or(0x000000ff);
    vec![gpui::BoxShadow {
        color: crate::hsla(color).opacity(opacity),
        offset: point(length("shadowX"), length("shadowY")),
        blur_radius: length("shadowBlur").max(px(0.0)),
        spread_radius: length("shadowSpread"),
        inset: false,
    }]
}

/// What the painter draws otherwise than Chrome. Round corners take another way there.
pub(crate) fn issue(values: &Values) -> Option<crate::RenderIssue> {
    let any = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(1e3), px(1e3)));
    if rounded(super::radii::elliptical_radii(values, any)) {
        return None;
    }
    own_layers(values, 1.0, 1.0)
        .iter()
        .find_map(shadow_edges::uneven)
}

/// The radius of a shadow corner after the shape moved its edges outward by `spread`.
/// `coverage` is the part of the box's side the corner and its mirror image take.
fn spread_radius(radius: f32, spread: f32, coverage: f32) -> f32 {
    if spread <= 0.0 {
        return (radius + spread).max(0.0);
    }
    if radius <= 0.0 {
        return 0.0;
    }
    if radius >= spread || coverage > 1.0 {
        return radius + spread;
    }
    let sharp = (1.0 - radius / spread).powi(3) * (1.0 - coverage.powi(3));
    radius + spread * (1.0 - sharp)
}

/// The radii of `shape`, which is `area` with its edges moved outward by `spread`.
pub(super) fn spread_radii(
    radii: EllipticalRadii,
    spread: f32,
    area: Rect,
    shape: Rect,
) -> EllipticalRadii {
    let (width, height) = (f32::from(area.size.width), f32::from(area.size.height));
    let corner = |r: EllipticalRadius| {
        // A notch's straight edges keep their radius when the shape grows or shrinks.
        if super::corner_shape::notch(r.curve) {
            return r;
        }
        let r = super::continuous_corner::plain(r);
        let coverage = 2.0 * (r.horizontal / width.max(1e-3)).min(r.vertical / height.max(1e-3));
        EllipticalRadius {
            horizontal: spread_radius(r.horizontal, spread, coverage),
            vertical: spread_radius(r.vertical, spread, coverage),
            ..r
        }
    };
    scale_radii(
        EllipticalRadii {
            top_left: corner(radii.top_left),
            top_right: corner(radii.top_right),
            bottom_right: corner(radii.bottom_right),
            bottom_left: corner(radii.bottom_left),
        },
        shape.size.width.into(),
        shape.size.height.into(),
    )
}

/// Per-corner `(horizontal, vertical)` radii, top-left first, for the transform path.
fn pairs(radii: EllipticalRadii) -> [(f32, f32); 4] {
    let pair = |r: EllipticalRadius| (r.horizontal, r.vertical);
    [
        pair(radii.top_left),
        pair(radii.top_right),
        pair(radii.bottom_right),
        pair(radii.bottom_left),
    ]
}

fn corners(radii: EllipticalRadii) -> [EllipticalRadius; 4] {
    [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ]
}

/// Whether any corner is not a part of an ellipse.
fn shaped(radii: EllipticalRadii) -> bool {
    corners(radii)
        .into_iter()
        .any(|r| !super::corner_shape::round(r))
}

/// Whether a corner is rounded. GPUI's blurred rounded shadow is an approximation that
/// is lighter than a Gaussian blur of the shape near its corners, and a sharp rounded
/// hole cut by device rows has no antialiased edge, so those are drawn from a CPU mask.
fn rounded(radii: EllipticalRadii) -> bool {
    corners(radii)
        .into_iter()
        .any(|r| r.horizontal > 0.0 && r.vertical > 0.0)
}

/// The radii of quarter circles, or `None` when a corner is anything else.
fn circular(radii: EllipticalRadii) -> Option<Corners<Pixels>> {
    let all = corners(radii);
    let circle = |r: &EllipticalRadius| (r.horizontal - r.vertical).abs() < 0.05;
    if shaped(radii) || !all.iter().all(circle) {
        return None;
    }
    let [top_left, top_right, bottom_right, bottom_left] = all.map(|r| px(r.horizontal));
    Some(Corners {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    })
}

/// The radii GPUI needs to draw a blurred inset shadow around `hole`, or `None` when it
/// would draw another hole: it subtracts the spread from the radii it is given.
fn circular_hole(
    radii: EllipticalRadii,
    hole: EllipticalRadii,
    spread: f32,
) -> Option<Corners<Pixels>> {
    let same = corners(radii)
        .into_iter()
        .zip(corners(hole))
        .all(|(r, hole)| ((r.horizontal - spread).max(0.0) - hole.horizontal).abs() < 0.05);
    circular(hole).and(circular(radii)).filter(|_| same)
}

/// Which device pixels along a rounded box's outline count as inside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cut {
    /// A pixel whose centre is inside: an inset shadow is painted in those.
    Centre,
    /// Only a pixel the box covers fully. Chrome keeps an outer shadow whole under the
    /// box's antialiased edge pixels: under a 16px corner at 47% coverage it measures
    /// red 114 for `#ffffee` over `#0000ff`, where a cut shadow would give 183.
    Covered,
    /// Every pixel the box covers at all: Chrome paints an inset shadow under the
    /// antialiased inner edge of the border too.
    Touched,
}

/// The horizontal extent of a rounded box on each device row, as `(top, bottom, left,
/// right)` bands of equal extent, in logical pixels.
fn row_bands(area: Rect, radii: EllipticalRadii, (scale, cut): (f32, Cut)) -> Vec<Band> {
    let (top, bottom) = device_rows(area, (scale, cut));
    let mut bands: Vec<Band> = Vec::new();
    for row in top..bottom {
        let (y0, y1) = (row as f32 / scale, (row + 1) as f32 / scale);
        // The inset across the whole row is the one nearest the box's edge.
        let (upper, lower) = match cut {
            Cut::Centre => ((y0 + y1) / 2.0, (y0 + y1) / 2.0),
            Cut::Covered => (y0, y1),
            Cut::Touched => (y1, y0),
        };
        let from_top = upper - f32::from(area.top());
        let from_bottom = f32::from(area.bottom()) - lower;
        let left = corner_inset(radii.top_left, from_top)
            .max(corner_inset(radii.bottom_left, from_bottom));
        let right = corner_inset(radii.top_right, from_top)
            .max(corner_inset(radii.bottom_right, from_bottom));
        let (left, right) = (
            f32::from(area.left()) + left,
            f32::from(area.right()) - right,
        );
        let span = match cut {
            Cut::Centre => ((left * scale).round(), (right * scale).round()),
            Cut::Covered => ((left * scale).ceil(), (right * scale).floor()),
            Cut::Touched => ((left * scale).floor(), (right * scale).ceil()),
        };
        let span = (span.0 / scale, span.1 / scale);
        match bands.last_mut() {
            Some(last) if (last.2, last.3) == span => last.1 = y1,
            _ => bands.push((y0, y1, span.0, span.1)),
        }
    }
    bands
}

/// `(top, bottom, left, right)` of a band of rows, in logical pixels.
type Band = (f32, f32, f32, f32);

/// The first and the end device row inside `area`.
fn device_rows(area: Rect, (scale, cut): (f32, Cut)) -> (i32, i32) {
    let (top, bottom) = (
        f32::from(area.top()) * scale,
        f32::from(area.bottom()) * scale,
    );
    match cut {
        Cut::Centre => (top.round() as i32, bottom.round() as i32),
        Cut::Covered => (top.ceil() as i32, bottom.floor() as i32),
        Cut::Touched => (top.floor() as i32, bottom.ceil() as i32),
    }
}

/// GPUI takes a shadow's blur as the Gaussian standard deviation, which CSS defines as half
/// the blur radius (CSS Backgrounds 3 §7.1).
fn gaussian(shadow: &gpui::BoxShadow) -> gpui::BoxShadow {
    gpui::BoxShadow {
        blur_radius: shadow.blur_radius * 0.5,
        ..shadow.clone()
    }
}

/// The top and bottom of `area` on whole device rows, as `row_bands` cuts them, so the
/// regions around a box never share a row.
fn snapped_rows(area: Rect, (scale, cut): (f32, Cut)) -> (f32, f32) {
    let (top, bottom) = device_rows(area, (scale, cut));
    (top as f32 / scale, bottom as f32 / scale)
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Option<Rect> {
    (right > left && bottom > top)
        .then(|| Bounds::from_corners(point(px(left), px(top)), point(px(right), px(bottom))))
}

/// Paint `paint` everywhere inside the current mask except inside the rounded `area`, as
/// `cut` counts its pixels.
fn outside(
    window: &mut Window,
    (area, radii, cut): (Rect, EllipticalRadii, Cut),
    mut paint: impl FnMut(&mut Window),
) {
    let mask = crate::pen::mask(window);
    let (left, right) = (f32::from(mask.left()), f32::from(mask.right()));
    let (top, bottom) = (f32::from(mask.top()), f32::from(mask.bottom()));
    let cut = (window.scale_factor(), cut);
    let (area_top, area_bottom) = snapped_rows(area, cut);
    let mut regions = vec![
        rect(left, top, right, area_top),
        rect(left, area_bottom, right, bottom),
    ];
    for (y0, y1, x0, x1) in row_bands(area, radii, cut) {
        regions.push(rect(left, y0, x0.max(left), y1));
        regions.push(rect(x1.min(right), y0, right, y1));
    }
    for region in regions.into_iter().flatten() {
        if region.intersects(&mask) {
            crate::pen::masked(window, region, &mut paint);
        }
    }
}

/// Paint `paint` around the rounded `area`, and under its partly covered edge pixels.
pub(super) fn around(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    paint: impl FnMut(&mut Window),
) {
    outside(window, (area, radii, Cut::Covered), paint);
}

/// Paint `paint` only in the pixels the rounded `area` touches.
fn inside(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    mut paint: impl FnMut(&mut Window),
) {
    for (y0, y1, x0, x1) in row_bands(area, radii, (window.scale_factor(), Cut::Touched)) {
        if let Some(region) = rect(x0, y0, x1, y1)
            && region.intersects(&crate::pen::mask(window))
        {
            crate::pen::masked(window, region, &mut paint);
        }
    }
}

/// The error function (Abramowitz and Stegun 7.1.26, exact to 1.5e-7).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let series = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    (1.0 - series * (-x * x).exp()).copysign(x)
}

/// How much of a step at zero lies before `distance`, blurred by `deviation` or, without
/// blur, averaged over a `pixel`.
pub(super) fn step(distance: f32, deviation: f32, pixel: f32) -> f32 {
    if deviation > 0.0 {
        0.5 + 0.5 * erf(distance / (deviation * std::f32::consts::SQRT_2))
    } else {
        (distance / pixel + 0.5).clamp(0.0, 1.0)
    }
}

/// A box with shaped corners, and how far its edge is blurred.
#[derive(Clone, Copy)]
struct Blurred {
    area: Rect,
    radii: EllipticalRadii,
    deviation: f32,
}

/// Whether two stretches of rows hold the same ones.
fn same_rows(a: &[Option<Arc<[f32]>>], b: &[Option<Arc<[f32]>>]) -> bool {
    let same = |(a, b): (&Option<Arc<[f32]>>, &Option<Arc<[f32]>>)| match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

/// The rows of a mask are blurred this many device rows apart.
const ROWS: i32 = 2;

impl Blurred {
    /// The left and right edge of the box at the height `y`.
    fn extent(&self, y: f32) -> Option<(f32, f32)> {
        let from_top = y - f32::from(self.area.top());
        let from_bottom = f32::from(self.area.bottom()) - y;
        if from_top < 0.0 || from_bottom < 0.0 || self.area.is_empty() {
            return None;
        }
        let left = corner_inset(self.radii.top_left, from_top)
            .max(corner_inset(self.radii.bottom_left, from_bottom));
        let right = corner_inset(self.radii.top_right, from_top)
            .max(corner_inset(self.radii.bottom_right, from_bottom));
        let (left, right) = (
            f32::from(self.area.left()) + left,
            f32::from(self.area.right()) - right,
        );
        (right > left).then_some((left, right))
    }

    /// The coverage of every pixel of `raster`. A Gaussian is separable: each row of the
    /// box is blurred exactly along itself, then the rows are blurred together.
    fn coverage(&self, raster: &Raster) -> Vec<f32> {
        let columns = raster.width as usize;
        let pixel = 1.0 / raster.scale;
        let reach = (3.5 * self.deviation / pixel).ceil() as i32 + 1;
        let start = -reach * ROWS;
        let edge = |row: i32| (raster.top as f32 + row as f32 / ROWS as f32) * pixel;
        let mut previous: Option<(_, Arc<[f32]>)> = None;
        let rows: Vec<Option<Arc<[f32]>>> = (start..(raster.height + reach) * ROWS)
            .map(|row| {
                let extent = self.extent((edge(row) + edge(row + 1)) / 2.0)?;
                if let Some((same, line)) = &previous
                    && *same == extent
                {
                    return Some(line.clone());
                }
                let line: Arc<[f32]> = (0..raster.width)
                    .map(|column| {
                        let (x, _) = raster.centre(column, 0);
                        step(x - extent.0, self.deviation, pixel)
                            - step(x - extent.1, self.deviation, pixel)
                    })
                    .collect();
                previous = Some((extent, line.clone()));
                Some(line)
            })
            .collect();
        // How much a row this many rows away adds; the same for every pixel row.
        let weights: Vec<f32> = (0..=2 * reach * ROWS + ROWS)
            .map(|index| {
                let from = ((index - reach * ROWS) as f32 / ROWS as f32 - 0.5) * pixel;
                let to = from + pixel / ROWS as f32;
                step(to, self.deviation, pixel) - step(from, self.deviation, pixel)
            })
            .collect();
        let mut out = vec![0.0; raster.pixels.len()];
        let around = |row: usize| {
            let from = row * ROWS as usize;
            &rows[from..rows.len().min(from + weights.len())]
        };
        for row in 0..raster.height as usize {
            // Between its corners a box has the same rows, and so has its shadow.
            let alike = row > 0 && same_rows(around(row), around(row - 1));
            let (before, rest) = out.split_at_mut(row * columns);
            let line = &mut rest[..columns];
            if alike {
                line.copy_from_slice(&before[(row - 1) * columns..]);
                continue;
            }
            for (weight, source) in weights.iter().zip(&rows[row * ROWS as usize..]) {
                if *weight <= 0.0 {
                    continue;
                }
                for (out, value) in line
                    .iter_mut()
                    .zip(source.iter().flat_map(|row| row.iter()))
                {
                    *out += weight * value;
                }
            }
        }
        out
    }
}

/// One shadow drawn from a mask: the `shape` that casts it, and the box it is painted
/// around or, for an inset one, inside.
struct Masked {
    shape: Blurred,
    cut: Blurred,
    inset: bool,
    color: Hsla,
    style: BlurStyle,
}

type Sprites = BTreeMap<Vec<u32>, Option<(Arc<RenderImage>, Rect)>>;

const CACHED_SPRITES: usize = 64;
/// The most pixels one mask takes; a larger shadow is drawn coarser.
const MASK_PIXELS: f32 = 1024.0 * 1024.0;

thread_local! {
    static SPRITES: RefCell<Sprites> = const { RefCell::new(BTreeMap::new()) };
}

impl Masked {
    fn key(&self, scale: f32) -> Vec<u32> {
        let mut key = vec![scale.to_bits(), u32::from(self.inset), self.style as u32];
        let Hsla { h, s, l, a } = self.color;
        key.extend([h, s, l, a].map(f32::to_bits));
        for blurred in [self.shape, self.cut] {
            let Bounds { origin, size } = blurred.area;
            key.extend(
                [origin.x, origin.y, size.width, size.height].map(|v| f32::from(v).to_bits()),
            );
            key.push(blurred.deviation.to_bits());
            for r in corners(blurred.radii) {
                key.extend([r.horizontal, r.vertical].map(f32::to_bits));
                key.extend(r.curve.map_or([u32::MAX; 2], |curve| curve.key()));
                key.extend([r.beyond.0, r.beyond.1].map(f32::to_bits));
            }
        }
        key
    }

    /// Everything the shadow reaches.
    fn reach(&self) -> Rect {
        if self.inset {
            self.cut.area
        } else {
            self.shape.area.dilate(px(3.0 * self.shape.deviation))
        }
    }

    /// The straight-alpha image of the shadow in `area`. `cut_inside` leaves the part the
    /// shadow is not painted in empty.
    fn raster(&self, area: Rect, scale: f32, cut_inside: bool) -> Option<Raster> {
        let pixels = f32::from(area.size.width) * f32::from(area.size.height) * scale * scale;
        let side = f32::from(area.size.width.max(area.size.height)) * scale;
        let shrink = (MASK_PIXELS / pixels).sqrt().min(4000.0 / side).min(1.0);
        let mut raster = Raster::new(area, scale * shrink)?;
        let mut coverage = self.shape.coverage(&raster);
        if self.inset {
            for value in &mut coverage {
                *value = 1.0 - *value;
            }
        } else if self.style != BlurStyle::Normal {
            let sharp = Blurred {
                deviation: 0.0,
                ..self.shape
            };
            for (value, sharp) in coverage.iter_mut().zip(sharp.coverage(&raster)) {
                *value = self.style.coverage(*value, sharp);
            }
        }
        if cut_inside {
            for (value, cut) in coverage.iter_mut().zip(self.cut.coverage(&raster)) {
                *value *= if self.inset { cut } else { 1.0 - cut };
            }
        }
        let ink = self.color.to_rgb();
        for (pixel, coverage) in raster.pixels.iter_mut().zip(coverage) {
            *pixel = crate::raster::premultiply([ink.r, ink.g, ink.b, ink.a * coverage]);
        }
        Some(raster)
    }

    fn paint(mut self, window: &mut Window) {
        // Measured from the box, so a box that moves keeps its image.
        let origin = self.cut.area.origin;
        self.cut.area = self.cut.area - origin;
        self.shape.area = self.shape.area - origin;
        let warped = crate::transform::active();
        let device = window.scale_factor();
        let scale = if warped {
            device * crate::transform::raster_stretch(self.cut.area + origin).min(4.0)
        } else if self.shape.deviation > 0.0 {
            // A wide blur has no detail a pixel would show.
            device.min(6.0 / self.shape.deviation)
        } else {
            device
        };
        let mut key = self.key(scale);
        key.push(u32::from(warped));
        let sprite = SPRITES.with(|sprites| sprites.borrow().get(&key).cloned());
        let sprite = sprite.unwrap_or_else(|| {
            let sprite = self
                .raster(self.reach(), scale, warped)
                .and_then(|raster| Some((raster.image()?, raster.bounds())));
            SPRITES.with(|sprites| {
                let mut sprites = sprites.borrow_mut();
                if sprites.len() >= CACHED_SPRITES {
                    for (image, _) in std::mem::take(&mut *sprites).into_values().flatten() {
                        crate::raster::discard(image);
                    }
                    crate::raster::release_later(window);
                }
                sprites.insert(key, sprite.clone());
            });
            sprite
        });
        if let Some((image, bounds)) = sprite {
            let bounds = bounds + origin;
            crate::transform::image(window, bounds, bounds, Corners::default(), image);
        }
    }
}

/// Paint a blurred outer shadow with square corners. GPUI draws one on whole pixels.
fn paint_square(window: &mut Window, mut shadow: Masked, source: &gpui::BoxShadow) {
    let scale = window.scale_factor();
    let edges = shadow_edges::blurred(shadow.shape.area, source.blur_radius.into(), scale);
    if shadow_edges::on_pixels(edges, scale) {
        let placed = gpui::BoxShadow {
            offset: point(px(0.0), px(0.0)),
            spread_radius: px(0.0),
            ..gaussian(source)
        };
        crate::pen::shadow(window, edges, Corners::default(), placed);
    } else {
        shadow.shape.area = edges;
        shadow.paint(window);
    }
}

/// The border box that casts outer shadows.
pub(super) struct Caster {
    rect: Rect,
    radii: EllipticalRadii,
    style: BlurStyle,
    /// Whether its background color hides what is below it.
    opaque: bool,
}

impl Caster {
    pub(super) fn of(values: &Values, (rect, radii): (Rect, EllipticalRadii)) -> Self {
        let color =
            color_value(values, "backgroundColor").or_else(|| color_value(values, "background"));
        Self {
            rect,
            radii,
            style: BlurStyle::of(values),
            opaque: color.is_some_and(|color| color & 0xff == 0xff),
        }
    }
}

/// Paint the outer shadows of a border box, below its background.
pub(super) fn paint_outer(window: &mut Window, caster: &Caster, shadows: &[gpui::BoxShadow]) {
    let _span = crate::pen::span::span("outer_shadow");
    let &Caster {
        rect: border_box,
        radii,
        style,
        opaque,
    } = caster;
    for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
        let shape = (border_box + shadow.offset).dilate(shadow.spread_radius);
        if shape.is_empty() {
            continue;
        }
        let shape_radii = spread_radii(radii, shadow.spread_radius.into(), border_box, shape);
        let masked = || Masked {
            shape: Blurred {
                area: shape,
                radii: shape_radii,
                deviation: f32::from(shadow.blur_radius) * 0.5,
            },
            cut: Blurred {
                area: border_box,
                radii,
                deviation: 0.0,
            },
            inset: false,
            color: shadow.color,
            style,
        };
        // GPUI's own shadows are blurred on both sides of the outline.
        let normal = style == BlurStyle::Normal;
        if crate::transform::active() && (shaped(radii) || !normal) {
            masked().paint(window);
            continue;
        }
        if normal
            && crate::transform::shadow(
                window,
                (shape, pairs(shape_radii)),
                (border_box, pairs(radii)),
                false,
                (shadow.blur_radius, shadow.color),
            )
        {
            continue;
        }
        // A shadow under the edge pixels would show through a box that hides nothing.
        let edge = !opaque && corners::apply(caster, window.scale_factor());
        if edge {
            corners::paint(window, &masked());
        }
        let cut = if edge { Cut::Touched } else { Cut::Covered };
        outside(window, (border_box, radii, cut), |window| {
            if !normal {
                masked().paint(window);
            } else if shadow.blur_radius <= px(0.0) {
                if let Some(path) = rounded_rectangle_path(shape, shape_radii) {
                    crate::pen::path(window, path, shadow.color);
                }
            } else if rounded(shape_radii) || shaped(shape_radii) {
                masked().paint(window);
            } else {
                paint_square(window, masked(), shadow);
            }
        });
    }
}

/// Whether a shadow is a band of one width along the inner edge of a box.
pub(super) fn is_band(shadow: &gpui::BoxShadow) -> bool {
    let still = shadow.offset == gpui::Point::default();
    shadow.inset && still && shadow.blur_radius <= px(0.0) && shadow.spread_radius > px(0.0)
}

/// A band inside a round outline that no border covers, as one antialiased path: Chrome
/// draws its outer edge as smooth as that of the background. `false` when it is another
/// shadow, or the box does not stand on whole device pixels, whose sides Chrome keeps sharp.
fn paint_band(
    window: &mut Window,
    (outline, radii): (Rect, EllipticalRadii),
    shadow: &gpui::BoxShadow,
) -> bool {
    let whole = |edge: Pixels| {
        let device = f32::from(edge) * window.scale_factor();
        (device - device.round()).abs() < 1e-3
    };
    let sides = [
        outline.left(),
        outline.top(),
        outline.right(),
        outline.bottom(),
    ];
    if crate::transform::active()
        || !is_band(shadow)
        || !rounded(radii)
        || !sides.into_iter().all(whole)
    {
        return false;
    }
    let area = super::clip_path::Area::Rounded(outline, radii);
    let Some(band) = super::box_shape::band(&area, shadow.spread_radius) else {
        return false;
    };
    crate::pen::path(window, band, shadow.color);
    true
}

/// Paint the inset shadows of a box's padding box, above the background.
pub(super) fn paint_inset(
    window: &mut Window,
    border_box: Rect,
    (padding_box, radii): (Rect, EllipticalRadii),
    shadows: &[gpui::BoxShadow],
) {
    let _span = crate::pen::span::span("inset_shadow");
    if padding_box.is_empty() {
        return;
    }
    for shadow in shadows.iter().filter(|shadow| shadow.inset) {
        if border_box == padding_box && paint_band(window, (padding_box, radii), shadow) {
            continue;
        }
        let hole = (padding_box + shadow.offset).dilate(-shadow.spread_radius);
        let spread = f32::from(shadow.spread_radius);
        let hole_radii = spread_radii(radii, -spread, padding_box, hole);
        let masked = || Masked {
            shape: Blurred {
                area: hole,
                radii: hole_radii,
                deviation: f32::from(shadow.blur_radius) * 0.5,
            },
            cut: Blurred {
                area: padding_box,
                radii,
                deviation: 0.0,
            },
            inset: true,
            color: shadow.color,
            style: BlurStyle::Normal,
        };
        if crate::transform::active() && shaped(radii) {
            masked().paint(window);
            continue;
        }
        if crate::transform::shadow(
            window,
            (hole, pairs(hole_radii)),
            (padding_box, pairs(radii)),
            true,
            (shadow.blur_radius, shadow.color),
        ) {
            continue;
        }
        let sharp = shadow.blur_radius <= px(0.0);
        inside(window, padding_box, radii, |window| {
            if sharp && !rounded(hole_radii) {
                // Everything inside the padding box but outside the hole.
                if hole.is_empty() {
                    crate::pen::quad(window, gpui::fill(padding_box, shadow.color));
                } else {
                    outside(window, (hole, hole_radii, Cut::Centre), |window| {
                        crate::pen::quad(window, gpui::fill(padding_box, shadow.color));
                    });
                }
            } else if let Some(circular) = circular_hole(radii, hole_radii, spread)
                .filter(|_| !sharp && !hole.is_empty() && !rounded(hole_radii))
            {
                crate::pen::shadow(window, padding_box, circular, gaussian(shadow));
            } else {
                masked().paint(window);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::corner_shape::Curve;
    use super::*;

    #[test]
    fn a_spread_grows_round_corners_and_keeps_square_ones() {
        assert_eq!(spread_radius(0.0, 10.0, 0.0), 0.0);
        // At r ≥ s the radius grows by the whole spread.
        assert_eq!(spread_radius(20.0, 10.0, 0.0), 30.0);
        // Below it, on a large box, the growth is scaled by 1 + (r/s - 1)³.
        assert!((spread_radius(5.0, 10.0, 0.0) - (5.0 + 10.0 * 0.875)).abs() < 1e-5);
        // A negative spread shrinks and stops at zero.
        assert_eq!(spread_radius(8.0, -3.0, 0.5), 5.0);
        assert_eq!(spread_radius(2.0, -3.0, 0.5), 0.0);
    }

    #[test]
    fn a_css_blur_radius_reaches_gpui_as_half_its_length() {
        let shadow = gpui::BoxShadow {
            color: gpui::black(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(10.),
            spread_radius: px(0.),
            inset: false,
        };
        assert_eq!(gaussian(&shadow).blur_radius, px(5.));
    }

    #[test]
    fn regions_around_a_fractional_box_never_share_a_device_row() {
        let area = Bounds::from_corners(point(px(10.), px(10.3)), point(px(50.), px(50.6)));
        let (top, bottom) = snapped_rows(area, (1.0, Cut::Centre));
        let bands = row_bands(area, EllipticalRadii::default(), (1.0, Cut::Centre));
        let first = bands.first().copied().unwrap_or_default();
        let last = bands.last().copied().unwrap_or_default();
        // The top region ends where the first band starts, the bottom one where the last ends.
        assert_eq!((top, bottom), (first.0, last.1));
        assert_eq!(top.fract(), 0.0);
        assert_eq!(bottom.fract(), 0.0);
    }

    #[test]
    fn rows_of_a_square_box_form_one_band() {
        let area = Bounds::from_corners(point(px(10.), px(20.)), point(px(50.), px(30.)));
        assert_eq!(
            row_bands(area, EllipticalRadii::default(), (2.0, Cut::Centre)),
            vec![(20.0, 30.0, 10.0, 50.0)]
        );
    }

    #[test]
    fn rows_of_a_round_box_narrow_toward_the_corners() {
        let area = Bounds::from_corners(point(px(0.), px(0.)), point(px(40.), px(40.)));
        let round = EllipticalRadius {
            horizontal: 20.,
            vertical: 20.,
            ..Default::default()
        };
        let radii = EllipticalRadii {
            top_left: round,
            top_right: round,
            bottom_right: round,
            bottom_left: round,
        };
        let bands = row_bands(area, radii, (1.0, Cut::Centre));
        let first = bands.first().copied().unwrap_or_default();
        let widest = bands.iter().map(|b| b.3 - b.2).fold(0.0, f32::max);
        assert!(first.3 - first.2 < 20.0, "{first:?}");
        assert_eq!(widest, 40.0);
        // No row of a circle is covered from edge to edge.
        let covered = row_bands(area, radii, (1.0, Cut::Covered));
        let widest = covered.iter().map(|b| b.3 - b.2).fold(0.0, f32::max);
        assert_eq!(widest, 38.0);
    }

    #[test]
    fn an_outer_shadow_stays_under_the_partly_covered_edge_pixels() {
        // Chrome, a 16px corner: pixel 7 of row 2 is 47% covered and keeps its shadow.
        let area = Bounds::from_corners(point(px(0.), px(0.)), point(px(100.), px(80.)));
        let corner = EllipticalRadius {
            horizontal: 16.,
            vertical: 16.,
            ..Default::default()
        };
        let radii = EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        };
        let row = |cut| {
            row_bands(area, radii, (1.0, cut))
                .into_iter()
                .find(|band| band.0 <= 2.0 && band.1 > 2.0)
                .map(|band| band.2)
        };
        assert_eq!(row(Cut::Centre), Some(7.0));
        assert_eq!(row(Cut::Covered), Some(9.0));
        // An inset shadow reaches every pixel the padding box touches.
        assert_eq!(row(Cut::Touched), Some(6.0));
    }
    fn round(radius: (f32, f32), curve: Option<Curve>) -> EllipticalRadii {
        let corner = EllipticalRadius {
            horizontal: radius.0,
            vertical: radius.1,
            curve,
            beyond: (0.0, 0.0),
        };
        EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        }
    }

    #[test]
    fn a_spread_keeps_a_round_box_round() {
        // Regression: the part of the box its corners take was ignored, so the ring around
        // a dot was a rounded square. Radii fitted to Chrome's shadows.
        for (width, height, radius, spread, expected) in [
            (20.0, 20.0, 10.0, 40.0, 50.0),
            (8.0, 8.0, 4.0, 8.0, 12.05),
            (20.0, 20.0, 5.0, 40.0, 21.8),
            (20.0, 20.0, 8.0, 40.0, 38.05),
            (40.0, 20.0, 10.0, 40.0, 35.3),
        ] {
            let area = Bounds::new(point(px(0.), px(0.)), gpui::size(px(width), px(height)));
            let shape = area.dilate(px(spread));
            let radii = spread_radii(round((radius, radius), None), spread, area, shape);
            let actual = radii.top_left.horizontal;
            assert!(
                (actual - expected).abs() < 0.35,
                "{actual} is not {expected}"
            );
        }
    }

    #[test]
    fn gpui_draws_only_the_shadows_it_has_the_shape_of() {
        assert!(circular(round((8.0, 8.0), None)).is_some());
        assert!(circular(round((100.0, 40.0), None)).is_none());
        assert!(circular(round((8.0, 8.0), Some(Curve::Power(1.0)))).is_none());
        // A square hole that grows stays square; GPUI would round it.
        let square = EllipticalRadii::default();
        assert!(circular_hole(square, square, -8.0).is_none());
        assert!(circular_hole(square, square, 8.0).is_some());
    }

    /// The grays of a black shadow over white along one row, as Chrome's screenshot has them.
    /// Chrome blurs these shapes with an approximation that is a few levels off a Gaussian.
    fn assert_row(masked: &Masked, y: f32, expected: &[(f32, f32)]) {
        assert_row_within(masked, y, expected, 7.0);
    }

    fn assert_row_within(masked: &Masked, y: f32, expected: &[(f32, f32)], within: f32) {
        let raster = masked.raster(masked.reach(), 1.0, false).expect("raster");
        for &(x, gray) in expected {
            let column = (x - raster.left as f32 / raster.scale) * raster.scale;
            let row = (y - raster.top as f32 / raster.scale) * raster.scale;
            let index = row as usize * raster.width as usize + column as usize;
            let actual = 255.0 * (1.0 - raster.pixels[index][3]);
            assert!(
                (actual - gray).abs() <= within,
                "({x}, {y}): {actual} is not {gray}"
            );
        }
    }

    fn black(area: Rect, radii: EllipticalRadii, blur: f32, spread: f32) -> Masked {
        let shape = area.dilate(px(spread));
        Masked {
            shape: Blurred {
                area: shape,
                radii: spread_radii(radii, spread, area, shape),
                deviation: blur / 2.0,
            },
            cut: Blurred {
                area,
                radii,
                deviation: 0.0,
            },
            inset: false,
            color: gpui::black(),
            style: BlurStyle::Normal,
        }
    }

    #[test]
    fn a_blur_style_keeps_its_side_of_the_shadow_outline() {
        let area = Bounds::new(point(px(0.), px(0.)), gpui::size(px(40.), px(40.)));
        let alpha = |style: BlurStyle, (x, y): (f32, f32)| {
            let masked = Masked {
                style,
                ..black(area, EllipticalRadii::default(), 8.0, 0.0)
            };
            let raster = masked.raster(masked.reach(), 1.0, false).expect("a raster");
            let column = (x - raster.left as f32) as usize;
            let row = (y - raster.top as f32) as usize;
            raster.pixels[row * raster.width as usize + column][3]
        };
        let (middle, beside) = ((20.5, 20.5), (42.5, 20.5));
        let normal = (
            alpha(BlurStyle::Normal, middle),
            alpha(BlurStyle::Normal, beside),
        );
        assert!(normal.0 > 0.99 && normal.1 > 0.05 && normal.1 < 0.5);
        // Outer leaves the shape empty, inner leaves the outside empty, solid fills it.
        assert_eq!(alpha(BlurStyle::Outer, middle), 0.0);
        assert!((alpha(BlurStyle::Outer, beside) - normal.1).abs() < 1e-6);
        assert!((alpha(BlurStyle::Inner, middle) - normal.0).abs() < 1e-6);
        assert_eq!(alpha(BlurStyle::Inner, beside), 0.0);
        assert_eq!(alpha(BlurStyle::Solid, (2.5, 2.5)), 1.0);
        assert!(alpha(BlurStyle::Normal, (2.5, 2.5)) < 1.0);
    }

    #[test]
    fn a_blurred_shadow_keeps_elliptical_and_shaped_corners() {
        // Regression: an ellipse cast the shadow of a pill, dark outside its corners.
        let area = Bounds::new(point(px(0.), px(0.)), gpui::size(px(200.), px(80.)));
        let ellipse = black(area, round((100.0, 40.0), None), 10.0, 0.0);
        assert_row(
            &ellipse,
            4.0,
            &[(20.0, 253.0), (28.0, 241.0), (36.0, 213.0), (48.0, 155.0)],
        );
        assert_row(
            &ellipse,
            -6.0,
            &[(60.0, 249.0), (80.0, 234.0), (96.0, 227.0)],
        );
        let bevel = black(
            area,
            round((40.0, 40.0), Some(Curve::Power(1.0))),
            10.0,
            0.0,
        );
        assert_row(&bevel, 4.0, &[(24.0, 244.0), (28.0, 220.0), (32.0, 174.0)]);
        assert_row(&bevel, -6.0, &[(36.0, 244.0), (44.0, 228.0), (96.0, 226.0)]);
    }

    #[test]
    fn a_blurred_hole_that_grows_keeps_its_corner() {
        // Regression: GPUI rounded the square hole of `inset 12px 12px 1px -8px` by 8px.
        let area = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(60.)));
        let inset = |radius: f32, blur: f32, spread: f32| {
            let radii = round((radius, radius), None);
            let hole = (area + point(px(12.), px(12.))).dilate(px(-spread));
            Masked {
                shape: Blurred {
                    area: hole,
                    radii: spread_radii(radii, -spread, area, hole),
                    deviation: blur / 2.0,
                },
                inset: true,
                ..black(area, radii, 0.0, 0.0)
            }
        };
        let square = inset(0.0, 1.0, -8.0);
        for y in [5.0, 8.0, 30.0] {
            let edge = [(0.0, 0.0), (4.0, 230.0), (8.0, 255.0)];
            assert_row_within(&square, y, &edge, 16.0);
        }
        let rounded = inset(4.0, 6.0, -16.0);
        assert_row(&rounded, 1.0, &[(4.0, 222.0), (8.0, 241.0), (20.0, 245.0)]);
        assert_row(&rounded, 6.0, &[(0.0, 221.0), (4.0, 253.0)]);
        // The padding box of unequal borders has elliptical corners too.
        let ellipse = Masked {
            shape: Blurred {
                area: Bounds::new(point(px(4.), px(4.)), gpui::size(px(192.), px(72.))),
                radii: round((96.0, 36.0), None),
                deviation: 10.0,
            },
            inset: true,
            ..black(
                Bounds::new(point(px(0.), px(0.)), gpui::size(px(200.), px(80.))),
                round((100.0, 40.0), None),
                0.0,
                0.0,
            )
        };
        assert_row(
            &ellipse,
            12.0,
            &[(32.0, 105.0), (48.0, 153.0), (96.0, 203.0)],
        );
        assert_row(&ellipse, 40.0, &[(8.0, 138.0), (24.0, 240.0)]);
    }

    #[test]
    fn a_shaped_box_and_its_sharp_shadow_leave_no_gap() {
        // Regression: under a transform the shadow of a bevelled box was cut by a round
        // corner, so nothing was painted between the bevel and that curve.
        let area = Bounds::new(point(px(0.), px(0.)), gpui::size(px(200.), px(200.)));
        let masked = black(
            area,
            round((40.0, 40.0), Some(Curve::Power(1.0))),
            0.0,
            20.0,
        );
        let raster = masked.raster(masked.reach(), 1.0, true).expect("raster");
        let alpha = |x: f32, y: f32| {
            let (column, row) = (x as i32 - raster.left, y as i32 - raster.top);
            raster.pixels[(row * raster.width + column) as usize][3]
        };
        assert!(alpha(15.0, 15.0) > 0.99);
        assert!(alpha(-10.0, 100.0) > 0.99);
        assert!(alpha(25.0, 25.0) < 0.01);
        assert!(alpha(100.0, 100.0) < 0.01);
    }
}

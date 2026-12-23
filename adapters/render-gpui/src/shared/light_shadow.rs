//! The shadow a raised box casts from a light source (`elevation` with `elevationLight:
//! window` or `overhead`), as `docs/en/source-model.md` §"Elevation shadows" defines it.
//!
//! Two shadows lie one over the other: an ambient one around the box's outline, and over it
//! a spot one, the outline as the light throws it on the surface. Each fades across a band
//! from an outer to an inner offset of its outline. Along a straight line across the band the
//! share `u` runs from 0 to 1, and the shadow's strength is [`falloff`] of it.

use super::{
    box_shadow, continuous_corner, outline_shadow,
    radii::{EllipticalRadii, EllipticalRadius, circular_radii, contour_points},
    style_values::{Rect, Values, color_value, keyword},
};
use crate::raster::{self, Pixel, Raster};
use gpui::{Bounds, Window, point, px, size};
use std::fmt::Write as _;

pub(super) type Point = (f64, f64);

/// How dark the ambient shadow is (Android `R.attr.ambientShadowAlpha`, dimens.xml).
const AMBIENT: f32 = 0.039;

/// Where the light stands and how dark its spot shadow is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Light {
    /// A disc above the middle of the window's top edge.
    Window,
    /// A light from above and in front, the same for every box.
    Overhead,
}

impl Light {
    fn of(values: &Values) -> Option<Self> {
        match keyword(values, "elevationLight") {
            Some("window") => Some(Self::Window),
            Some("overhead") => Some(Self::Overhead),
            Some(_) | None => None,
        }
    }

    /// How dark the spot shadow is: Android `R.attr.spotShadowAlpha`, and as Flutter draws.
    fn spot(self) -> f32 {
        match self {
            Self::Window => 0.19,
            Self::Overhead => 0.25,
        }
    }
}

/// What the shadows draw under the box itself (`elevationUnderBox`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    Nothing,
    /// The band goes on to its inner edge, and nothing is drawn beyond it.
    Band,
    /// The strength of the inner edge fills the box.
    Whole,
}

impl Under {
    fn of(values: &Values) -> Self {
        match keyword(values, "elevationUnderBox") {
            Some("band") => Self::Band,
            Some("whole") => Self::Whole,
            Some(_) | None => Self::Nothing,
        }
    }
}

/// The radius of the window light in dp (Android `R.attr.lightRadius`).
const RADIUS: f32 = 800.0;

/// The height of the window light in dp above a window whose shorter side is `side` dp.
fn light_height(side: f32) -> f32 {
    330.0 + 0.364 * side
}

/// The blur of the overhead light's spot shadow per dp of elevation.
const OVERHEAD_BLUR: f32 = 4.0 / 3.0;

/// The outline that casts the shadow.
#[derive(Clone, Debug)]
pub(super) enum Outline {
    Rounded(Rect, EllipticalRadii),
    Polygon(Vec<Point>),
}

/// The paint scale of the box, its opacity, and the size of the window in CSS px.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scene {
    pub(super) unit: f32,
    pub(super) opacity: f32,
    pub(super) window: (f32, f32),
}

/// One of the two shadows: its outline, how far its band reaches out of and into the
/// outline, and its straight color.
#[derive(Clone, Debug)]
struct Cast {
    outline: Outline,
    outside: f32,
    inside: f32,
    color: Pixel,
    under: Under,
}

/// Whether a light source draws the box's elevation, not the published levels.
pub(super) fn lit(values: &Values) -> bool {
    Light::of(values).is_some()
}

/// Whether a light source draws a part of the box's shadow under the box.
pub(super) fn goes_under(values: &Values) -> bool {
    lit(values) && Under::of(values) != Under::Nothing
}

/// How strong a shadow is at the share `u` of its band: `e^(-4 (1 - u)²)`, less its value at
/// the outer edge so that it ends there.
fn falloff(u: f32) -> f32 {
    let rest = 1.0 - u.clamp(0.0, 1.0);
    ((-4.0 * rest * rest).exp() - (-4.0f32).exp()).max(0.0)
}

impl Outline {
    /// `self` enlarged by `factor` away from the origin, then moved.
    fn projected(&self, factor: f32, (dx, dy): (f32, f32)) -> Self {
        match self {
            Self::Rounded(rect, radii) => {
                let corner = |radius: EllipticalRadius| EllipticalRadius {
                    horizontal: radius.horizontal * factor,
                    vertical: radius.vertical * factor,
                    ..radius
                };
                let origin = point(
                    rect.origin.x * factor + px(dx),
                    rect.origin.y * factor + px(dy),
                );
                Self::Rounded(
                    Bounds::new(origin, rect.size.map(|side| side * factor)),
                    EllipticalRadii {
                        top_left: corner(radii.top_left),
                        top_right: corner(radii.top_right),
                        bottom_right: corner(radii.bottom_right),
                        bottom_left: corner(radii.bottom_left),
                    },
                )
            }
            Self::Polygon(points) => {
                let (factor, dx, dy) = (f64::from(factor), f64::from(dx), f64::from(dy));
                let moved = points
                    .iter()
                    .map(|(x, y)| (x * factor + dx, y * factor + dy));
                Self::Polygon(moved.collect())
            }
        }
    }

    fn bounds(&self) -> Rect {
        match self {
            Self::Rounded(rect, _) => *rect,
            Self::Polygon(points) => {
                let (left, top, right, bottom) = points.iter().fold(
                    (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
                    |(l, t, r, b), (x, y)| (l.min(*x), t.min(*y), r.max(*x), b.max(*y)),
                );
                Bounds::new(
                    point(px(left as f32), px(top as f32)),
                    size(
                        px((right - left).max(0.0) as f32),
                        px((bottom - top).max(0.0) as f32),
                    ),
                )
            }
        }
    }

    /// The outline in the form its distances are measured in: quarter circles at the corners
    /// stay as they are, every other corner becomes a part of a polygon.
    fn measurable(self) -> Self {
        match self {
            Self::Rounded(rect, radii) if circular_radii(rect, radii).is_none() => {
                Self::Polygon(crate::transform::points(&contour_points(rect, radii)))
            }
            Self::Rounded(..) | Self::Polygon(_) => self,
        }
    }
}

/// The shadows of a box, back to front: ambient, then spot. Empty without a light or on the
/// surface.
fn casts(values: &Values, outline: &Outline, scene: Scene) -> Vec<Cast> {
    let raised = values
        .get("elevation")
        .and_then(crate::px_length_value)
        .unwrap_or(0.0);
    let Some(light) = Light::of(values).filter(|_| raised > 0.0 && scene.unit > 0.0) else {
        return Vec::new();
    };
    let outline = outline.clone().measurable();
    let color = |name, strength: f32| {
        let color = color_value(values, name).unwrap_or(0x000000ff);
        let [red, green, blue, alpha] = color.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
        [red, green, blue, alpha * strength * scene.opacity]
    };
    let ambient = Cast {
        outline: outline.clone(),
        outside: raised / 2.0,
        inside: raised / 2.0 * (raised / scene.unit / 128.0),
        color: color("elevationAmbientColor", AMBIENT),
        under: Under::of(values),
    };
    let (outline, blur) = match light {
        Light::Window => {
            let (width, height) = scene.window;
            let above = light_height(width.min(height)) * scene.unit;
            // A box as high as the light would throw an endless shadow.
            let ratio = raised / (above - raised).max(above * 0.1);
            let middle = width * scene.unit / 2.0;
            (
                outline.projected(1.0 + ratio, (-middle * ratio, 0.0)),
                RADIUS * scene.unit * ratio,
            )
        }
        Light::Overhead => (
            outline.projected(1.0, (0.0, raised)),
            OVERHEAD_BLUR * raised,
        ),
    };
    let spot = Cast {
        outline,
        outside: blur,
        inside: blur,
        color: color("elevationSpotColor", light.spot()),
        under: Under::of(values),
    };
    vec![ambient, spot]
}

/// The share of the band at a point `(x, y)` from the corner of a rounded box, both measured
/// inwards from its sides. `outside` and `inside` are the band's reach.
fn corner_share((x, y): (f32, f32), radius: f32, (outside, inside): (f32, f32)) -> f32 {
    let (dx, dy) = (radius - x, radius - y);
    let distance = if dx > 0.0 && dy > 0.0 {
        dx.hypot(dy) - radius
    } else {
        -x.min(y)
    };
    let plain = (outside - distance) / (outside + inside).max(1e-6);
    if radius >= inside {
        return plain;
    }
    // The inner offset of this corner is the point (inside, inside); the outer one is an arc.
    // Between them the share runs along straight lines from that point.
    let (vx, vy) = (x - inside, y - inside);
    let turn = |a: (f32, f32), b: (f32, f32)| a.0 * b.1 - a.1 * b.0;
    let down = (-outside - inside, radius - inside);
    let across = (radius - inside, -outside - inside);
    if turn(down, (vx, vy)) < 0.0 || turn((vx, vy), across) < 0.0 {
        return plain;
    }
    let from = inside - radius;
    let a = vx * vx + vy * vy;
    if a <= 0.0 {
        return 1.0;
    }
    let b = from * (vx + vy);
    let c = 2.0 * from * from - (radius + outside).powi(2);
    let reach = (-b + (b * b - a * c).max(0.0).sqrt()) / a;
    1.0 - 1.0 / reach.max(1e-6)
}

/// How far a point is outside a polygon, negative inside.
fn polygon_distance(points: &[Point], (x, y): Point) -> f64 {
    let mut nearest = f64::MAX;
    let mut inside = false;
    for (index, a) in points.iter().enumerate() {
        let b = points[(index + 1) % points.len()];
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let (wx, wy) = (x - a.0, y - a.1);
        let along =
            ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        nearest = nearest.min((wx - ex * along).hypot(wy - ey * along));
        if (a.1 <= y) != (b.1 <= y) && x < a.0 + (y - a.1) / (b.1 - a.1) * ex {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

impl Cast {
    /// The area the shadow reaches.
    fn area(&self) -> Rect {
        self.outline.bounds().dilate(px(self.outside))
    }

    /// The shadow's strength at a point.
    fn strength(&self, x: f32, y: f32) -> f32 {
        let bounds = self.outline.bounds();
        let half = f32::from(bounds.size.width.min(bounds.size.height)) / 2.0;
        let inside = self.inside.min(half);
        let share = match &self.outline {
            Outline::Rounded(rect, radii) => {
                let (left, top) = (x - f32::from(rect.left()), y - f32::from(rect.top()));
                let (right, bottom) = (f32::from(rect.right()) - x, f32::from(rect.bottom()) - y);
                let radius = match (left <= right, top <= bottom) {
                    (true, true) => radii.top_left,
                    (false, true) => radii.top_right,
                    (false, false) => radii.bottom_right,
                    (true, false) => radii.bottom_left,
                };
                corner_share(
                    (left.min(right), top.min(bottom)),
                    continuous_corner::plain(radius).horizontal,
                    (self.outside, inside),
                )
            }
            Outline::Polygon(points) => {
                let distance = polygon_distance(points, (f64::from(x), f64::from(y))) as f32;
                (self.outside - distance) / (self.outside + inside).max(1e-6)
            }
        };
        if self.under == Under::Band && share >= 1.0 {
            return 0.0;
        }
        falloff(share)
    }
}

/// Draws the shadows over what `out` holds, also under the box itself: `alpha` is the
/// opacity of the box in the group `out` belongs to.
fn draw(out: &mut Raster, casts: &[Cast], alpha: f32) {
    for cast in casts {
        let area = cast.area();
        for row in 0..out.height {
            for column in 0..out.width {
                let (x, y) = out.centre(column, row);
                if !area.contains(&point(px(x), px(y))) {
                    continue;
                }
                let [red, green, blue, strength] = cast.color;
                let strength = strength * alpha * cast.strength(x, y);
                let index = (row * out.width + column) as usize;
                let ink = raster::premultiply([red, green, blue, strength]);
                raster::over(&mut out.pixels[index], ink);
            }
        }
    }
}

/// The area the shadows of a box reach, if it casts any.
pub(super) fn reach(values: &Values, outline: &Outline, scene: Scene) -> Option<Rect> {
    casts(values, outline, scene)
        .iter()
        .map(Cast::area)
        .reduce(|all, area| all.union(&area))
}

/// The raster of the shadows on their own, without the part under the box where `cut` says so.
fn sheet(casts: &[Cast], outline: &Outline, (scale, cut): (f32, bool)) -> Option<Raster> {
    let area = casts
        .iter()
        .map(Cast::area)
        .reduce(|all, area| all.union(&area))?;
    let mut sheet = Raster::new(area, raster::fitting_scale(area, scale)?)?;
    draw(&mut sheet, casts, 1.0);
    if cut {
        let polygon = match outline {
            Outline::Rounded(rect, radii) => {
                crate::transform::points(&contour_points(*rect, *radii))
            }
            Outline::Polygon(points) => points.clone(),
        };
        let under = outline_shadow::coverage(&polygon, 0.0, &sheet);
        for (pixel, under) in sheet.pixels.iter_mut().zip(under) {
            *pixel = pixel.map(|value| value * (1.0 - under).clamp(0.0, 1.0));
        }
    }
    Some(sheet)
}

/// Paints the shadows a raised box casts from its light, below its background.
pub(super) fn paint(window: &mut Window, values: &Values, outline: &Outline, scene: Scene) {
    let casts = casts(values, outline, scene);
    if casts.is_empty() {
        return;
    }
    let device = window.scale_factor();
    let warped = crate::transform::active();
    let scale = if warped {
        device * crate::transform::raster_stretch(outline.bounds()).min(4.0)
    } else {
        device
    };
    let hidden = Under::of(values) == Under::Nothing;
    let cut = hidden && (warped || matches!(outline, Outline::Polygon(_)));
    let mut key = format!("light-shadow {scale} {cut}");
    let _ = write!(key, " {outline:?} {casts:?}");
    let paint = |window: &mut Window| {
        raster::paint_cached(key.clone(), Default::default(), window, || {
            sheet(&casts, outline, (scale, cut))
        });
    };
    match outline {
        Outline::Rounded(rect, radii) if hidden && !cut => {
            box_shadow::around(window, *rect, *radii, paint);
        }
        Outline::Rounded(..) | Outline::Polygon(_) => paint(window),
    }
}

/// Draws the same shadows into a group's raster, whose coordinates are moved by `shift`.
pub(super) fn draw_into(
    out: &mut Raster,
    values: &Values,
    (outline, shift): (&Outline, gpui::Point<gpui::Pixels>),
    (scene, alpha): (Scene, f32),
) -> Option<()> {
    let mut casts = casts(values, outline, scene);
    if casts.is_empty() {
        return Some(());
    }
    let by = (f32::from(shift.x), f32::from(shift.y));
    for cast in &mut casts {
        cast.outline = cast.outline.projected(1.0, by);
    }
    let mut layer = out.empty_like();
    draw(&mut layer, &casts, alpha);
    if Under::of(values) == Under::Nothing
        && let Outline::Rounded(rect, radii) = outline.projected(1.0, by)
    {
        layer.for_each_in(rect, radii, |pixel, _, share| {
            raster::mix(pixel, [0.0; 4], share)
        });
    }
    for (pixel, shadow) in out.pixels.iter_mut().zip(layer.pixels) {
        raster::over(pixel, shadow);
    }
    Some(())
}

#[cfg(test)]
mod tests;

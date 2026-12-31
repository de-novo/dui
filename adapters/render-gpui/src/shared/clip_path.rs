//! `clipShape`: the basic shapes and boxes of CSS `clip-path` (CSS Masking 1 §5.1, CSS
//! Shapes 1 §3), as clips around everything a box and its subtree paint.
//!
//! A rectangle, a rounded rectangle, a circle and an ellipse are boxes with corner radii and
//! clip as `with_clip` does. A polygon and a path clip by the device pixel rows of their
//! area, one content mask for each run of equal rows. Under a rotation or a distorting
//! transform a clip has to be convex, so a concave polygon or path is reported.

use super::{
    clips::with_clip,
    continuous_corner,
    radii::{EllipticalRadii, EllipticalRadius, elliptical_radii, inset, scale_radii},
    style_values::{Rect, Values, edges, frame, length_px_value},
};
use crate::{RValue, RenderEnv};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{Bounds, Edges, Window, point, px, size};
use sm::{ClipShape, ClipShapeReferenceBox as Reference};

type Point = (f64, f64);

/// What one clip lets through, in the coordinates the box is painted in.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Area {
    Rounded(Rect, EllipticalRadii),
    Shape {
        contours: Vec<Vec<Point>>,
        even_odd: bool,
    },
}

impl Area {
    /// The rectangle around the area.
    pub(super) fn bounds(&self) -> Rect {
        let contours = match self {
            Area::Rounded(rect, _) => return *rect,
            Area::Shape { contours, .. } => contours,
        };
        let (left, top, right, bottom) = contours.iter().flatten().fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(l, t, r, b), (x, y)| (l.min(*x), t.min(*y), r.max(*x), b.max(*y)),
        );
        let at = |x: f64, y: f64| gpui::point(gpui::px(x as f32), gpui::px(y as f32));
        if left > right {
            return Rect::default();
        }
        gpui::Bounds::from_corners(at(left, top), at(right, bottom))
    }
}

/// The clips of a box's winning value.
pub(super) fn clips(values: &Values) -> Option<Vec<sm::ClipShapeClip>> {
    shapes(values, "clipShape")
}

/// The shapes a property of a box holds.
pub(super) fn shapes(values: &Values, property: &str) -> Option<Vec<sm::ClipShapeClip>> {
    let Some(RValue::Transforms(value)) = values.get(property) else {
        return None;
    };
    serde_json::from_value(value.get("clips")?.clone()).ok()
}

const UNREAD: &str = "the clip shape has a length, a rounded polygon vertex or a ray the painter \
     cannot resolve";
const CONCAVE: &str =
    "under a rotation or a distorting transform a concave clip shape clips by its convex hull";

/// Whether the shapes of a box can be drawn. `None` for other properties.
pub(crate) fn support(
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    if property != "clipShape" {
        return None;
    }
    if super::style_values::keyword(values, property) == Some("none") {
        return Some(Ok(()));
    }
    // Whether a length resolves does not depend on the size of the box.
    let drawn = clips(values)
        .zip(nominal((100.0, 100.0)))
        .is_some_and(|(clips, node)| {
            clips
                .iter()
                .all(|clip| area(clip, &node, values, env, 1.0).is_some())
        });
    Some(if drawn { Ok(()) } else { Err(UNREAD) })
}

/// Whether the clip of a box lets through no more than one pixel, whatever the size of the box.
/// A share of the box counts as large.
pub(super) fn leaves_one_pixel_at_most(values: &Values, env: &RenderEnv) -> bool {
    let Some((clips, node)) = clips(values).zip(nominal((1000.0, 1000.0))) else {
        return false;
    };
    let small = |clip: &sm::ClipShapeClip| {
        area(clip, &node, values, env, 1.0).is_some_and(|area| {
            let size = area.bounds().size;
            let (width, height) = (f32::from(size.width), f32::from(size.height));
            width <= 0.0 || height <= 0.0 || (width <= 1.0 && height <= 1.0)
        })
    };
    clips.iter().any(small)
}

/// Why the clip of a box under a rotation or a distorting transform is not exact.
pub(super) fn warped(values: &Values, env: &RenderEnv) -> Option<&'static str> {
    // A polygon that mixes percentages and lengths can be convex at one size only.
    let concave = |clip: &sm::ClipShapeClip| {
        [(100.0, 100.0), (1000.0, 60.0), (60.0, 1000.0)]
            .into_iter()
            .filter_map(nominal)
            .any(|node| match area(clip, &node, values, env, 1.0) {
                Some(Area::Shape { contours, .. }) => !convex(&contours),
                Some(Area::Rounded(..)) | None => false,
            })
    };
    clips(values)?.iter().any(concave).then_some(CONCAVE)
}

/// An empty box of a size, for questions that do not depend on a layout.
pub(super) fn nominal((width, height): (f64, f64)) -> Option<BoxNode> {
    serde_json::from_value(serde_json::json!({
        "id": "", "kind": "element", "x": 0, "y": 0, "width": width, "height": height,
    }))
    .ok()
}

/// Whether one contour turns to one side only.
fn convex(contours: &[Vec<Point>]) -> bool {
    let [points] = contours else {
        return contours.is_empty();
    };
    let mut points = points.clone();
    points.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
    let count = points.len();
    let mut side = 0.0f64;
    for index in 0..count {
        let (a, b, c) = (
            points[index],
            points[(index + 1) % count],
            points[(index + 2) % count],
        );
        let turn = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if turn.abs() < 1e-6 {
            continue;
        }
        if side * turn < 0.0 {
            return false;
        }
        side = turn;
    }
    true
}

/// The box a shape is measured in, and the corner radii that box has. An element with a CSS
/// box has no SVG boxes: `fill-box` is its content box, `stroke-box` and `view-box` its
/// border box (CSS Masking 1 §typedef-geometry-box).
pub(super) fn reference(
    kind: Reference,
    node: &BoxNode,
    values: &Values,
) -> (Rect, EllipticalRadii) {
    let rect = frame(node);
    let radii = elliptical_radii(values, rect);
    match kind {
        Reference::BorderBox | Reference::StrokeBox | Reference::ViewBox => (rect, radii),
        Reference::PaddingBox => inset(rect, radii, edges(node.border)),
        Reference::ContentBox | Reference::FillBox => {
            let (rect, radii) = inset(rect, radii, edges(node.border));
            inset(rect, radii, edges(node.padding))
        }
        Reference::MarginBox => {
            let margin = |name: &str| px(length_px_value(values, name).unwrap_or(0.0));
            let (start, end) = (margin("marginStart"), margin("marginEnd"));
            let (left, right) =
                if super::style_values::keyword(values, "writingDirection") == Some("rtl") {
                    (end, start)
                } else {
                    (start, end)
                };
            let margins = Edges {
                top: margin("marginTop"),
                right,
                bottom: margin("marginBottom"),
                left,
            };
            // CSS Shapes 1 §4.1: a radius grows by the margin, and by less when it is
            // smaller than the margin.
            let grow = |radius: f32, margin: gpui::Pixels| {
                let margin = f32::from(margin);
                if radius <= 0.0 || margin <= 0.0 || radius >= margin {
                    return if radius > 0.0 {
                        (radius + margin).max(0.0)
                    } else {
                        0.0
                    };
                }
                radius + margin * (1.0 + (radius / margin - 1.0).powi(3))
            };
            let corner = |r: EllipticalRadius, x, y| {
                let r = continuous_corner::plain(r);
                EllipticalRadius {
                    horizontal: grow(r.horizontal, x),
                    vertical: grow(r.vertical, y),
                    ..r
                }
            };
            let rect = rect.extend(margins);
            let radii = EllipticalRadii {
                top_left: corner(radii.top_left, margins.left, margins.top),
                top_right: corner(radii.top_right, margins.right, margins.top),
                bottom_right: corner(radii.bottom_right, margins.right, margins.bottom),
                bottom_left: corner(radii.bottom_left, margins.left, margins.bottom),
            };
            let (width, height) = (f32::from(rect.size.width), f32::from(rect.size.height));
            (rect, continuous_corner::fit(radii, width, height))
        }
    }
}

/// The area one clip shows of `node`, or `None` when it has a value the painter cannot read.
/// `scale` is the painted size of one CSS px; the box and `values` already have it.
pub(super) fn area(
    clip: &sm::ClipShapeClip,
    node: &BoxNode,
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Option<Area> {
    if let ClipShape::Box(shape) = &clip.shape {
        let (rect, radii) = reference(shape.shaped_box, node, values);
        return Some(Area::Rounded(rect, radii));
    }
    let kind = clip.reference_box.unwrap_or(Reference::BorderBox);
    let (rect, _) = reference(kind, node, values);
    area_in(clip, rect, values, env, scale)
}

/// The area one clip shows against the reference rectangle `rect`.
pub(super) fn area_in(
    clip: &sm::ClipShapeClip,
    rect: Rect,
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Option<Area> {
    let within = ReferenceArea::new(rect, values, env, scale);
    let (w, h) = (within.width, within.height);
    Some(match &clip.shape {
        ClipShape::Inset(shape) => {
            let i = &shape.inset;
            let (x, y) = (within.length(&i.left, w)?, within.length(&i.top, h)?);
            let (right, bottom) = (within.length(&i.right, w)?, within.length(&i.bottom, h)?);
            within.rounded(
                x,
                y,
                w - x - right,
                h - y - bottom,
                within.corners(i.round.as_ref())?,
            )
        }
        ClipShape::Rect(shape) => {
            let r = &shape.rect;
            let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
                sm::ClipShapeRectEdge::Auto(_) => Some(auto),
                sm::ClipShapeRectEdge::Length(given) => within.length(given, basis),
            };
            let (x, y) = (edge(&r.left, w, 0.0)?, edge(&r.top, h, 0.0)?);
            let (right, bottom) = (edge(&r.right, w, w)?, edge(&r.bottom, h, h)?);
            within.rounded(
                x,
                y,
                right - x,
                bottom - y,
                within.corners(r.round.as_ref())?,
            )
        }
        ClipShape::Xywh(shape) => {
            let r = &shape.xywh;
            within.rounded(
                within.length(&r.x, w)?,
                within.length(&r.y, h)?,
                within.length(&r.width, w)?,
                within.length(&r.height, h)?,
                within.corners(r.round.as_ref())?,
            )
        }
        ClipShape::Circle(shape) => {
            let at = within.center(shape.circle.center.as_ref())?;
            let radius = within.circle_radius(shape.circle.radius.as_ref(), at)?;
            within.oval(at, radius, radius)
        }
        ClipShape::Ellipse(shape) => {
            let at = within.center(shape.ellipse.center.as_ref())?;
            within.oval(
                at,
                within.extent(shape.ellipse.radius_x.as_ref(), at.0, w)?,
                within.extent(shape.ellipse.radius_y.as_ref(), at.1, h)?,
            )
        }
        ClipShape::Polygon(shape) => {
            let polygon = &shape.polygon;
            if polygon.round.as_ref().is_some_and(|round| !round.is_zero()) {
                return None;
            }
            let points = polygon
                .points
                .iter()
                .map(|at| {
                    Some((
                        within.left + within.length(&at.x, w)?,
                        within.top + within.length(&at.y, h)?,
                    ))
                })
                .collect::<Option<Vec<_>>>()?;
            Area::Shape {
                contours: vec![points],
                even_odd: polygon.fill_rule == Some(sm::ClipShapeFillRule::Evenodd),
            }
        }
        ClipShape::Path(shape) => Area::Shape {
            contours: flatten(&shape.path.segments)
                .into_iter()
                .map(|contour| {
                    contour
                        .into_iter()
                        .map(|(x, y)| {
                            (
                                within.left + x * within.scale,
                                within.top + y * within.scale,
                            )
                        })
                        .collect()
                })
                .collect(),
            even_odd: shape.path.fill_rule == Some(sm::ClipShapeFillRule::Evenodd),
        },
        // `within.length` already gives painter units, so the resolved path is not scaled again.
        ClipShape::BoxPath(shape) => Area::Shape {
            contours: flatten(
                &shape
                    .box_path
                    .resolve(w, h, |given, basis| within.length(given, basis))?,
            )
            .into_iter()
            .map(|contour| {
                contour
                    .into_iter()
                    .map(|(x, y)| (within.left + x, within.top + y))
                    .collect()
            })
            .collect(),
            even_odd: shape.box_path.fill_rule == Some(sm::ClipShapeFillRule::Evenodd),
        },
        // A bare box has no shape of its own; `area` takes it from the box.
        ClipShape::Box(_) | ClipShape::Ray(_) => return None,
    })
}

/// The rectangle a shape is measured in, with what its lengths resolve against.
struct ReferenceArea<'a> {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    env: &'a RenderEnv,
    font_size: f64,
    /// The painted size of one CSS px.
    scale: f64,
}

impl<'a> ReferenceArea<'a> {
    fn new(rect: Rect, values: &Values, env: &'a RenderEnv, scale: f32) -> Self {
        let scale = f64::from(scale);
        Self {
            left: f64::from(f32::from(rect.origin.x)),
            top: f64::from(f32::from(rect.origin.y)),
            width: f64::from(f32::from(rect.size.width)),
            height: f64::from(f32::from(rect.size.height)),
            env,
            font_size: length_px_value(values, "fontSize")
                .map_or(f64::from(env.root_font_size), |size| {
                    f64::from(size) / scale
                }),
            scale,
        }
    }

    fn term(&self, length: &sm::Length, basis: f64) -> Option<f64> {
        if length.unit == sm::LengthUnit::Percent {
            return Some(length.value * basis / 100.0);
        }
        dui_layout::paint_length_px(
            length,
            dui_layout::Size2 {
                width: self.env.width.into(),
                height: self.env.height.into(),
            },
            self.env.root_font_size.into(),
            self.env.font_scale.into(),
            Some(self.font_size),
        )
        .map(|px| px * self.scale)
    }

    fn length(&self, length: &sm::LengthSum, basis: f64) -> Option<f64> {
        length.resolve(|length| self.term(length, basis))
    }

    fn corners(&self, round: Option<&sm::ClipShapeCorners>) -> Option<EllipticalRadii> {
        let Some(round) = round else {
            return Some(EllipticalRadii::default());
        };
        let corner = |radius: &sm::ClipShapeCornerRadius| {
            Some(EllipticalRadius {
                horizontal: self.length(&radius.x, self.width)?.max(0.0) as f32,
                vertical: self.length(&radius.y, self.height)?.max(0.0) as f32,
                curve: None,
                beyond: (0.0, 0.0),
            })
        };
        Some(EllipticalRadii {
            top_left: corner(&round.top_left)?,
            top_right: corner(&round.top_right)?,
            bottom_right: corner(&round.bottom_right)?,
            bottom_left: corner(&round.bottom_left)?,
        })
    }

    fn rounded(&self, x: f64, y: f64, width: f64, height: f64, radii: EllipticalRadii) -> Area {
        let (width, height) = (width.max(0.0) as f32, height.max(0.0) as f32);
        Area::Rounded(
            Bounds {
                origin: point(px((self.left + x) as f32), px((self.top + y) as f32)),
                size: size(px(width), px(height)),
            },
            scale_radii(radii, width, height),
        )
    }

    fn oval(&self, (x, y): Point, rx: f64, ry: f64) -> Area {
        let radius = EllipticalRadius {
            horizontal: rx as f32,
            vertical: ry as f32,
            curve: None,
            beyond: (0.0, 0.0),
        };
        let radii = EllipticalRadii {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        };
        self.rounded(x - rx, y - ry, rx * 2.0, ry * 2.0, radii)
    }

    fn center(&self, center: Option<&sm::ClipShapeCenter>) -> Option<Point> {
        let axis = |axis: &sm::ClipShapeCenterAxis, basis: f64| {
            let offset = match &axis.offset {
                Some(offset) => self.length(offset, basis)?,
                None => 0.0,
            };
            Some(axis.alignment * basis + offset)
        };
        match center {
            Some(center) => Some((axis(&center.x, self.width)?, axis(&center.y, self.height)?)),
            None => Some((self.width / 2.0, self.height / 2.0)),
        }
    }

    /// The radius on one axis, which can count from the distances between the centre and the
    /// two sides.
    fn extent(&self, given: Option<&sm::ClipShapeRadius>, at: f64, basis: f64) -> Option<f64> {
        let (near, far) = (at.abs(), (basis - at).abs());
        match given {
            None | Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::ClosestSide)) => {
                Some(near.min(far))
            }
            Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::FarthestSide)) => {
                Some(near.max(far))
            }
            Some(sm::ClipShapeRadius::Length(given)) => {
                self.length(given, basis).map(|r| r.max(0.0))
            }
        }
    }

    fn circle_radius(&self, given: Option<&sm::ClipShapeRadius>, at: Point) -> Option<f64> {
        let (w, h) = (self.width, self.height);
        match given {
            // A percentage counts from the box's diagonal over the square root of two.
            Some(sm::ClipShapeRadius::Length(given)) => Some(
                self.length(given, w.hypot(h) / std::f64::consts::SQRT_2)?
                    .max(0.0),
            ),
            Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::FarthestSide)) => Some(
                self.extent(given, at.0, w)?
                    .max(self.extent(given, at.1, h)?),
            ),
            Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::ClosestSide)) | None => {
                Some(
                    self.extent(given, at.0, w)?
                        .min(self.extent(given, at.1, h)?),
                )
            }
        }
    }
}

const STEPS: usize = 32;

/// The closed contours of a path, with its curves as short lines.
fn flatten(segments: &[sm::PathSegment]) -> Vec<Vec<Point>> {
    use sm::PathSegment as S;
    let mut contours: Vec<Vec<Point>> = Vec::new();
    let (mut start, mut at) = ((0.0, 0.0), (0.0, 0.0));
    for segment in segments {
        if let S::Move { x, y } = *segment {
            (start, at) = ((x, y), (x, y));
            contours.push(vec![at]);
            continue;
        }
        if matches!(segment, S::Close) {
            // What follows a close without a move starts where the closed part did.
            at = start;
            contours.push(vec![at]);
            continue;
        }
        let from = at;
        let mut points: Vec<Point> = Vec::new();
        let mut curve = |to: Point, at: &dyn Fn(f64) -> Point| {
            points.extend((1..STEPS).map(|step| at(step as f64 / STEPS as f64)));
            points.push(to);
            to
        };
        at = match *segment {
            S::Move { x, y } | S::Line { x, y } => curve((x, y), &|t| {
                (from.0 + (x - from.0) * t, from.1 + (y - from.1) * t)
            }),
            S::Quadratic { x1, y1, x, y } => curve((x, y), &|t| {
                let u = 1.0 - t;
                let part = |a: f64, b: f64, c: f64| u * u * a + 2.0 * u * t * b + t * t * c;
                (part(from.0, x1, x), part(from.1, y1, y))
            }),
            S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => curve((x, y), &|t| {
                let u = 1.0 - t;
                let part = |a: f64, b: f64, c: f64, d: f64| {
                    u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                };
                (part(from.0, x1, x2, x), part(from.1, y1, y2, y))
            }),
            S::Arc {
                rx,
                ry,
                rotation,
                large_arc,
                sweep,
                x,
                y,
            } => match arc(from, (x, y), (rx, ry), rotation, large_arc, sweep) {
                Some(on) => curve((x, y), &on),
                None => {
                    points.push((x, y));
                    (x, y)
                }
            },
            S::Close => start,
        };
        match contours.last_mut() {
            Some(contour) => contour.extend(points),
            None => contours.push(points),
        }
    }
    contours.retain(|contour| contour.len() >= 3);
    contours
}

/// The points of an elliptical arc by its share of the sweep (SVG 2 §B.2.4), or `None` for
/// one that is a straight line.
fn arc(
    from: Point,
    to: Point,
    (rx, ry): Point,
    rotation: f64,
    large: bool,
    sweep: bool,
) -> Option<impl Fn(f64) -> Point> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx <= 0.0 || ry <= 0.0 || from == to {
        return None;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x, y) = (cos * dx + sin * dy, cos * dy - sin * dx);
    // Radii too short to reach both ends grow until they do (§B.2.5).
    let grow = ((x / rx).powi(2) + (y / ry).powi(2)).sqrt().max(1.0);
    (rx, ry) = (rx * grow, ry * grow);
    let below = (rx * y).powi(2) + (ry * x).powi(2);
    let factor = (((rx * ry).powi(2) - below) / below).max(0.0).sqrt()
        * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (factor * rx * y / ry, -factor * ry * x / rx);
    let center = (
        cos * cx - sin * cy + (from.0 + to.0) / 2.0,
        sin * cx + cos * cy + (from.1 + to.1) / 2.0,
    );
    let first = ((y - cy) / ry).atan2((x - cx) / rx);
    let last = ((-y - cy) / ry).atan2((-x - cx) / rx);
    let full = std::f64::consts::TAU;
    let angle = if sweep {
        (last - first).rem_euclid(full)
    } else {
        -(first - last).rem_euclid(full)
    };
    Some(move |t: f64| {
        let (sin_at, cos_at) = (first + angle * t).sin_cos();
        (
            center.0 + rx * cos_at * cos - ry * sin_at * sin,
            center.1 + rx * cos_at * sin + ry * sin_at * cos,
        )
    })
}

/// Paints inside one clip.
fn with(window: &mut Window, area: &Area, paint: &mut dyn FnMut(&mut Window)) {
    let (contours, even_odd) = match area {
        Area::Rounded(rect, radii) => return with_clip(window, *rect, *radii, paint),
        Area::Shape { contours, even_odd } => (contours, *even_odd),
    };
    if crate::transform::active() {
        crate::transform::clip(window, contours.concat(), paint);
        return;
    }
    let scale = f64::from(window.scale_factor());
    let mask = crate::pen::mask(window);
    let device = |value: gpui::Pixels| (f64::from(f32::from(value)) * scale).round() as i32;
    for band in bands(
        contours,
        even_odd,
        scale,
        device(mask.top())..device(mask.bottom()),
    ) {
        let at = |x: i32, y: i32| {
            point(
                px((f64::from(x) / scale) as f32),
                px((f64::from(y) / scale) as f32),
            )
        };
        for (left, right) in band.spans {
            let bounds = Bounds::from_corners(at(left, band.rows.start), at(right, band.rows.end));
            if !bounds.intersect(&mask).is_empty() {
                crate::pen::masked(window, bounds, &mut *paint);
            }
        }
    }
}

/// Paints inside every clip.
pub(super) fn with_all(window: &mut Window, areas: &[Area], paint: &mut dyn FnMut(&mut Window)) {
    match areas.split_first() {
        Some((first, rest)) => with(window, first, &mut |window| with_all(window, rest, paint)),
        None => paint(window),
    }
}

/// Device rows that show the same columns.
#[derive(Clone, Debug, PartialEq)]
struct Band {
    rows: std::ops::Range<i32>,
    spans: Vec<(i32, i32)>,
}

/// The device pixels whose centres are inside the contours, as bands of equal rows.
fn bands(
    contours: &[Vec<Point>],
    even_odd: bool,
    scale: f64,
    rows: std::ops::Range<i32>,
) -> Vec<Band> {
    let heights = || contours.iter().flatten().map(|point| point.1 * scale);
    let first = (heights().fold(f64::INFINITY, f64::min).round() as i32).max(rows.start);
    let last = (heights().fold(f64::NEG_INFINITY, f64::max).round() as i32).min(rows.end);
    let mut bands: Vec<Band> = Vec::new();
    for row in first..last {
        let y = (f64::from(row) + 0.5) / scale;
        let mut crossings: Vec<(f64, i32)> = Vec::new();
        for contour in contours {
            for (a, b) in contour.iter().zip(contour.iter().cycle().skip(1)) {
                if (a.1 <= y) != (b.1 <= y) {
                    let x = a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0);
                    crossings.push((x, if a.1 <= y { 1 } else { -1 }));
                }
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut spans: Vec<(i32, i32)> = Vec::new();
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += if even_odd { 1 } else { pair[0].1 };
            let inside = if even_odd {
                winding % 2 != 0
            } else {
                winding != 0
            };
            let (left, right) = (
                (pair[0].0 * scale).round() as i32,
                (pair[1].0 * scale).round() as i32,
            );
            if !inside || left >= right {
                continue;
            }
            match spans.last_mut() {
                Some(span) if span.1 >= left => span.1 = right.max(span.1),
                Some(_) | None => spans.push((left, right)),
            }
        }
        match bands.last_mut() {
            Some(band) if band.rows.end == row && band.spans == spans => band.rows.end += 1,
            Some(_) | None => bands.push(Band {
                rows: row..row + 1,
                spans,
            }),
        }
    }
    bands.retain(|band| !band.spans.is_empty());
    bands
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node() -> BoxNode {
        serde_json::from_value(
            json!({"id":"a","kind":"element","x":10,"y":20,"width":100,"height":50,
            "border":{"left":1,"right":2,"top":3,"bottom":4},
            "padding":{"left":5,"right":5,"top":5,"bottom":5}}),
        )
        .expect("box")
    }

    fn area_of(clip: serde_json::Value, values: &Values) -> Area {
        let clip: sm::ClipShapeClip = serde_json::from_value(clip).expect("clip");
        area(&clip, &node(), values, &RenderEnv::default(), 1.0).expect("area")
    }

    fn rect_of(area: Area) -> ([f32; 4], EllipticalRadii) {
        let Area::Rounded(rect, radii) = area else {
            unreachable!("a rounded box")
        };
        let sides = [rect.left(), rect.top(), rect.right(), rect.bottom()].map(f32::from);
        (sides, radii)
    }

    #[test]
    fn rectangles_use_their_own_axis_and_reference_box() {
        let percent = json!({"value":10,"unit":"percent"});
        let inset =
            json!({"inset":{"left":percent,"right":percent,"top":percent,"bottom":percent}});
        let values = Values::new();
        let (rect, radii) = rect_of(area_of(json!({ "shape": inset }), &values));
        assert_eq!(rect, [20.0, 25.0, 100.0, 65.0]);
        assert_eq!(radii, EllipticalRadii::default());
        let (rect, _) = rect_of(area_of(
            json!({"shape":inset,"referenceBox":"contentBox"}),
            &values,
        ));
        // The content box is 87 by 33 at 16,28.
        for (edge, expected) in rect.iter().zip([24.7, 31.3, 94.3, 57.7]) {
            assert!((edge - expected).abs() < 1e-4, "{edge} is not {expected}");
        }
        let zero = json!({"value":0,"unit":"px"});
        let (rect, _) = rect_of(area_of(
            json!({"shape":{"rect":{"left":zero,"right":zero,"top":"auto","bottom":"auto"}}}),
            &values,
        ));
        assert_eq!(rect[0], rect[2]);
    }

    #[test]
    fn a_shape_box_has_the_corners_of_that_box() {
        let mut values = Values::new();
        values.insert(
            "borderRadius".into(),
            RValue::Length(crate::LengthValue::Px(10.0)),
        );
        let (rect, radii) = rect_of(area_of(json!({"shape":{"box":"paddingBox"}}), &values));
        assert_eq!(rect, [11.0, 23.0, 108.0, 66.0]);
        assert_eq!(
            (radii.top_left.horizontal, radii.top_left.vertical),
            (9.0, 7.0)
        );
        // A radius below the margin grows by less than the margin (CSS Shapes 1 §4.1).
        for side in ["marginTop", "marginBottom", "marginStart", "marginEnd"] {
            values.insert(side.into(), RValue::Length(crate::LengthValue::Px(20.0)));
        }
        let (rect, radii) = rect_of(area_of(json!({"shape":{"box":"marginBox"}}), &values));
        assert_eq!(rect, [-10.0, 0.0, 130.0, 90.0]);
        assert_eq!(radii.top_left.horizontal, 10.0 + 20.0 * 0.875);
    }

    #[test]
    fn circles_and_ellipses_measure_from_their_centre() {
        let values = Values::new();
        let (rect, radii) = rect_of(area_of(
            json!({"shape":{"circle":{"center":{"x":{"alignment":0.3},"y":{"alignment":0.5}}}}}),
            &values,
        ));
        // The closest of the four sides: 25 to the top, 30 to the left.
        assert_eq!(rect, [15.0, 20.0, 65.0, 70.0]);
        assert_eq!(radii.top_left.horizontal, 25.0);
        let (rect, _) = rect_of(area_of(
            json!({"shape":{"ellipse":{"radiusX":"farthestSide","radiusY":{"value":20,"unit":"percent"},
                "center":{"x":{"alignment":0.3},"y":{"alignment":0.5}}}}}),
            &values,
        ));
        assert_eq!(rect, [-30.0, 35.0, 110.0, 55.0]);
    }

    #[test]
    fn a_polygon_clips_by_rows_and_its_fill_rule() {
        // Chrome, `clip-path: polygon(0 0, 8px 0, 8px 8px, 0 8px, 0 0, 2px 2px, 6px 2px,
        // 6px 6px, 2px 6px, 2px 2px)` on a black box: nonzero fills it, evenodd leaves a hole
        // from 2 to 6.
        let points: Vec<Point> = vec![
            (0.0, 0.0),
            (8.0, 0.0),
            (8.0, 8.0),
            (0.0, 8.0),
            (0.0, 0.0),
            (2.0, 2.0),
            (6.0, 2.0),
            (6.0, 6.0),
            (2.0, 6.0),
            (2.0, 2.0),
        ];
        let full = bands(std::slice::from_ref(&points), false, 1.0, 0..100);
        assert_eq!(
            full,
            [Band {
                rows: 0..8,
                spans: vec![(0, 8)]
            }]
        );
        let ring = bands(&[points], true, 1.0, 0..100);
        assert_eq!(ring.len(), 3);
        assert_eq!(ring[1].rows, 2..6);
        assert_eq!(ring[1].spans, [(0, 2), (6, 8)]);
        // Only visible rows are walked.
        let triangle = vec![(0.0, 0.0), (40.0, 0.0), (0.0, 40.0)];
        let cut = bands(&[triangle], false, 2.0, 10..12);
        assert_eq!(cut.first().map(|band| band.rows.start), Some(10));
        assert_eq!(cut.last().map(|band| band.rows.end), Some(12));
    }

    #[test]
    fn a_path_keeps_its_arcs_and_holes() {
        // A circle of radius 10 around 10,10 as two arcs.
        let circle: Vec<sm::PathSegment> = serde_json::from_value(json!([
            {"kind":"move","x":0,"y":10},
            {"kind":"arc","rx":10,"ry":10,"rotation":0,"largeArc":false,"sweep":true,"x":20,"y":10},
            {"kind":"arc","rx":10,"ry":10,"rotation":0,"largeArc":false,"sweep":true,"x":0,"y":10},
            {"kind":"close"}]))
        .expect("path");
        let contours = flatten(&circle);
        assert_eq!(contours.len(), 1);
        for &(x, y) in &contours[0] {
            assert!(((x - 10.0).hypot(y - 10.0) - 10.0).abs() < 1e-9, "{x},{y}");
        }
        // The first half goes over the top.
        assert!(contours[0][..STEPS].iter().all(|point| point.1 <= 10.0));
        assert!(convex(&contours));
        assert!(!convex(&[vec![
            (0.0, 0.0),
            (10.0, 5.0),
            (20.0, 0.0),
            (10.0, 20.0)
        ]]));
    }

    #[test]
    fn a_box_path_stretches_with_its_reference_box() {
        // `shape(from 50% 0%, line to 100% 100%, line to 0% 100%, close)` on the border box,
        // 100 by 50 at 10,20.
        let percent = |value: f64| json!({"value":value,"unit":"percent"});
        let triangle = json!({"shape":{"boxPath":{"segments":[
            {"kind":"move","x":percent(50.0),"y":percent(0.0)},
            {"kind":"line","x":percent(100.0),"y":percent(100.0)},
            {"kind":"line","x":percent(0.0),"y":percent(100.0)},
            {"kind":"close"}]}}});
        let Area::Shape { contours, even_odd } = area_of(triangle, &Values::new()) else {
            unreachable!("a shape")
        };
        assert!(!even_odd);
        // Lines are walked in short steps, through each vertex.
        assert_eq!(contours.len(), 1);
        let contour = &contours[0];
        assert_eq!(contour.first(), Some(&(60.0, 20.0)));
        assert!(contour.contains(&(110.0, 70.0)));
        assert_eq!(contour.last(), Some(&(10.0, 70.0)));
    }
}

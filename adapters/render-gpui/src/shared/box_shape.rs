//! `boxShape`: the free outline that a box's border, background and shadow follow (CSS
//! Borders 4 `border-shape`), drawn as Chrome 159 draws it.
//!
//! - One shape is a path against the box inset by half its border widths (or the box its
//!   clip names). The border is a stroke of the border width centred on the path, and the
//!   background fills the path.
//! - Two shapes are the outer and inner edges of the border, against the border box and the
//!   padding box (or the boxes their clips name). The background fills the inner edge.
//! - Outer shadows grow from the outer edge of the border.
//!
//! A rounded rectangle, circle or ellipse moves its edges and radii to make a stroke's edges;
//! a polygon moves its edges along their normals and meets them at mitred corners. The
//! content and the layout are not affected.

use super::{
    background::paint_fill,
    border_sides::border_sides,
    box_shadow,
    clip_path::{self, Area},
    light_shadow,
    painter::SharedPainter,
    radii::{EllipticalRadii, contour_points},
    style_values::{Rect, Values, edges, frame, keyword},
};
use crate::{RValue, RenderEnv};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{Edges, Window, px};
use sm::ClipShapeReferenceBox as Reference;

type Point = (f64, f64);

const UNREAD: &str = "the box shape has a length or a path the painter cannot resolve";
const BORDER: &str =
    "a box shape is drawn with one solid border, the same width and colour on every side";
const SHADOW: &str =
    "a box shape casts only outer shadows, and only of a rectangle, circle or ellipse shape";
const BORDER_IMAGE: &str = "a box shape does not draw a border image";

/// The shapes of a box's winning value.
fn clips(values: &Values) -> Option<Vec<sm::ClipShapeClip>> {
    let Some(RValue::Transforms(value)) = values.get("boxShape") else {
        return None;
    };
    serde_json::from_value(value.get("clips")?.clone()).ok()
}

/// Whether the box has a shape to draw.
pub(super) fn applies(values: &Values) -> bool {
    clips(values).is_some()
}

/// Whether `boxShape` is drawn, and why not. `None` for other properties.
pub(crate) fn support(
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    if property != "boxShape" {
        return None;
    }
    if keyword(values, property) == Some("none") || !values.contains_key(property) {
        return Some(Ok(()));
    }
    let Some((clips, node)) = clips(values).zip(clip_path::nominal((100.0, 100.0))) else {
        return Some(Err(UNREAD));
    };
    let Some(shapes) = Shapes::of(&clips, &node, values, env, 1.0) else {
        return Some(Err(UNREAD));
    };
    let shadows = box_shadow::layers(values, 1.0, 1.0);
    Some(if !uniform_solid_border(values) {
        Err(BORDER)
    } else if values.contains_key("borderImage") && keyword(values, "borderImage") != Some("none") {
        Err(BORDER_IMAGE)
    } else if !shadows.is_empty()
        && (shadows.iter().any(|shadow| shadow.inset) || !matches!(shapes.outer, Area::Rounded(..)))
    {
        Err(SHADOW)
    } else {
        Ok(())
    })
}

/// Whether the box's border is one the shape's stroke draws: solid or absent, with the same
/// width and colour on every side.
pub(super) fn uniform_solid_border(values: &Values) -> bool {
    let Some(node) = clip_path::nominal((100.0, 100.0)) else {
        return false;
    };
    let sides = border_sides(values, edges(node.border));
    let first = sides[0];
    let drawn = |style: &str| matches!(style, "solid" | "none" | "hidden");
    sides.iter().all(|side| {
        side.width == first.width
            && side.color == first.color
            && side.style == first.style
            && drawn(side.style)
    })
}

/// The edges of a shaped box: the outer and inner edges of its border and the area its
/// background fills.
pub(super) struct Shapes {
    pub(super) outer: Area,
    pub(super) inner: Area,
    pub(super) fill: Area,
}

impl Shapes {
    fn of(
        clips: &[sm::ClipShapeClip],
        node: &BoxNode,
        values: &Values,
        env: &RenderEnv,
        scale: f32,
    ) -> Option<Self> {
        let rect = |clip: &sm::ClipShapeClip, default: Rect| match clip.reference_box {
            Some(kind) => clip_path::reference(kind, node, values).0,
            None => default,
        };
        match clips {
            [path] => {
                let border = edges(node.border);
                let half = Edges {
                    top: border.top / 2.0,
                    right: border.right / 2.0,
                    bottom: border.bottom / 2.0,
                    left: border.left / 2.0,
                };
                let middle = rect(
                    path,
                    super::radii::inset(frame(node), Default::default(), half).0,
                );
                let fill = clip_path::area_in(path, middle, values, env, scale)?;
                let width = f64::from(f32::from(border.top));
                Some(Self {
                    outer: offset(&fill, width / 2.0),
                    inner: offset(&fill, -width / 2.0),
                    fill,
                })
            }
            [outer, inner] => {
                let border_box = clip_path::reference(Reference::BorderBox, node, values).0;
                let padding_box = clip_path::reference(Reference::PaddingBox, node, values).0;
                let inner =
                    clip_path::area_in(inner, rect(inner, padding_box), values, env, scale)?;
                Some(Self {
                    outer: clip_path::area_in(outer, rect(outer, border_box), values, env, scale)?,
                    fill: inner.clone(),
                    inner,
                })
            }
            _ => None,
        }
    }

    /// The edges of a box with a notch in one edge ([`super::edge_cutout`]): the border is a
    /// stroke just inside the outline, and the background fills up to its middle.
    fn cut(node: &BoxNode, values: &Values) -> Option<Self> {
        let outline = super::edge_cutout::outline(node, values)?;
        let width = f64::from(f32::from(edges(node.border).top));
        let shape = |contour: Vec<Point>| Area::Shape {
            contours: vec![contour],
            even_odd: false,
        };
        Some(Self {
            fill: shape(mitred(&outline, -width / 2.0)),
            inner: shape(mitred(&outline, -width)),
            outer: shape(outline),
        })
    }

    /// The outer edge as the outline a light casts a shadow of.
    pub(super) fn outline(&self) -> Option<light_shadow::Outline> {
        match &self.outer {
            Area::Rounded(rect, radii) => Some(light_shadow::Outline::Rounded(*rect, *radii)),
            Area::Shape { contours, .. } => match contours.as_slice() {
                [contour] => Some(light_shadow::Outline::Polygon(contour.clone())),
                _ => None,
            },
        }
    }

    /// The shape of an outer shadow before its blur: the outer edge moved and grown.
    pub(super) fn cast(&self, shadow: &gpui::BoxShadow) -> Area {
        let (dx, dy) = (
            f64::from(f32::from(shadow.offset.x)),
            f64::from(f32::from(shadow.offset.y)),
        );
        match &self.outer {
            Area::Rounded(rect, radii) => {
                let shape = (*rect + shadow.offset).dilate(shadow.spread_radius);
                let spread = shadow.spread_radius.into();
                Area::Rounded(
                    shape,
                    box_shadow::spread_radii(*radii, spread, *rect, shape),
                )
            }
            Area::Shape { contours, even_odd } => Area::Shape {
                contours: contours
                    .iter()
                    .map(|contour| {
                        mitred(contour, f64::from(f32::from(shadow.spread_radius)))
                            .into_iter()
                            .map(|(x, y)| (x + dx, y + dy))
                            .collect()
                    })
                    .collect(),
                even_odd: *even_odd,
            },
        }
    }
}

/// `area` with its edges moved out by `distance`, or in for a negative one.
fn offset(area: &Area, distance: f64) -> Area {
    match area {
        Area::Rounded(rect, radii) => {
            let d = distance as f32;
            let grow = |radius: f32| {
                if radius > 0.0 {
                    (radius + d).max(0.0)
                } else {
                    0.0
                }
            };
            let corner = |corner: super::radii::EllipticalRadius| super::radii::EllipticalRadius {
                horizontal: grow(corner.horizontal),
                vertical: grow(corner.vertical),
                ..corner
            };
            Area::Rounded(
                rect.dilate(px(d)),
                EllipticalRadii {
                    top_left: corner(radii.top_left),
                    top_right: corner(radii.top_right),
                    bottom_right: corner(radii.bottom_right),
                    bottom_left: corner(radii.bottom_left),
                },
            )
        }
        Area::Shape { contours, even_odd } => Area::Shape {
            contours: contours
                .iter()
                .map(|contour| mitred(contour, distance))
                .collect(),
            even_odd: *even_odd,
        },
    }
}

/// A closed polygon with every edge moved `distance` outwards along its normal, its corners
/// where the moved edges meet.
pub(super) fn mitred(points: &[Point], distance: f64) -> Vec<Point> {
    let count = points.len();
    if count < 3 {
        return points.to_vec();
    }
    // The shoelace sum is positive for a clockwise contour on a y-down canvas.
    let twice_area: f64 = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let outward = if twice_area >= 0.0 { 1.0 } else { -1.0 };
    let normal = |a: Point, b: Point| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy).max(f64::MIN_POSITIVE);
        (outward * dy / length, -outward * dx / length)
    };
    (0..count)
        .map(|i| {
            let (previous, point, next) = (
                points[(i + count - 1) % count],
                points[i],
                points[(i + 1) % count],
            );
            let (a, b) = (normal(previous, point), normal(point, next));
            let cosine = 1.0 + a.0 * b.0 + a.1 * b.1;
            if cosine.abs() < 1e-9 {
                return (point.0 + a.0 * distance, point.1 + a.1 * distance);
            }
            (
                point.0 + (a.0 + b.0) * distance / cosine,
                point.1 + (a.1 + b.1) * distance / cosine,
            )
        })
        .collect()
}

/// The closed contours of an area.
pub(super) fn contours(area: &Area) -> Vec<Vec<Point>> {
    match area {
        Area::Rounded(rect, radii) => {
            vec![crate::transform::points(&contour_points(*rect, *radii))]
        }
        Area::Shape { contours, .. } => contours.clone(),
    }
}

/// A filled path of contours, with holes where they overlap an odd number of times.
fn path(contours: &[Vec<Point>]) -> Option<gpui::Path> {
    if let Some(path) = crate::transform::polygons(contours) {
        return path;
    }
    let mut builder = gpui::PathBuilder::fill();
    for contour in contours {
        let mut points = contour
            .iter()
            .map(|&(x, y)| gpui::point(px(x as f32), px(y as f32)));
        let Some(first) = points.next() else {
            continue;
        };
        builder.move_to(first);
        for point in points {
            builder.line_to(point);
        }
        builder.close();
    }
    builder.build().ok()
}

impl SharedPainter<'_> {
    /// The shapes of a box with a `boxShape` or an edge cutout, or `None` for a rectangle.
    pub(super) fn shapes(&self, node: &BoxNode, values: &Values) -> Option<Shapes> {
        match clips(values) {
            Some(clips) => Shapes::of(&clips, node, values, self.env, self.scale),
            None => Shapes::cut(node, values),
        }
    }

    /// Paints the shadow, background and border of a box along its shape, or along the
    /// outline its edge cutout leaves. `false` when the box has neither, so its rectangle is
    /// drawn instead.
    pub(super) fn paint_box_shape(
        &self,
        node: &BoxNode,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) -> bool {
        let Some(shapes) = self.shapes(node, values) else {
            return false;
        };
        if let Some(outline) = shapes.outline() {
            light_shadow::paint(window, values, &outline, self.scene(&node.id, opacity));
        }
        let shadows = box_shadow::layers(values, self.scale, opacity);
        let style = super::blur_style::BlurStyle::of(values);
        match (&shapes.outer, contours(&shapes.outer).as_slice()) {
            (Area::Rounded(rect, radii), _) if style != super::blur_style::BlurStyle::Normal => {
                let caster = box_shadow::Caster::of(values, (*rect, *radii));
                box_shadow::paint_outer(window, &caster, &shadows);
            }
            // Chrome cuts the shadow by the antialiased outline, not under its edge pixels
            // as below a border box.
            (_, [outline]) => {
                let cast = |shadow: &gpui::BoxShadow| contours(&shapes.cast(shadow)).pop();
                super::outline_shadow::paint_outer(window, outline, &cast, &shadows);
            }
            (_, _) => {}
        }
        clip_path::with_all(window, std::slice::from_ref(&shapes.fill), &mut |window| {
            paint_fill(node, values, self.env, opacity, window);
        });
        let stroke = border_sides(values, edges(node.border))[0];
        if stroke.width > px(0.0) {
            let ring = [contours(&shapes.outer), contours(&shapes.inner)].concat();
            if let Some(ring) = path(&ring) {
                let color = super::style_values::with_opacity(crate::hsla(stroke.color), opacity);
                window.paint_path(ring, color);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_stroke_has_mitred_corners() {
        // A 10 by 10 square grown by 2: its corners move 2 along both axes.
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert_eq!(
            mitred(&square, 2.0),
            vec![(-2.0, -2.0), (12.0, -2.0), (12.0, 12.0), (-2.0, 12.0)]
        );
        // The same square wound the other way grows the same way.
        let reversed: Vec<Point> = square.iter().rev().copied().collect();
        assert_eq!(
            mitred(&reversed, -1.0),
            vec![(1.0, 9.0), (9.0, 9.0), (9.0, 1.0), (1.0, 1.0)]
        );
    }
}

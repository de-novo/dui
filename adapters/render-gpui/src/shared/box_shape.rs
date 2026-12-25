//! `boxShape`: the free outline that a box's border, background and shadow follow (CSS
//! Borders 4 `border-shape`), drawn as Chrome 159 draws it.
//!
//! - One shape is a path against the box inset by half its border widths (or the box its
//!   clip names). The border is a stroke of the border width centred on the path, and the
//!   background fills the path.
//! - Two shapes are the outer and inner edges of the border, against the border box and the
//!   padding box (or the boxes their clips name). The background fills the inner edge.
//! - Outer shadows grow from the outer edge of the border, inset ones from its inner edge.
//!
//! A rounded rectangle, circle or ellipse moves its edges and radii to make a stroke's edges;
//! a polygon moves its edges along their normals and meets them at mitred corners. The
//! content and the layout are not affected.

use super::{
    background::paint_fill,
    border_sides::border_sides,
    box_shadow,
    clip_path::{self, Area},
    continuous_corner, light_shadow,
    painter::SharedPainter,
    radii::{EllipticalRadii, contour_points},
    style_values::{Rect, Values, color_value, edges, frame, keyword, with_opacity},
};
use crate::{RValue, RenderEnv};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{Edges, Window, px};
use sm::ClipShapeReferenceBox as Reference;

type Point = (f64, f64);

/// The CPU-group effect name a box is drawn under for its shape.
pub(super) const PROPERTY: &str = "boxShape";

const UNREAD: &str = "the box shape has a length or a path the painter cannot resolve";
const BORDER: &str =
    "a box shape is drawn with one solid border, the same width and colour on every side";
const SHADOW: &str = "a box shape that is a polygon or a path casts no shadow, and holds only \
    inset ones without a blur and an offset";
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
        && !matches!(shapes.outer, Area::Rounded(..))
        && !shadows.iter().all(box_shadow::is_band)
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
            let corner = |corner: super::radii::EllipticalRadius| {
                let corner = continuous_corner::plain(corner);
                super::radii::EllipticalRadius {
                    horizontal: grow(corner.horizontal),
                    vertical: grow(corner.vertical),
                    ..corner
                }
            };
            let rect = rect.dilate(px(d));
            let radii = EllipticalRadii {
                top_left: corner(radii.top_left),
                top_right: corner(radii.top_right),
                bottom_right: corner(radii.bottom_right),
                bottom_left: corner(radii.bottom_left),
            };
            let (width, height) = (f32::from(rect.size.width), f32::from(rect.size.height));
            Area::Rounded(rect, continuous_corner::fit(radii, width, height))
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

/// Twice the area inside a contour: positive for a clockwise one on a y-down canvas.
fn twice_area(points: &[Point]) -> f64 {
    let edges = points.iter().zip(points.iter().cycle().skip(1));
    edges.map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

/// A closed polygon with every edge moved `distance` outwards along its normal, its corners
/// where the moved edges meet.
pub(super) fn mitred(points: &[Point], distance: f64) -> Vec<Point> {
    let count = points.len();
    if count < 3 {
        return points.to_vec();
    }
    let outward = if twice_area(points) >= 0.0 { 1.0 } else { -1.0 };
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
fn path(contours: &[Vec<Point>]) -> Option<crate::pen::Path> {
    if let Some(path) = crate::transform::polygons(contours) {
        return path;
    }
    let mut builder = crate::pen::PathBuilder::fill();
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
    builder.build()
}

/// What an inset band leaves of `area`: its edges moved inwards. The edge of a hole moves
/// outwards, and a contour that is gone leaves nothing.
pub(super) fn inside_band(area: &Area, width: gpui::Pixels) -> Area {
    let (contours, even_odd) = match area {
        Area::Shape { contours, even_odd } => (contours, *even_odd),
        Area::Rounded(rect, _) if rect.size.width.min(rect.size.height) > width * 2.0 => {
            return offset(area, -f64::from(f32::from(width)));
        }
        Area::Rounded(..) => (&Vec::new(), false),
    };
    let holds = |outer: &[Point], (x, y): Point| {
        let crossed = |(a, b): (&Point, &Point)| {
            (a.1 <= y) != (b.1 <= y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)
        };
        let edges = outer.iter().zip(outer.iter().cycle().skip(1));
        edges.filter(|edge| crossed(*edge)).count() % 2 == 1
    };
    let moved = contours.iter().enumerate().map(|(index, contour)| {
        let around = |(other, outer): (usize, &Vec<Point>)| {
            other != index && contour.first().is_some_and(|point| holds(outer, *point))
        };
        let depth = contours.iter().enumerate().filter(|o| around(*o)).count();
        let inwards = if even_odd && depth % 2 == 1 {
            1.0
        } else {
            -1.0
        };
        let moved = mitred(contour, inwards * f64::from(f32::from(width)));
        // Edges that moved past one another run the other way.
        let run = |points: &[Point], at: usize| {
            let (a, b) = (points[at], points[(at + 1) % points.len()]);
            (b.0 - a.0, b.1 - a.1)
        };
        let kept: f64 = (0..contour.len())
            .map(|at| (run(contour, at), run(&moved, at)))
            .map(|(a, b)| a.0 * b.0 + a.1 * b.1)
            .sum();
        (kept > 0.0).then_some(moved)
    });
    Area::Shape {
        contours: moved.flatten().collect(),
        even_odd,
    }
}

/// The band of one width along the inside of an area.
pub(super) fn band(area: &Area, width: gpui::Pixels) -> Option<crate::pen::Path> {
    path(&[contours(area), contours(&inside_band(area, width))].concat())
}

/// Whether an even-odd path fills the area: a contour that turns once, always the same way,
/// does not cross itself.
fn fills_as_path(area: &Area) -> bool {
    let turns_once = |points: &Vec<Point>| {
        let edges: Vec<Point> = (0..points.len())
            .map(|i| (points[i], points[(i + 1) % points.len()]))
            .map(|(a, b)| (b.0 - a.0, b.1 - a.1))
            .filter(|edge| edge.0.hypot(edge.1) > 1e-9)
            .collect();
        let turns: Vec<f64> = (0..edges.len())
            .map(|i| (edges[i], edges[(i + 1) % edges.len()]))
            .map(|(a, b)| (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1))
            .collect();
        let one_way = turns.iter().all(|turn| *turn >= -1e-6) || turns.iter().all(|t| *t <= 1e-6);
        one_way && turns.iter().sum::<f64>().abs() < std::f64::consts::TAU + 1e-3
    };
    match area {
        Area::Rounded(..) => true,
        Area::Shape { contours, even_odd } => {
            *even_odd || matches!(contours.as_slice(), [contour] if turns_once(contour))
        }
    }
}

/// Whether `inner` stays within `outer`, but for what rounding adds.
fn reaches_no_further(inner: Rect, outer: Rect) -> bool {
    let slack = px(0.01);
    inner.left() >= outer.left() - slack
        && inner.top() >= outer.top() - slack
        && inner.right() <= outer.right() + slack
        && inner.bottom() <= outer.bottom() + slack
}

/// Fills the shape with the background color as one antialiased path. `false` when the
/// background is not one color over the whole shape. The background ends at the border box,
/// so a shape that is larger than its box is not filled as a whole.
fn fill_solid(
    (area, node): (&Area, &BoxNode),
    values: &Values,
    opacity: f32,
    window: &mut Window,
) -> bool {
    let whole = reaches_no_further(area.bounds(), frame(node))
        && keyword(values, "backgroundClip").is_none_or(|clip| clip == "border-box");
    if !whole || !fills_as_path(area) || values.contains_key("fillLayers") {
        return false;
    }
    let color =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"));
    if let Some(color) = color
        && let Some(path) = path(&contours(area))
    {
        crate::pen::path(window, path, with_opacity(crate::hsla(color), opacity));
    }
    true
}

impl SharedPainter<'_> {
    /// The shapes of a box with a `boxShape` or an edge cutout, or `None` for a rectangle.
    pub(super) fn shapes(&self, node: &BoxNode, values: &Values) -> Option<Shapes> {
        match clips(values) {
            Some(clips) => Shapes::of(&clips, node, values, self.env, self.scale),
            None => Shapes::cut(node, values),
        }
    }

    /// Whether the background of a shaped box is more than one path in one color. The CPU
    /// group draws such a box, with the share of each pixel that the shape covers.
    pub(super) fn shape_needs_group(&self, node: &BoxNode, values: &Values) -> bool {
        applies(values)
            && (matches!(values.get("fillLayers"), Some(RValue::FillLayers(_)))
                || self
                    .shapes(node, values)
                    .is_some_and(|shapes| !fills_as_path(&shapes.fill)))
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
        if !fill_solid((&shapes.fill, node), values, opacity, window) {
            clip_path::with_all(window, std::slice::from_ref(&shapes.fill), &mut |window| {
                paint_fill(node, values, self.env, opacity, window);
            });
        }
        for shadow in shadows.iter().filter(|shadow| shadow.inset) {
            if box_shadow::is_band(shadow) {
                if let Some(band) = band(&shapes.inner, shadow.spread_radius) {
                    crate::pen::path(window, band, shadow.color);
                }
            } else if let Area::Rounded(rect, radii) = &shapes.inner {
                let layer = std::slice::from_ref(shadow);
                box_shadow::paint_inset(window, *rect, (*rect, *radii), layer);
            }
        }
        let stroke = border_sides(values, edges(node.border))[0];
        if stroke.width > px(0.0) {
            let ring = [contours(&shapes.outer), contours(&shapes.inner)].concat();
            if let Some(ring) = path(&ring) {
                let color = with_opacity(crate::hsla(stroke.color), opacity);
                crate::pen::path(window, ring, color);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, size};

    #[test]
    fn a_band_narrows_a_shape_and_widens_its_hole() {
        let square = |at: f64, side: f64| {
            let end = at + side;
            vec![(at, at), (end, at), (end, end), (at, end)]
        };
        let ring = Area::Shape {
            contours: vec![square(0.0, 30.0), square(10.0, 10.0)],
            even_odd: true,
        };
        let left = inside_band(&ring, px(2.0));
        assert_eq!(contours(&left), vec![square(2.0, 26.0), square(8.0, 14.0)]);
        // A band wider than the shape leaves nothing of it.
        let filled = Area::Shape {
            contours: vec![square(0.0, 30.0)],
            even_odd: false,
        };
        assert!(contours(&inside_band(&filled, px(16.0))).is_empty());
    }

    #[test]
    fn only_a_contour_that_does_not_cross_itself_is_one_path() {
        let shape = |contour: &[Point], even_odd| Area::Shape {
            contours: vec![contour.to_vec()],
            even_odd,
        };
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert!(fills_as_path(&shape(&square, false)));
        // A star drawn in one line turns twice, and its middle is inside by the winding rule.
        let star = [0, 2, 4, 1, 3].map(|tip| {
            let angle = f64::from(tip) * std::f64::consts::TAU / 5.0;
            (angle.sin(), -angle.cos())
        });
        assert!(!fills_as_path(&shape(&star, false)));
        assert!(fills_as_path(&shape(&star, true)));
    }

    #[test]
    fn a_background_ends_at_the_box_of_a_larger_shape() {
        let rect = |x: f32, y: f32, width: f32, height: f32| {
            Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
        };
        let outline = rect(24.0, 24.0, 80.0, 40.0);
        assert!(reaches_no_further(rect(44.0, 24.0, 40.0, 40.0), outline));
        assert!(!reaches_no_further(rect(35.6, 15.6, 56.8, 56.8), outline));
    }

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

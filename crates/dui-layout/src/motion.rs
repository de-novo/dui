//! The offset transform of CSS Motion Path 1: a box placed on a path at a distance and
//! turned with it.
//!
//! The path comes from `offsetPath`. `path()` starts at the box itself; every other shape is
//! laid in a box of the element that establishes the containing block. Lines and circular arcs are measured in closed form. Curves and
//! elliptical arcs have no closed-form length; they are measured by Gauss–Legendre
//! quadrature on 32 sub-intervals per piece, which is within a thousandth of a pixel for
//! any curve of screen size.

use std::f64::consts::PI;

use dui_core::source_model as sm;

use crate::corner_radii::CornerRadii;
use crate::engine::{BoxNode, EdgeSizes};
use crate::transform::{Matrix4, multiply, translation};

mod svg;
pub use svg::svg_offset_transform;

/// The element that establishes the containing block of a box with an offset path or a move by
/// the size of that block.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ContainerRef {
    /// The model id of that element.
    Element(String),
    /// The box directly around it in the box tree.
    Parent,
    /// The initial containing block.
    Viewport,
    /// Outside the part of the document this layout covers.
    Unknown,
}

/// The laid-out boxes of an element that can establish a containing block.
#[derive(Clone, Debug)]
pub(crate) struct Container {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub border: EdgeSizes,
    pub padding: EdgeSizes,
    /// Corner radii in border-radius order when its style has any, or why its corners
    /// cannot be followed.
    pub radii: Result<Option<CornerRadii>, String>,
}

impl Container {
    pub(crate) fn of(node: &BoxNode, radii: Result<Option<CornerRadii>, String>) -> Self {
        Self {
            x: node.x,
            y: node.y,
            width: node.width,
            height: node.height,
            border: node.border,
            padding: node.padding,
            radii,
        }
    }

    /// The initial containing block: the viewport.
    pub(crate) fn viewport(width: f64, height: f64) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width,
            height,
            border: EdgeSizes::default(),
            padding: EdgeSizes::default(),
            radii: Ok(None),
        }
    }

    fn border_box(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }

    fn padding_box(&self) -> Rect {
        self.border_box().inset(&self.border)
    }

    fn content_box(&self) -> Rect {
        self.padding_box().inset(&self.padding)
    }

    /// The width and the height of the content box.
    pub(crate) fn content_size(&self) -> (f64, f64) {
        let content = self.content_box();
        (content.width, content.height)
    }

    /// The box a `<coord-box>` names on a CSS box (CSS Box 4 §3): `fill-box` is the content
    /// box, and `stroke-box` and `view-box` are the border box.
    fn coord_box(&self, reference: Option<sm::ClipShapeReferenceBox>) -> Rect {
        use sm::ClipShapeReferenceBox as B;
        match reference {
            Some(B::ContentBox | B::FillBox) => self.content_box(),
            Some(B::PaddingBox) => self.padding_box(),
            Some(B::BorderBox | B::MarginBox | B::StrokeBox | B::ViewBox) | None => {
                self.border_box()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn inset(&self, edges: &EdgeSizes) -> Rect {
        Rect {
            x: self.x + edges.left,
            y: self.y + edges.top,
            width: (self.width - edges.left - edges.right).max(0.0),
            height: (self.height - edges.top - edges.bottom).max(0.0),
        }
    }

    fn right(&self) -> f64 {
        self.x + self.width
    }

    fn bottom(&self) -> f64 {
        self.y + self.height
    }
}

const NO_CONTAINER: &str = "offsetPath: the containing block is not in this layout";

/// What the offset transform reads from the element.
pub(crate) struct MotionInput<'a> {
    pub values: &'a std::collections::BTreeMap<sm::StyleProperty, sm::StyleValue>,
    pub lengths: &'a dyn Fn(&sm::StyleValue, f64) -> Option<f64>,
    pub node: &'a BoxNode,
    /// `None` when the containing block is not in this layout.
    pub container: Option<&'a Container>,
    /// The transform origin in border-box coordinates, which `offset-anchor: auto` is.
    pub origin: (f64, f64),
}

/// Whether the element has an offset path at all (CSS Motion Path 1 §2.1).
pub(crate) fn has_path(
    values: &std::collections::BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> bool {
    match values.get(&sm::StyleProperty::OffsetPath) {
        None => false,
        Some(sm::StyleValue::Keyword { value }) => value != "none",
        Some(_) => true,
    }
}

/// The offset transform in the element's border-box coordinates, or `None` without a path.
pub(crate) fn offset_matrix(input: &MotionInput<'_>) -> Result<Option<Matrix4>, String> {
    let clip = match input.values.get(&sm::StyleProperty::OffsetPath) {
        None => return Ok(None),
        Some(sm::StyleValue::Keyword { value }) if value == "none" => return Ok(None),
        Some(sm::StyleValue::ClipShape { clips }) if clips.len() == 1 => &clips[0],
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            return Err(format!("offsetPath: {reason}"));
        }
        Some(_) => return Err("offsetPath: the value is not a path".into()),
    };
    let node = input.node;
    let on_path = |path: &Path| -> Result<_, String> {
        let length = path.length();
        let distance = distance(input, length)?;
        Ok(path.at(if !path.closed {
            distance.clamp(0.0, length)
        } else if length > 0.0 {
            distance.rem_euclid(length)
        } else {
            0.0
        }))
    };
    let (point, direction) = if let sm::ClipShape::Path(path) = &clip.shape {
        // CSS Motion Path 1 §2.1: `path()` starts where the box is without the offset. The
        // coordinate box and `offsetPosition` do not move it.
        on_path(&Path::from_segments(&path.path.segments, (node.x, node.y))?)?
    } else {
        let reference = input
            .container
            .ok_or(NO_CONTAINER)?
            .coord_box(clip.reference_box);
        let start = starting_position(input, reference)?;
        match &clip.shape {
            sm::ClipShape::Ray(ray) => ray_point(input, &ray.ray, reference, start)?,
            shape => on_path(&shape_path(input, shape, reference, start)?)?,
        }
    };
    let rotation = rotation(input, direction)?;
    let anchor = anchor(input)?;
    let matrix = multiply(
        &multiply(
            &translation(point.0 - node.x, point.1 - node.y, 0.0),
            &rotation_matrix(rotation),
        ),
        &translation(-anchor.0, -anchor.1, 0.0),
    );
    Ok(Some(matrix))
}

fn rotation_matrix(degrees: f64) -> Matrix4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut m = crate::transform::IDENTITY;
    m[0][0] = cos;
    m[0][1] = -sin;
    m[1][0] = sin;
    m[1][1] = cos;
    m
}

/// The offset starting position (CSS Motion Path 1 §2.3) in page coordinates, or `None`
/// for `normal`. Its lengths count in the box the path is laid in. CSS has its keywords only
/// for both axes at once; an axis alone at its initial `normal` is the middle, where `normal`
/// starts every path but a `ray()`.
fn starting_position(
    input: &MotionInput<'_>,
    reference: Rect,
) -> Result<Option<(f64, f64)>, String> {
    let x = input.values.get(&sm::StyleProperty::OffsetPositionX);
    let y = input.values.get(&sm::StyleProperty::OffsetPositionY);
    fn word(value: Option<&sm::StyleValue>) -> Option<&str> {
        match value {
            None => Some("normal"),
            Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
            Some(_) => None,
        }
    }
    match (word(x), word(y)) {
        (Some("normal"), Some("normal")) => return Ok(None),
        (Some("auto"), Some("auto")) => return Ok(Some((input.node.x, input.node.y))),
        (None | Some("normal"), None | Some("normal")) => {}
        _ => return Err("offsetPosition: the axes disagree".into()),
    }
    let resolve = |value: Option<&sm::StyleValue>, basis: f64, name: &str| {
        if word(value) == Some("normal") {
            return Ok(basis / 2.0);
        }
        value
            .and_then(|value| (input.lengths)(value, basis))
            .ok_or_else(|| format!("{name}: length is unresolved"))
    };
    Ok(Some((
        reference.x + resolve(x, reference.width, "offsetPositionX")?,
        reference.y + resolve(y, reference.height, "offsetPositionY")?,
    )))
}

/// The used offset distance before closing or clamping, with percentages of `length`.
fn distance(input: &MotionInput<'_>, length: f64) -> Result<f64, String> {
    match input.values.get(&sm::StyleProperty::OffsetDistance) {
        None => Ok(0.0),
        Some(value) => (input.lengths)(value, length)
            .ok_or_else(|| "offsetDistance: length is unresolved".into()),
    }
}

/// The rotation in degrees, clockwise (CSS Motion Path 1 §2.5). `direction` is the path
/// direction at the offset position.
fn rotation(input: &MotionInput<'_>, direction: f64) -> Result<f64, String> {
    rotation_of(input.values, direction)
}

/// The rotation that `values` give at a path direction of `direction`.
fn rotation_of(
    values: &std::collections::BTreeMap<sm::StyleProperty, sm::StyleValue>,
    direction: f64,
) -> Result<f64, String> {
    let angle = match values.get(&sm::StyleProperty::OffsetRotateAngle) {
        None => 0.0,
        Some(sm::StyleValue::Number { value }) => *value,
        Some(_) => return Err("offsetRotateAngle: angle is unresolved".into()),
    };
    let mode = match values.get(&sm::StyleProperty::OffsetRotateMode) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
        _ => None,
    };
    match mode {
        None | Some("auto") => Ok(direction + angle),
        Some("reverse") => Ok(direction + 180.0 + angle),
        Some("fixed") => Ok(angle),
        Some(other) => Err(format!("offsetRotateMode: unknown mode {other}")),
    }
}

/// The anchor point in border-box coordinates (CSS Motion Path 1 §2.4). An axis at its
/// initial `auto` is the transform origin's.
fn anchor(input: &MotionInput<'_>) -> Result<(f64, f64), String> {
    let x = input.values.get(&sm::StyleProperty::OffsetAnchorX);
    let y = input.values.get(&sm::StyleProperty::OffsetAnchorY);
    let resolve = |value: Option<&sm::StyleValue>, basis: f64, origin: f64, name: &str| {
        let Some(value) = value else {
            return Ok(origin);
        };
        if matches!(value, sm::StyleValue::Keyword { value } if value == "auto") {
            return Ok(origin);
        }
        (input.lengths)(value, basis).ok_or_else(|| format!("{name}: length is unresolved"))
    };
    let (width, height) = (input.node.width, input.node.height);
    Ok((
        resolve(x, width, input.origin.0, "offsetAnchorX")?,
        resolve(y, height, input.origin.1, "offsetAnchorY")?,
    ))
}

/// The point and direction of a `ray()` path (CSS Motion Path 1 §2.1.1).
fn ray_point(
    input: &MotionInput<'_>,
    ray: &sm::ClipShapeRayShape,
    reference: Rect,
    start: Option<(f64, f64)>,
) -> Result<((f64, f64), f64), String> {
    let start = match &ray.center {
        Some(center) => center_point(input, center, reference)?,
        None => start.unwrap_or((
            reference.x + reference.width / 2.0,
            reference.y + reference.height / 2.0,
        )),
    };
    let (sin, cos) = ray.angle.to_radians().sin_cos();
    let (dx, dy) = (sin, -cos);
    let sides = [
        (start.0 - reference.x).abs(),
        (reference.right() - start.0).abs(),
        (start.1 - reference.y).abs(),
        (reference.bottom() - start.1).abs(),
    ];
    let corners = [
        (reference.x, reference.y),
        (reference.right(), reference.y),
        (reference.right(), reference.bottom()),
        (reference.x, reference.bottom()),
    ]
    .map(|(x, y)| (x - start.0).hypot(y - start.1));
    let fold = |values: &[f64], pick: fn(f64, f64) -> f64| {
        values.iter().copied().reduce(pick).unwrap_or(0.0)
    };
    let mut length = match ray.size.unwrap_or(sm::ClipShapeRaySize::ClosestSide) {
        sm::ClipShapeRaySize::ClosestSide => fold(&sides, f64::min),
        sm::ClipShapeRaySize::FarthestSide => fold(&sides, f64::max),
        sm::ClipShapeRaySize::ClosestCorner => fold(&corners, f64::min),
        sm::ClipShapeRaySize::FarthestCorner => fold(&corners, f64::max),
        sm::ClipShapeRaySize::Sides => sides_distance(start, (dx, dy), reference),
    };
    if ray.contain {
        length = (length - input.node.width.max(input.node.height) / 2.0).max(0.0);
    }
    let distance = distance(input, length)?;
    // A bearing of 0 points up; the path direction measured from the x axis is 90° less.
    Ok((
        (start.0 + distance * dx, start.1 + distance * dy),
        ray.angle - 90.0,
    ))
}

/// The distance from `start` along `direction` to where it leaves `rect`; zero on or
/// outside its boundary.
fn sides_distance(start: (f64, f64), direction: (f64, f64), rect: Rect) -> f64 {
    let inside =
        start.0 > rect.x && start.0 < rect.right() && start.1 > rect.y && start.1 < rect.bottom();
    if !inside {
        return 0.0;
    }
    let axis = |position: f64, step: f64, low: f64, high: f64| {
        if step > 0.0 {
            (high - position) / step
        } else if step < 0.0 {
            (low - position) / step
        } else {
            f64::INFINITY
        }
    };
    axis(start.0, direction.0, rect.x, rect.right()).min(axis(
        start.1,
        direction.1,
        rect.y,
        rect.bottom(),
    ))
}

fn center_point(
    input: &MotionInput<'_>,
    center: &sm::ClipShapeCenter,
    rect: Rect,
) -> Result<(f64, f64), String> {
    let axis = |axis: &sm::ClipShapeCenterAxis, size: f64| -> Result<f64, String> {
        let offset = match &axis.offset {
            None => 0.0,
            Some(length) => length_px(input, length, size)?,
        };
        Ok(axis.alignment * size + offset)
    };
    Ok((
        rect.x + axis(&center.x, rect.width)?,
        rect.y + axis(&center.y, rect.height)?,
    ))
}

fn length_px(input: &MotionInput<'_>, length: &sm::LengthSum, basis: f64) -> Result<f64, String> {
    length
        .resolve(|term| {
            (input.lengths)(
                &sm::StyleValue::Length {
                    value: term.value,
                    unit: term.unit,
                },
                basis,
            )
        })
        .ok_or_else(|| "offsetPath: a shape length is unresolved".into())
}

/// The equivalent path of a basic shape (CSS Motion Path 1 §3) in page coordinates.
fn shape_path(
    input: &MotionInput<'_>,
    shape: &sm::ClipShape,
    reference: Rect,
    start: Option<(f64, f64)>,
) -> Result<Path, String> {
    let (w, h) = (reference.width, reference.height);
    // Basic shapes that take `at <position>` and omit it use the offset starting
    // position when the element has one.
    let center = |given: Option<&sm::ClipShapeCenter>| -> Result<(f64, f64), String> {
        match (given, start) {
            (Some(center), _) => center_point(input, center, reference),
            (None, Some(start)) => Ok(start),
            (None, None) => Ok((reference.x + w / 2.0, reference.y + h / 2.0)),
        }
    };
    let extent = |radius: Option<&sm::ClipShapeRadius>,
                  center: f64,
                  low: f64,
                  high: f64,
                  basis: f64|
     -> Result<f64, String> {
        match radius {
            None | Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::ClosestSide)) => {
                Ok((center - low).abs().min((high - center).abs()))
            }
            Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::FarthestSide)) => {
                Ok((center - low).abs().max((high - center).abs()))
            }
            Some(sm::ClipShapeRadius::Length(length)) => length_px(input, length, basis),
        }
    };
    match shape {
        sm::ClipShape::Path(_) => Err("offsetPath: path() does not use a reference box".into()),
        sm::ClipShape::BoxPath(_) => Err("offsetPath: shape() is not modeled as a path".into()),
        sm::ClipShape::Circle(circle) => {
            let (cx, cy) = center(circle.circle.center.as_ref())?;
            // CSS Shapes 1 §3.1: closest-side of a circle takes the nearest of all sides.
            let radius = match circle.circle.radius.as_ref() {
                Some(sm::ClipShapeRadius::Length(length)) => {
                    length_px(input, length, (w * w + h * h).sqrt() / 2f64.sqrt())?
                }
                other => {
                    let horizontal = extent(other, cx, reference.x, reference.right(), w)?;
                    let vertical = extent(other, cy, reference.y, reference.bottom(), h)?;
                    if matches!(
                        other,
                        Some(sm::ClipShapeRadius::Extent(
                            sm::ClipShapeRadialExtent::FarthestSide
                        ))
                    ) {
                        horizontal.max(vertical)
                    } else {
                        horizontal.min(vertical)
                    }
                }
            };
            Ok(Path::ellipse((cx, cy), radius, radius))
        }
        sm::ClipShape::Ellipse(ellipse) => {
            let (cx, cy) = center(ellipse.ellipse.center.as_ref())?;
            let rx = extent(
                ellipse.ellipse.radius_x.as_ref(),
                cx,
                reference.x,
                reference.right(),
                w,
            )?;
            let ry = extent(
                ellipse.ellipse.radius_y.as_ref(),
                cy,
                reference.y,
                reference.bottom(),
                h,
            )?;
            Ok(Path::ellipse((cx, cy), rx, ry))
        }
        sm::ClipShape::Inset(inset) => {
            let i = &inset.inset;
            let rect = Rect {
                x: reference.x + length_px(input, &i.left, w)?,
                y: reference.y + length_px(input, &i.top, h)?,
                width: w - length_px(input, &i.left, w)? - length_px(input, &i.right, w)?,
                height: h - length_px(input, &i.top, h)? - length_px(input, &i.bottom, h)?,
            };
            let radii = corners(input, i.round.as_ref(), w, h)?;
            Ok(Path::rounded_rect(rect, radii))
        }
        sm::ClipShape::Xywh(xywh) => {
            let r = &xywh.xywh;
            let rect = Rect {
                x: reference.x + length_px(input, &r.x, w)?,
                y: reference.y + length_px(input, &r.y, h)?,
                width: length_px(input, &r.width, w)?,
                height: length_px(input, &r.height, h)?,
            };
            let radii = corners(input, r.round.as_ref(), w, h)?;
            Ok(Path::rounded_rect(rect, radii))
        }
        sm::ClipShape::Rect(rect) => {
            let r = &rect.rect;
            let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
                sm::ClipShapeRectEdge::Auto(_) => Ok(auto),
                sm::ClipShapeRectEdge::Length(length) => length_px(input, length, basis),
            };
            let top = edge(&r.top, h, 0.0)?;
            let right = edge(&r.right, w, w)?;
            let bottom = edge(&r.bottom, h, h)?;
            let left = edge(&r.left, w, 0.0)?;
            // CSS Shapes 1 §3.1: an edge past its opposite is clamped to it.
            let rect = Rect {
                x: reference.x + left,
                y: reference.y + top,
                width: (right.max(left) - left).max(0.0),
                height: (bottom.max(top) - top).max(0.0),
            };
            let radii = corners(input, r.round.as_ref(), w, h)?;
            Ok(Path::rounded_rect(rect, radii))
        }
        sm::ClipShape::Polygon(polygon) => {
            if polygon
                .polygon
                .round
                .as_ref()
                .is_some_and(|round| !round.is_zero())
            {
                return Err("offsetPath: a rounded polygon is not modeled".into());
            }
            let mut points = Vec::new();
            for point in &polygon.polygon.points {
                points.push((
                    reference.x + length_px(input, &point.x, w)?,
                    reference.y + length_px(input, &point.y, h)?,
                ));
            }
            Ok(Path::polygon(&points))
        }
        sm::ClipShape::Box(_) => {
            let radii = container_radii(input, reference)?;
            Ok(Path::rounded_rect(reference, radii))
        }
        sm::ClipShape::Ray(_) => Err("offsetPath: a ray is not a shape".into()),
    }
}

/// Corner radii `[(x, y); 4]` in border-radius order, scaled down where adjacent radii
/// overlap (CSS Backgrounds 3 §5.5).
fn corners(
    input: &MotionInput<'_>,
    round: Option<&sm::ClipShapeCorners>,
    width: f64,
    height: f64,
) -> Result<[(f64, f64); 4], String> {
    let Some(round) = round else {
        return Ok([(0.0, 0.0); 4]);
    };
    let mut radii = [(0.0, 0.0); 4];
    for (slot, corner) in radii.iter_mut().zip([
        &round.top_left,
        &round.top_right,
        &round.bottom_right,
        &round.bottom_left,
    ]) {
        *slot = (
            length_px(input, &corner.x, width)?.max(0.0),
            length_px(input, &corner.y, height)?.max(0.0),
        );
    }
    Ok(radii)
}

/// The border radii of the element that establishes the containing block, against the
/// reference box: `inset(0 round X)` of CSS Motion Path 1 §2.1.
fn container_radii(input: &MotionInput<'_>, reference: Rect) -> Result<[(f64, f64); 4], String> {
    let radii = match input.container.map(|container| &container.radii) {
        Some(Ok(Some(radii))) => radii,
        Some(Ok(None)) => return Ok([(0.0, 0.0); 4]),
        Some(Err(problem)) => return Err(problem.clone()),
        None => return Err(NO_CONTAINER.into()),
    };
    let sides = (reference.width, reference.height);
    radii
        .resolve(sides, |value, side| (input.lengths)(value, side))
        .ok_or_else(|| "offsetPath: a border radius of the containing block is unresolved".into())
}

/// One measurable piece of a path, in page coordinates.
#[derive(Clone, Debug)]
enum Piece {
    Line((f64, f64), (f64, f64)),
    Cubic([(f64, f64); 4]),
    Quadratic([(f64, f64); 3]),
    /// An elliptical arc in center form: `angle` runs from `start` by `sweep` radians and the
    /// ellipse axes are turned by `phi`.
    Arc {
        center: (f64, f64),
        rx: f64,
        ry: f64,
        phi: f64,
        start: f64,
        sweep: f64,
    },
}

impl Piece {
    fn point(&self, t: f64) -> (f64, f64) {
        match self {
            Piece::Line(a, b) => (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
            Piece::Cubic([p0, p1, p2, p3]) => {
                let u = 1.0 - t;
                let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                (
                    a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                    a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
                )
            }
            Piece::Quadratic([p0, p1, p2]) => {
                let u = 1.0 - t;
                let (a, b, c) = (u * u, 2.0 * u * t, t * t);
                (
                    a * p0.0 + b * p1.0 + c * p2.0,
                    a * p0.1 + b * p1.1 + c * p2.1,
                )
            }
            Piece::Arc {
                center,
                rx,
                ry,
                phi,
                start,
                sweep,
            } => {
                let angle = start + sweep * t;
                let (x, y) = (rx * angle.cos(), ry * angle.sin());
                let (sin, cos) = phi.sin_cos();
                (center.0 + cos * x - sin * y, center.1 + sin * x + cos * y)
            }
        }
    }

    fn derivative(&self, t: f64) -> (f64, f64) {
        match self {
            Piece::Line(a, b) => (b.0 - a.0, b.1 - a.1),
            Piece::Cubic([p0, p1, p2, p3]) => {
                let u = 1.0 - t;
                let (a, b, c) = (3.0 * u * u, 6.0 * u * t, 3.0 * t * t);
                (
                    a * (p1.0 - p0.0) + b * (p2.0 - p1.0) + c * (p3.0 - p2.0),
                    a * (p1.1 - p0.1) + b * (p2.1 - p1.1) + c * (p3.1 - p2.1),
                )
            }
            Piece::Quadratic([p0, p1, p2]) => {
                let u = 1.0 - t;
                (
                    2.0 * u * (p1.0 - p0.0) + 2.0 * t * (p2.0 - p1.0),
                    2.0 * u * (p1.1 - p0.1) + 2.0 * t * (p2.1 - p1.1),
                )
            }
            Piece::Arc {
                rx,
                ry,
                phi,
                start,
                sweep,
                ..
            } => {
                let angle = start + sweep * t;
                let (x, y) = (-rx * angle.sin() * sweep, ry * angle.cos() * sweep);
                let (sin, cos) = phi.sin_cos();
                (cos * x - sin * y, sin * x + cos * y)
            }
        }
    }

    /// The length of the piece from `0` to `t`.
    fn length_to(&self, t: f64) -> f64 {
        match self {
            Piece::Line(a, b) => (b.0 - a.0).hypot(b.1 - a.1) * t,
            Piece::Arc { rx, ry, sweep, .. } if rx == ry => rx * sweep.abs() * t,
            Piece::Cubic(_) | Piece::Quadratic(_) | Piece::Arc { .. } => gauss_legendre(
                |s| {
                    let (dx, dy) = self.derivative(s);
                    dx.hypot(dy)
                },
                t,
            ),
        }
    }

    /// The parameter at `distance` from the start of the piece.
    fn parameter_at(&self, distance: f64, length: f64) -> f64 {
        if length <= 0.0 {
            return 0.0;
        }
        match self {
            Piece::Line(..) => distance / length,
            Piece::Arc { rx, ry, .. } if rx == ry => distance / length,
            Piece::Cubic(_) | Piece::Quadratic(_) | Piece::Arc { .. } => {
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..48 {
                    let middle = (low + high) / 2.0;
                    if self.length_to(middle) < distance {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                (low + high) / 2.0
            }
        }
    }
}

/// The integral of `f` from 0 to `t`: 8-point Gauss–Legendre rule on 32 sub-intervals.
fn gauss_legendre(f: impl Fn(f64) -> f64, t: f64) -> f64 {
    const NODES: [(f64, f64); 4] = [
        (0.183_434_642_495_649_8, 0.362_683_783_378_362),
        (0.525_532_409_916_329, 0.313_706_645_877_887_3),
        (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
        (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
    ];
    const STEPS: usize = 32;
    let step = t / STEPS as f64;
    let mut sum = 0.0;
    for index in 0..STEPS {
        let middle = step * (index as f64 + 0.5);
        let half = step / 2.0;
        for (node, weight) in NODES {
            sum += weight * (f(middle - half * node) + f(middle + half * node));
        }
    }
    sum * step / 2.0
}

/// A path as measured pieces.
struct Path {
    pieces: Vec<(Piece, f64)>,
    /// Whether the last command closes the path, which makes it a closed loop.
    closed: bool,
    /// The start point, for a path of no length.
    origin: (f64, f64),
}

impl Path {
    fn new(pieces: Vec<Piece>, closed: bool, origin: (f64, f64)) -> Self {
        let pieces = pieces
            .into_iter()
            .map(|piece| {
                let length = piece.length_to(1.0);
                (piece, length)
            })
            .collect();
        Path {
            pieces,
            closed,
            origin,
        }
    }

    fn length(&self) -> f64 {
        self.pieces.iter().map(|(_, length)| length).sum()
    }

    /// The point at `distance` and the path direction there in degrees from the x axis
    /// (SVG 2 §9.4). A point where two pieces meet takes the direction of the later one.
    fn at(&self, distance: f64) -> ((f64, f64), f64) {
        let mut left = distance;
        let usable: Vec<&(Piece, f64)> = self
            .pieces
            .iter()
            .filter(|(_, length)| *length > 0.0)
            .collect();
        let Some(last) = usable.last() else {
            return (self.origin, 0.0);
        };
        for (index, (piece, length)) in usable.iter().enumerate() {
            if left < *length || index + 1 == usable.len() {
                let t = piece.parameter_at(left.min(*length), *length);
                return (piece.point(t), direction(piece, t));
            }
            left -= length;
        }
        (last.0.point(1.0), direction(&last.0, 1.0))
    }

    fn from_segments(segments: &[sm::PathSegment], from: (f64, f64)) -> Result<Path, String> {
        let shift = |x: f64, y: f64| (from.0 + x, from.1 + y);
        let mut pieces = Vec::new();
        let mut current = shift(0.0, 0.0);
        let mut start = current;
        let origin = match segments.first() {
            Some(sm::PathSegment::Move { x, y }) => shift(*x, *y),
            _ => current,
        };
        for segment in segments {
            match *segment {
                sm::PathSegment::Move { x, y } => {
                    current = shift(x, y);
                    start = current;
                }
                sm::PathSegment::Line { x, y } => {
                    let next = shift(x, y);
                    pieces.push(Piece::Line(current, next));
                    current = next;
                }
                sm::PathSegment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    let next = shift(x, y);
                    pieces.push(Piece::Cubic([current, shift(x1, y1), shift(x2, y2), next]));
                    current = next;
                }
                sm::PathSegment::Quadratic { x1, y1, x, y } => {
                    let next = shift(x, y);
                    pieces.push(Piece::Quadratic([current, shift(x1, y1), next]));
                    current = next;
                }
                sm::PathSegment::Arc {
                    rx,
                    ry,
                    rotation,
                    large_arc,
                    sweep,
                    x,
                    y,
                } => {
                    let next = shift(x, y);
                    pieces.push(endpoint_arc(
                        current, next, rx, ry, rotation, large_arc, sweep,
                    ));
                    current = next;
                }
                sm::PathSegment::Close => {
                    pieces.push(Piece::Line(current, start));
                    current = start;
                }
            }
        }
        let closed = matches!(segments.last(), Some(sm::PathSegment::Close));
        Ok(Path::new(pieces, closed, origin))
    }

    /// A circle or ellipse from its rightmost point, clockwise in four quarters.
    fn ellipse(center: (f64, f64), rx: f64, ry: f64) -> Path {
        let pieces = (0..4)
            .map(|quarter| Piece::Arc {
                center,
                rx,
                ry,
                phi: 0.0,
                start: f64::from(quarter) * PI / 2.0,
                sweep: PI / 2.0,
            })
            .collect();
        Path::new(pieces, true, (center.0 + rx, center.1))
    }

    /// A rectangle from the left end of its top edge, clockwise, with elliptical corners.
    fn rounded_rect(rect: Rect, radii: [(f64, f64); 4]) -> Path {
        let radii = scale_radii(radii, rect.width, rect.height);
        let [tl, tr, br, bl] = radii;
        let (l, t, r, b) = (rect.x, rect.y, rect.right(), rect.bottom());
        let corner = |center: (f64, f64), radius: (f64, f64), start: f64| Piece::Arc {
            center,
            rx: radius.0,
            ry: radius.1,
            phi: 0.0,
            start,
            sweep: PI / 2.0,
        };
        let pieces = vec![
            Piece::Line((l + tl.0, t), (r - tr.0, t)),
            corner((r - tr.0, t + tr.1), tr, -PI / 2.0),
            Piece::Line((r, t + tr.1), (r, b - br.1)),
            corner((r - br.0, b - br.1), br, 0.0),
            Piece::Line((r - br.0, b), (l + bl.0, b)),
            corner((l + bl.0, b - bl.1), bl, PI / 2.0),
            Piece::Line((l, b - bl.1), (l, t + tl.1)),
            corner((l + tl.0, t + tl.1), tl, PI),
        ];
        Path::new(pieces, true, (l + tl.0, t))
    }

    fn polygon(points: &[(f64, f64)]) -> Path {
        let pieces = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| Piece::Line(*a, *b))
            .collect();
        Path::new(pieces, true, points.first().copied().unwrap_or((0.0, 0.0)))
    }
}

/// CSS Backgrounds 3 §5.5: all radii shrink by one factor when two on a side overlap.
pub(crate) fn scale_radii(radii: [(f64, f64); 4], width: f64, height: f64) -> [(f64, f64); 4] {
    let [tl, tr, br, bl] = radii;
    let mut factor: f64 = 1.0;
    for (sum, side) in [
        (tl.0 + tr.0, width),
        (bl.0 + br.0, width),
        (tl.1 + bl.1, height),
        (tr.1 + br.1, height),
    ] {
        if sum > 0.0 {
            factor = factor.min(side / sum);
        }
    }
    radii.map(|(x, y)| (x * factor, y * factor))
}

fn direction(piece: &Piece, t: f64) -> f64 {
    let (dx, dy) = piece.derivative(t);
    if dx.hypot(dy) > 1e-12 {
        return dy.atan2(dx).to_degrees();
    }
    // A curve whose control point sits on its end has no derivative there; the chord
    // toward the nearest other point has its direction.
    let other = if t < 0.5 {
        piece.point((t + 1e-6).min(1.0))
    } else {
        piece.point((t - 1e-6).max(0.0))
    };
    let here = piece.point(t);
    let (dx, dy) = if t < 0.5 {
        (other.0 - here.0, other.1 - here.1)
    } else {
        (here.0 - other.0, here.1 - other.1)
    };
    dy.atan2(dx).to_degrees()
}

/// An SVG endpoint arc in center form (SVG 2 §B.2.4), with out-of-range radii scaled up.
fn endpoint_arc(
    from: (f64, f64),
    to: (f64, f64),
    rx: f64,
    ry: f64,
    rotation: f64,
    large_arc: bool,
    sweep: bool,
) -> Piece {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        return Piece::Line(from, to);
    }
    let phi = rotation.to_radians();
    let (sin, cos) = phi.sin_cos();
    let (hx, hy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let x1 = cos * hx + sin * hy;
    let y1 = -sin * hx + cos * hy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut factor = if denominator == 0.0 {
        0.0
    } else {
        (numerator / denominator).max(0.0).sqrt()
    };
    if large_arc == sweep {
        factor = -factor;
    }
    let cx1 = factor * rx * y1 / ry;
    let cy1 = -factor * ry * x1 / rx;
    let center = (
        cos * cx1 - sin * cy1 + (from.0 + to.0) / 2.0,
        sin * cx1 + cos * cy1 + (from.1 + to.1) / 2.0,
    );
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let start = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= 2.0 * PI;
    } else if sweep && delta < 0.0 {
        delta += 2.0 * PI;
    }
    Piece::Arc {
        center,
        rx,
        ry,
        phi,
        start,
        sweep: delta,
    }
}

/// The edges of an SVG path's filled area as straight segments in reference-box pixels,
/// shifted by `origin`. Every subpath is closed, as filling closes it (SVG 2 §13.1), and
/// curves and arcs are flattened to chords at most a quarter pixel from the curve for
/// shapes up to a few hundred pixels.
pub(crate) fn path_outline(
    segments: &[sm::PathSegment],
    origin: (f64, f64),
) -> Vec<((f64, f64), (f64, f64))> {
    let mut edges = Vec::new();
    let mut subpath: Vec<sm::PathSegment> = Vec::new();
    let mut flush = |subpath: &mut Vec<sm::PathSegment>| {
        if !matches!(subpath.last(), None | Some(sm::PathSegment::Close)) {
            subpath.push(sm::PathSegment::Close);
        }
        if let Ok(path) = Path::from_segments(subpath, origin) {
            for (piece, _) in &path.pieces {
                let steps = match piece {
                    Piece::Line(..) => 1,
                    Piece::Cubic(_) | Piece::Quadratic(_) | Piece::Arc { .. } => 64,
                };
                let mut last = piece.point(0.0);
                for step in 1..=steps {
                    let next = piece.point(f64::from(step) / f64::from(steps));
                    edges.push((last, next));
                    last = next;
                }
            }
        }
        subpath.clear();
    };
    for segment in segments {
        if matches!(segment, sm::PathSegment::Move { .. }) && !subpath.is_empty() {
            flush(&mut subpath);
        }
        subpath.push(segment.clone());
    }
    if !subpath.is_empty() {
        flush(&mut subpath);
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_circle_runs_clockwise_from_its_rightmost_point() {
        let path = Path::ellipse((0.0, 0.0), 10.0, 10.0);
        assert!(close(path.length(), 20.0 * PI));
        let (point, direction) = path.at(0.0);
        assert!(close(point.0, 10.0) && close(point.1, 0.0));
        // Clockwise on screen: downward first.
        assert!(close(direction, 90.0));
        let (point, _) = path.at(5.0 * PI);
        assert!(close(point.0, 0.0) && close(point.1, 10.0));
    }

    #[test]
    fn an_ellipse_is_measured_by_quadrature() {
        // Ramanujan's second approximation is exact to 1e-9 here.
        let (a, b) = (30.0_f64, 10.0_f64);
        let h = ((a - b) / (a + b)).powi(2);
        let expected = PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()));
        let path = Path::ellipse((0.0, 0.0), a, b);
        assert!((path.length() - expected).abs() < 1e-3, "{}", path.length());
    }

    #[test]
    fn a_rounded_rectangle_starts_after_its_top_left_corner() {
        let path = Path::rounded_rect(rect(0.0, 0.0, 100.0, 50.0), [(10.0, 10.0); 4]);
        assert!(close(path.length(), 2.0 * 80.0 + 2.0 * 30.0 + 20.0 * PI));
        let (point, direction) = path.at(0.0);
        assert!(close(point.0, 10.0) && close(point.1, 0.0) && close(direction, 0.0));
    }

    #[test]
    fn a_cubic_line_has_its_chord_length() {
        let piece = Piece::Cubic([(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)]);
        assert!(close(piece.length_to(1.0), 30.0));
        let t = piece.parameter_at(15.0, 30.0);
        assert!(close(piece.point(t).0, 15.0));
    }

    #[test]
    fn an_endpoint_arc_finds_its_center() {
        let Piece::Arc {
            center, rx, sweep, ..
        } = endpoint_arc((0.0, 0.0), (20.0, 0.0), 10.0, 10.0, 0.0, false, true)
        else {
            panic!("arc");
        };
        assert!(close(center.0, 10.0) && close(center.1, 0.0) && close(rx, 10.0));
        assert!(close(sweep, PI));
        // Radii too small for the chord grow to fit it.
        let Piece::Arc { rx, .. } =
            endpoint_arc((0.0, 0.0), (40.0, 0.0), 10.0, 10.0, 0.0, false, true)
        else {
            panic!("arc");
        };
        assert!(close(rx, 20.0));
    }

    #[test]
    fn sides_measure_to_the_box_edge() {
        let r = rect(0.0, 0.0, 100.0, 50.0);
        assert!(close(sides_distance((50.0, 25.0), (1.0, 0.0), r), 50.0));
        assert!(close(sides_distance((50.0, 25.0), (0.0, -1.0), r), 25.0));
        assert!(close(sides_distance((0.0, 25.0), (1.0, 0.0), r), 0.0));
    }

    #[test]
    fn overlapping_radii_shrink_together() {
        let radii = scale_radii(
            [(80.0, 10.0), (80.0, 10.0), (0.0, 0.0), (0.0, 0.0)],
            100.0,
            50.0,
        );
        assert!(close(radii[0].0, 50.0) && close(radii[0].1, 6.25));
    }
}

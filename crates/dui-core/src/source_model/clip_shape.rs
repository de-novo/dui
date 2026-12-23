//! Clip shapes.

use super::length_sum::LengthSum;
use super::number::{is_false, number};
use serde::{Deserialize, Serialize};

/// One clip shape applied to the painted output of an element. `reference_box` is the box
/// the shape is sized and positioned against; absent means the border box, which is the
/// CSS Masking 1 default and the only reference the legacy clip property uses. The SVG
/// boxes (`fillBox`, `strokeBox`, `viewBox`) exist for inputs that clip in user space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeClip {
    pub shape: ClipShape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_box: Option<ClipShapeReferenceBox>,
}

/// The element or SVG box a clip shape resolves against.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeReferenceBox {
    MarginBox,
    BorderBox,
    PaddingBox,
    ContentBox,
    FillBox,
    StrokeBox,
    ViewBox,
}

/// One basic clip shape (CSS Shapes 1 §3.1). Percentages resolve against the used
/// dimensions of the reference box; the coordinate origin is its top-left corner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShape {
    Inset(ClipShapeInset),
    Xywh(ClipShapeXywh),
    Rect(ClipShapeRect),
    Circle(ClipShapeCircle),
    Ellipse(ClipShapeEllipse),
    Polygon(ClipShapePolygon),
    Box(ClipShapeBox),
    /// `path()`: an SVG path in reference-box pixels.
    Path(ClipShapePath),
    /// `shape()` (CSS Shapes 2): a path in lengths and percentages of the reference box.
    BoxPath(super::ClipShapeBoxPath),
    /// `ray()` (CSS Motion Path 1 §2.1.1): a straight line from a start point. It is only
    /// valid as an offset path.
    Ray(ClipShapeRay),
}

/// The edges of a reference box used directly as the clip shape, including any corner
/// shaping the element's own border radius gives that box (CSS Masking 1 §5.1). The
/// clip entry's reference box is still the sizing reference for the rest of the value;
/// this shape carries the box it outlines because that box is the shape itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeBox {
    #[serde(rename = "box")]
    pub shaped_box: ClipShapeReferenceBox,
}

/// `inset()`: edge insets from the corresponding reference-box edges, with optional
/// rounded corners.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeInset {
    pub inset: ClipShapeInsets,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeInsets {
    pub top: LengthSum,
    pub right: LengthSum,
    pub bottom: LengthSum,
    pub left: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

/// `xywh()`: offsets from the top and left reference-box edges plus a size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeXywh {
    pub xywh: ClipShapeXywhRect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeXywhRect {
    pub x: LengthSum,
    pub y: LengthSum,
    pub width: LengthSum,
    pub height: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

/// `rect()`: rectangle edges as offsets from the top edge (top, bottom) or the left edge
/// (right, left) of the reference box. An `auto` edge coincides with the corresponding
/// reference-box edge. The legacy clip property uses the same offsets with lengths only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRect {
    pub rect: ClipShapeRectEdges,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRectEdges {
    pub top: ClipShapeRectEdge,
    pub right: ClipShapeRectEdge,
    pub bottom: ClipShapeRectEdge,
    pub left: ClipShapeRectEdge,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShapeRectEdge {
    Auto(ClipShapeRectAuto),
    Length(LengthSum),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRectAuto {
    Auto,
}

/// Corner radii in border-radius order. Each corner carries a horizontal and a vertical
/// radius; horizontal percentages resolve against the reference-box width and vertical
/// percentages against its height (CSS Backgrounds 3 §4.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCorners {
    pub top_left: ClipShapeCornerRadius,
    pub top_right: ClipShapeCornerRadius,
    pub bottom_right: ClipShapeCornerRadius,
    pub bottom_left: ClipShapeCornerRadius,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCornerRadius {
    pub x: LengthSum,
    pub y: LengthSum,
}

/// `circle()`: radius defaults to `closestSide` and the center to the reference-box
/// center when omitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCircle {
    pub circle: ClipShapeCircleShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCircleShape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// `ellipse()`: horizontal and vertical radii, defaulting to `closestSide` when omitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeEllipse {
    pub ellipse: ClipShapeEllipseShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeEllipseShape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_x: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_y: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// A circle or ellipse radius. A length percentage of a circle radius resolves against
/// the scaled diagonal `sqrt(width² + height²)/sqrt(2)` of the reference box; ellipse
/// radii resolve per axis. `closestSide`/`farthestSide` measure from the center to the
/// nearest or farthest reference-box side (CSS Images 4 §3.3 radial-size).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShapeRadius {
    Extent(ClipShapeRadialExtent),
    Length(LengthSum),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRadialExtent {
    ClosestSide,
    FarthestSide,
}

/// A point inside the reference box. `alignment` is the fraction of the box dimension
/// (0 start, 0.5 centre, 1 end), plus an optional signed length offset; this is the
/// `<position>` value reduced to a point, which has no extent of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCenter {
    pub x: ClipShapeCenterAxis,
    pub y: ClipShapeCenterAxis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCenterAxis {
    #[serde(serialize_with = "number")]
    pub alignment: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<LengthSum>,
}

/// `polygon()`: vertices in order, closed back to the first. `fillRule` is nonzero when
/// omitted; `round` is the vertex rounding length (CSS Shapes 1 §3.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePolygon {
    pub polygon: ClipShapePolygonShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePolygonShape {
    pub points: Vec<ClipShapePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_rule: Option<ClipShapeFillRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<LengthSum>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePoint {
    pub x: LengthSum,
    pub y: LengthSum,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeFillRule {
    Nonzero,
    Evenodd,
}

/// `path()` (CSS Shapes 1 §3.1): SVG 2 path data, normalized to absolute move, line,
/// cubic, quadratic, elliptical arc and close commands. Coordinates are pixels from the
/// top-left corner of the reference box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePath {
    pub path: ClipShapePathShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePathShape {
    pub segments: Vec<PathSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_rule: Option<ClipShapeFillRule>,
}

/// One absolute SVG 2 path command (SVG 2 §9.3). Horizontal and vertical lines are lines,
/// and smooth curves carry their reflected control point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PathSegment {
    Move {
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Line {
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Cubic {
        #[serde(serialize_with = "number")]
        x1: f64,
        #[serde(serialize_with = "number")]
        y1: f64,
        #[serde(serialize_with = "number")]
        x2: f64,
        #[serde(serialize_with = "number")]
        y2: f64,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Quadratic {
        #[serde(serialize_with = "number")]
        x1: f64,
        #[serde(serialize_with = "number")]
        y1: f64,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    /// An elliptical arc with SVG 2 §9.3.8 endpoint parameters; `rotation` is in degrees.
    Arc {
        #[serde(serialize_with = "number")]
        rx: f64,
        #[serde(serialize_with = "number")]
        ry: f64,
        #[serde(serialize_with = "number")]
        rotation: f64,
        /// `largeArc` as the schema writes it; `large_arc` is still read, the spelling
        /// written before 2026-12-23.
        #[serde(rename = "largeArc", alias = "large_arc")]
        large_arc: bool,
        sweep: bool,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Close,
}

/// The named numbers of one path command, for checks that every one is finite.
pub fn path_segment_numbers(segment: &PathSegment) -> Vec<(&'static str, f64)> {
    match *segment {
        PathSegment::Move { x, y } | PathSegment::Line { x, y } => vec![("x", x), ("y", y)],
        PathSegment::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => vec![
            ("x1", x1),
            ("y1", y1),
            ("x2", x2),
            ("y2", y2),
            ("x", x),
            ("y", y),
        ],
        PathSegment::Quadratic { x1, y1, x, y } => {
            vec![("x1", x1), ("y1", y1), ("x", x), ("y", y)]
        }
        PathSegment::Arc {
            rx,
            ry,
            rotation,
            x,
            y,
            ..
        } => vec![
            ("rx", rx),
            ("ry", ry),
            ("rotation", rotation),
            ("x", x),
            ("y", y),
        ],
        PathSegment::Close => Vec::new(),
    }
}

/// `ray()` (CSS Motion Path 1 §2.1.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRay {
    pub ray: ClipShapeRayShape,
}

/// `angle` is a bearing in degrees: 0 points up and positive turns clockwise. `size` is
/// the path length, `closestSide` when omitted. `contain` shortens the path so the box
/// stays inside. `center` is the start point in the containing block; when omitted the
/// start is the element's offset position, or the center when it has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRayShape {
    #[serde(serialize_with = "number")]
    pub angle: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ClipShapeRaySize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub contain: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// The length of a ray: the distance from its start to the closest or farthest side or
/// corner of the reference box, or to where it leaves the box (`sides`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRaySize {
    ClosestSide,
    ClosestCorner,
    FarthestSide,
    FarthestCorner,
    Sides,
}

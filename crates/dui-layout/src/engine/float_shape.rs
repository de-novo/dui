//! CSS Shapes 1 float areas: `wrapShape` (shape-outside) and `wrapShapeMargin`
//! (shape-margin).
//!
//! A float with a wrap shape shortens the line boxes beside it by the shape instead of its
//! margin box (CSS Shapes 1 §3). Each line uses the shape's farthest edge within the line's
//! own band, from its top to its bottom, and the area is clipped to the margin box (§3.1).
//!
//! The margin shapes follow measured Chrome behaviour:
//! - a circle or ellipse grows both radii by the margin;
//! - a rectangle grows every edge by the margin and every corner radius by the margin, so
//!   square corners become round;
//! - a polygon grows by the exact margin distance (the polygon swept by a disc);
//! - the box keywords use the element's border radii, resolved against that box, without
//!   shrinking them for the inner boxes.
//!
//! Chrome rasterizes `path()` shapes and its margin of a path does not follow the margin
//! distance, so a path with a margin stays unresolved; a path without one uses its exact
//! outline, which can differ from Chrome's raster by less than a pixel.
//!
//! An image or a gradient is read pixel by pixel in `float_image_shape`.

use std::{collections::BTreeMap, sync::Arc};

use dui_core::source_model as sm;

use super::{
    float_image_shape::{ImageBoxes, RasterArea},
    inline_align::layout_unit,
    output::{BoxNode, EdgeSizes},
};
use crate::{corner_radii::CornerRadii, style::LayoutEnvironment};

/// The wrap-shape styles of one floating element, resolved when its box is known.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WrapInput {
    value: sm::StyleValue,
    margin: Option<sm::StyleValue>,
    threshold: Option<sm::StyleValue>,
    radii: CornerRadii,
    square_corners: bool,
    default_image_rect: bool,
    env: LayoutEnvironment,
    font_size: f64,
}

const CORNER_SHAPES: [sm::StyleProperty; 4] = [
    sm::StyleProperty::CornerTopLeftShape,
    sm::StyleProperty::CornerTopRightShape,
    sm::StyleProperty::CornerBottomRightShape,
    sm::StyleProperty::CornerBottomLeftShape,
];

impl WrapInput {
    /// `None` when the element has no wrap shape.
    pub(super) fn of(
        values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Self> {
        let value = values.get(&sm::StyleProperty::WrapShape)?;
        if matches!(value, sm::StyleValue::Keyword { value } if value == "none") {
            return None;
        }
        Some(Self {
            value: value.clone(),
            margin: values.get(&sm::StyleProperty::WrapShapeMargin).cloned(),
            threshold: values
                .get(&sm::StyleProperty::WrapShapeImageThreshold)
                .cloned(),
            radii: CornerRadii::of(values),
            default_image_rect: !values.contains_key(&sm::StyleProperty::ReplacedContentPosition)
                && !values.contains_key(&sm::StyleProperty::ImageCrop)
                && values
                    .get(&sm::StyleProperty::ReplacedContentFit)
                    .is_none_or(
                        |fit| matches!(fit, sm::StyleValue::Keyword { value } if value == "fill"),
                    ),
            square_corners: CORNER_SHAPES.iter().all(|corner| match values.get(corner) {
                None => true,
                Some(sm::StyleValue::Number { value }) => *value == 1.0,
                Some(sm::StyleValue::Keyword { value }) => value == "round",
                Some(_) => false,
            }),
            env,
            font_size,
        })
    }

    fn length(&self, length: &sm::LengthSum, basis: f64) -> Result<f64, String> {
        crate::length_sum::px(length, self.env, self.font_size, basis)
            .filter(|value| value.is_finite())
            .ok_or_else(|| "wrapShape: a shape length is unresolved".to_owned())
    }

    /// The float area of the element in coordinates relative to its margin box.
    /// `containing_width` resolves a percentage `wrapShapeMargin` (CSS Shapes 1 §6.3).
    pub(super) fn resolve(
        &self,
        node: &BoxNode,
        margin: EdgeSizes,
        containing_width: Option<f64>,
    ) -> Result<FloatShape, String> {
        let clip = match &self.value {
            sm::StyleValue::ClipShape { clips } if clips.len() == 1 => Some(&clips[0]),
            sm::StyleValue::Image { .. } => None,
            sm::StyleValue::Unresolved { reason, .. } => return Err(reason.clone()),
            _ => return Err("wrapShape: the value is not a shape".to_owned()),
        };
        let shape_margin = match &self.margin {
            None => 0.0,
            Some(value) => {
                let percent = matches!(
                    value,
                    sm::StyleValue::Length {
                        unit: sm::LengthUnit::Percent,
                        ..
                    }
                );
                let basis = match (percent, containing_width) {
                    (true, None) => {
                        return Err(
                            "wrapShapeMargin: the containing block width is unknown".to_owned()
                        );
                    }
                    (_, basis) => basis.unwrap_or(0.0),
                };
                crate::style::value_length_px(value, self.env, self.font_size, basis)
                    .filter(|value| value.is_finite() && *value >= 0.0)
                    .ok_or_else(|| "wrapShapeMargin: the length is unresolved".to_owned())?
            }
        };
        let width = node.width + margin.left + margin.right;
        let height = node.height + margin.top + margin.bottom;
        let reference = |kind: Option<sm::ClipShapeReferenceBox>| -> Result<Rect, String> {
            use sm::ClipShapeReferenceBox as B;
            let border = Rect {
                x: margin.left,
                y: margin.top,
                width: node.width,
                height: node.height,
            };
            Ok(match kind {
                None | Some(B::MarginBox) => Rect {
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                },
                Some(B::BorderBox) => border,
                Some(B::PaddingBox) => border.inset(&node.border),
                Some(B::ContentBox) => border.inset(&node.border).inset(&node.padding),
                Some(B::FillBox | B::StrokeBox | B::ViewBox) => {
                    return Err("wrapShape: an SVG box is not a float shape box".to_owned());
                }
            })
        };
        let Some(clip) = clip else {
            let content = reference(Some(sm::ClipShapeReferenceBox::ContentBox))?;
            let boxes = ImageBoxes {
                content: (content.x, content.y, content.width, content.height),
                margin_box: (width, height),
            };
            return Ok(FloatShape {
                area: Area::Raster(Arc::new(self.raster(node, boxes, shape_margin)?)),
                margin: shape_margin,
                width,
                height,
            });
        };
        let area = self.area(&clip.shape, reference(clip.reference_box)?, &reference)?;
        let area = match (area, shape_margin > 0.0) {
            (Area::Edges(_), true) if matches!(clip.shape, sm::ClipShape::Path(_)) => {
                return Err(
                    "wrapShapeMargin: the margin of a path() shape is not modeled; Chrome rasterizes path shapes"
                        .to_owned(),
                );
            }
            (area, _) => area.grown(shape_margin),
        };
        Ok(FloatShape {
            area,
            margin: shape_margin,
            width,
            height,
        })
    }

    fn area(
        &self,
        shape: &sm::ClipShape,
        reference: Rect,
        boxes: &dyn Fn(Option<sm::ClipShapeReferenceBox>) -> Result<Rect, String>,
    ) -> Result<Area, String> {
        let area = ShapeArea {
            input: self,
            reference,
        };
        match shape {
            sm::ClipShape::Circle(circle) => area.circle(&circle.circle),
            sm::ClipShape::Ellipse(ellipse) => area.ellipse(&ellipse.ellipse),
            sm::ClipShape::Inset(inset) => area.inset(&inset.inset),
            sm::ClipShape::Xywh(xywh) => area.xywh(&xywh.xywh),
            sm::ClipShape::Rect(rect) => area.rect(&rect.rect),
            sm::ClipShape::Polygon(polygon) => area.polygon(&polygon.polygon),
            sm::ClipShape::Path(path) => Ok(Area::Edges(crate::motion::path_outline(
                &path.path.segments,
                (reference.x, reference.y),
            ))),
            sm::ClipShape::Box(shaped) => {
                if !self.square_corners {
                    return Err(
                        "wrapShape: a box outline with shaped corners is not modeled".into(),
                    );
                }
                self.rounded_box(boxes(Some(shaped.shaped_box))?)
            }
            sm::ClipShape::BoxPath(_) => {
                Err("wrapShape: shape() is not modeled as a float area".into())
            }
            sm::ClipShape::Ray(_) => Err("wrapShape: a ray is a path, not an area".to_owned()),
        }
    }

    /// The area of an image or a gradient, cut by the threshold.
    fn raster(
        &self,
        node: &BoxNode,
        boxes: ImageBoxes,
        shape_margin: f64,
    ) -> Result<RasterArea, String> {
        // A replaced image uses its content rectangle. Its unscaled alpha is exact only
        // when that rectangle and the natural shape image have the same dimensions.
        if matches!(node.tag.as_deref(), Some("img" | "video")) {
            let natural = matches!(&self.value, sm::StyleValue::Image {
                paint: sm::FillPaint::Image { reference: sm::FillImageReference::Asset { alpha: Some(alpha), .. }, .. }, ..
            } if f64::from(alpha.width) == boxes.content.2 && f64::from(alpha.height) == boxes.content.3);
            if node.tag.as_deref() != Some("img") || !self.default_image_rect || !natural {
                return Err(
                    "wrapShape: the replaced image needs a resolved, unscaled content rectangle"
                        .to_owned(),
                );
            }
        }
        let threshold = match &self.threshold {
            None => 0.0,
            Some(sm::StyleValue::Number { value }) if value.is_finite() => *value,
            Some(_) => return Err("wrapShapeImageThreshold: the value is unresolved".to_owned()),
        };
        let lengths = |length: &sm::LengthSum, basis: f64| self.length(length, basis).ok();
        super::float_image_shape::raster_area(&self.value, threshold, boxes, shape_margin, &lengths)
    }

    /// A box with the element's own border radii.
    fn rounded_box(&self, rect: Rect) -> Result<Area, String> {
        let length = |value: &sm::StyleValue, side| {
            crate::style::value_length_px(value, self.env, self.font_size, side)
        };
        let radii = (self.radii.resolve((rect.width, rect.height), length))
            .ok_or("wrapShape: a border radius is unresolved")?;
        Ok(Area::rounded(rect, radii))
    }
}

/// Reads the area of a basic shape in its reference box.
struct ShapeArea<'a> {
    input: &'a WrapInput,
    reference: Rect,
}

/// The range of a reference box along one axis.
#[derive(Clone, Copy)]
struct Span {
    low: f64,
    high: f64,
    size: f64,
}

impl ShapeArea<'_> {
    /// A length along the width of the reference box.
    fn across(&self, length: &sm::LengthSum) -> Result<f64, String> {
        self.input.length(length, self.reference.width)
    }

    /// A length along the height of the reference box.
    fn down(&self, length: &sm::LengthSum) -> Result<f64, String> {
        self.input.length(length, self.reference.height)
    }

    fn horizontal(&self) -> Span {
        Span {
            low: self.reference.x,
            high: self.reference.right(),
            size: self.reference.width,
        }
    }

    fn vertical(&self) -> Span {
        Span {
            low: self.reference.y,
            high: self.reference.bottom(),
            size: self.reference.height,
        }
    }

    fn center(&self, given: Option<&sm::ClipShapeCenter>) -> Result<(f64, f64), String> {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.reference;
        let Some(center) = given else {
            return Ok((x + width / 2.0, y + height / 2.0));
        };
        let axis = |axis: &sm::ClipShapeCenterAxis, size: f64| -> Result<f64, String> {
            let offset = match &axis.offset {
                None => 0.0,
                Some(length) => self.input.length(length, size)?,
            };
            Ok(axis.alignment * size + offset)
        };
        Ok((x + axis(&center.x, width)?, y + axis(&center.y, height)?))
    }

    /// CSS Shapes 1 §3.1: closest-side and farthest-side of one axis.
    fn extent(
        &self,
        radius: Option<&sm::ClipShapeRadius>,
        at: f64,
        span: Span,
    ) -> Result<f64, String> {
        let (low, high) = ((at - span.low).abs(), (span.high - at).abs());
        match radius {
            None | Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::ClosestSide)) => {
                Ok(low.min(high))
            }
            Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::FarthestSide)) => {
                Ok(low.max(high))
            }
            Some(sm::ClipShapeRadius::Length(length)) => self.input.length(length, span.size),
        }
    }

    fn corners(&self, round: Option<&sm::ClipShapeCorners>) -> Result<[(f64, f64); 4], String> {
        let mut out = [(0.0, 0.0); 4];
        let Some(round) = round else {
            return Ok(out);
        };
        for (slot, corner) in out.iter_mut().zip([
            &round.top_left,
            &round.top_right,
            &round.bottom_right,
            &round.bottom_left,
        ]) {
            *slot = (
                self.across(&corner.x)?.max(0.0),
                self.down(&corner.y)?.max(0.0),
            );
        }
        Ok(out)
    }

    fn circle(&self, circle: &sm::ClipShapeCircleShape) -> Result<Area, String> {
        let (cx, cy) = self.center(circle.center.as_ref())?;
        let radius = if let Some(sm::ClipShapeRadius::Length(length)) = &circle.radius {
            let (w, h) = (self.reference.width, self.reference.height);
            self.input
                .length(length, (w * w + h * h).sqrt() / 2f64.sqrt())?
        } else {
            let radius = circle.radius.as_ref();
            let x = self.extent(radius, cx, self.horizontal())?;
            let y = self.extent(radius, cy, self.vertical())?;
            if matches!(
                radius,
                Some(sm::ClipShapeRadius::Extent(
                    sm::ClipShapeRadialExtent::FarthestSide
                ))
            ) {
                x.max(y)
            } else {
                x.min(y)
            }
        };
        Ok(Area::Ellipse {
            cx,
            cy,
            rx: radius,
            ry: radius,
        })
    }

    fn ellipse(&self, ellipse: &sm::ClipShapeEllipseShape) -> Result<Area, String> {
        let (cx, cy) = self.center(ellipse.center.as_ref())?;
        Ok(Area::Ellipse {
            cx,
            cy,
            rx: self.extent(ellipse.radius_x.as_ref(), cx, self.horizontal())?,
            ry: self.extent(ellipse.radius_y.as_ref(), cy, self.vertical())?,
        })
    }

    fn inset(&self, inset: &sm::ClipShapeInsets) -> Result<Area, String> {
        let (top, right) = (self.down(&inset.top)?, self.across(&inset.right)?);
        let (bottom, left) = (self.down(&inset.bottom)?, self.across(&inset.left)?);
        Ok(Area::rounded(
            Rect {
                x: self.reference.x + left,
                y: self.reference.y + top,
                width: self.reference.width - left - right,
                height: self.reference.height - top - bottom,
            },
            self.corners(inset.round.as_ref())?,
        ))
    }

    fn xywh(&self, shape: &sm::ClipShapeXywhRect) -> Result<Area, String> {
        Ok(Area::rounded(
            Rect {
                x: self.reference.x + self.across(&shape.x)?,
                y: self.reference.y + self.down(&shape.y)?,
                width: self.across(&shape.width)?,
                height: self.down(&shape.height)?,
            },
            self.corners(shape.round.as_ref())?,
        ))
    }

    fn rect(&self, rect: &sm::ClipShapeRectEdges) -> Result<Area, String> {
        let (w, h) = (self.reference.width, self.reference.height);
        let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
            sm::ClipShapeRectEdge::Auto(_) => Ok(auto),
            sm::ClipShapeRectEdge::Length(length) => self.input.length(length, basis),
        };
        let top = edge(&rect.top, h, 0.0)?;
        let right = edge(&rect.right, w, w)?;
        let bottom = edge(&rect.bottom, h, h)?;
        let left = edge(&rect.left, w, 0.0)?;
        // CSS Shapes 1 §3.1: an edge past its opposite is clamped to it.
        Ok(Area::rounded(
            Rect {
                x: self.reference.x + left,
                y: self.reference.y + top,
                width: right.max(left) - left,
                height: bottom.max(top) - top,
            },
            self.corners(rect.round.as_ref())?,
        ))
    }

    fn polygon(&self, polygon: &sm::ClipShapePolygonShape) -> Result<Area, String> {
        if polygon.round.as_ref().is_some_and(|round| !round.is_zero()) {
            return Err("wrapShape: a rounded polygon is not modeled".to_owned());
        }
        let mut points = Vec::new();
        for point in &polygon.points {
            points.push((
                self.reference.x + self.across(&point.x)?,
                self.reference.y + self.down(&point.y)?,
            ));
        }
        // CSS Shapes 1 §3.1: fewer than three vertices enclose no area.
        if points.len() < 3 {
            return Ok(Area::Empty);
        }
        let next = points.iter().cycle().skip(1);
        Ok(Area::Edges(
            points.iter().zip(next).map(|(a, b)| (*a, *b)).collect(),
        ))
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

#[derive(Clone, Debug, PartialEq)]
enum Area {
    Empty,
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
    },
    /// Corner radii `(x, y)` in top-left, top-right, bottom-right, bottom-left order.
    Rounded {
        rect: Rect,
        radii: [(f64, f64); 4],
    },
    /// The straight edges of a polygon or a flattened path.
    Edges(Vec<((f64, f64), (f64, f64))>),
    /// One interval per pixel row, from an image or a gradient, with its margin.
    Raster(Arc<RasterArea>),
}

impl Area {
    fn rounded(rect: Rect, radii: [(f64, f64); 4]) -> Area {
        // An empty or inverted rectangle keeps its start edge and zero size, so a shape
        // margin still grows it (Chrome 160: `inset(60%)` with a 20px margin reaches 80).
        let rect = Rect {
            width: rect.width.max(0.0),
            height: rect.height.max(0.0),
            ..rect
        };
        // CSS Backgrounds 3 §5.5: all radii shrink by one factor when two on a side overlap.
        let [tl, tr, br, bl] = radii;
        let mut factor: f64 = 1.0;
        for (sum, side) in [
            (tl.0 + tr.0, rect.width),
            (bl.0 + br.0, rect.width),
            (tl.1 + bl.1, rect.height),
            (tr.1 + br.1, rect.height),
        ] {
            if sum > side {
                factor = factor.min(side / sum);
            }
        }
        Area::Rounded {
            rect,
            radii: radii.map(|(x, y)| (x * factor, y * factor)),
        }
    }

    /// The area grown by the shape margin, as Chrome grows each kind.
    fn grown(self, margin: f64) -> Area {
        if margin <= 0.0 {
            return self;
        }
        match self {
            Area::Empty | Area::Edges(_) | Area::Raster(_) => self,
            Area::Ellipse { cx, cy, rx, ry } => Area::Ellipse {
                cx,
                cy,
                rx: rx + margin,
                ry: ry + margin,
            },
            Area::Rounded { rect, radii } => Area::Rounded {
                rect: Rect {
                    x: rect.x - margin,
                    y: rect.y - margin,
                    width: rect.width + 2.0 * margin,
                    height: rect.height + 2.0 * margin,
                },
                radii: radii.map(|(x, y)| (x + margin, y + margin)),
            },
        }
    }
}

/// A float area relative to the float's margin box.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FloatShape {
    area: Area,
    /// The margin distance applied to polygon and path edges at query time.
    margin: f64,
    width: f64,
    height: f64,
}

impl FloatShape {
    /// The leftmost and rightmost points of the float area between `top` and `bottom`,
    /// relative to the margin box, or `None` when the band misses the area.
    pub(super) fn extent(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let (a, b) = (top.max(0.0), bottom.min(self.height));
        if a > b || bottom <= 0.0 || top >= self.height {
            return None;
        }
        let (low, high) = match &self.area {
            Area::Empty => return None,
            Area::Raster(rows) => rows.excluded(a, b)?,
            Area::Ellipse { cx, cy, rx, ry } => {
                if *rx <= 0.0 || *ry <= 0.0 || a >= cy + ry || b <= cy - ry {
                    return None;
                }
                let y = cy.clamp(a, b);
                let dx = rx * (1.0 - ((y - cy) / ry).powi(2)).max(0.0).sqrt();
                (cx - dx, cx + dx)
            }
            Area::Rounded { rect, radii } => {
                if rect.width <= 0.0 || rect.height <= 0.0 || a >= rect.bottom() || b <= rect.y {
                    return None;
                }
                let [tl, tr, br, bl] = *radii;
                let side = |top_corner: (f64, f64), bottom_corner: (f64, f64)| -> f64 {
                    let straight_top = rect.y + top_corner.1;
                    let straight_bottom = rect.bottom() - bottom_corner.1;
                    let (inset, dy, ry, rx) = if b < straight_top {
                        (top_corner.0, straight_top - b, top_corner.1, top_corner.0)
                    } else if a > straight_bottom {
                        (
                            bottom_corner.0,
                            a - straight_bottom,
                            bottom_corner.1,
                            bottom_corner.0,
                        )
                    } else {
                        return 0.0;
                    };
                    if ry <= 0.0 {
                        return 0.0;
                    }
                    inset - rx * (1.0 - (dy / ry).powi(2)).max(0.0).sqrt()
                };
                (rect.x + side(tl, bl), rect.right() - side(tr, br))
            }
            Area::Edges(edges) => {
                let mut out: Option<(f64, f64)> = None;
                for &(p, q) in edges {
                    let high = capsule_max(p, q, self.margin, a, b);
                    let low = capsule_max((-p.0, p.1), (-q.0, q.1), self.margin, a, b)
                        .map(|value| -value);
                    if let (Some(low), Some(high)) = (low, high) {
                        out = Some(match out {
                            None => (low, high),
                            Some((l, h)) => (l.min(low), h.max(high)),
                        });
                    }
                }
                out?
            }
        };
        // CSS Shapes 1 §3.1: the float area is clipped to the margin box. Chrome 161 rounds
        // both of its ends down to 1/64 px, on a left and on a right float.
        let (low, high) = (layout_unit(low.max(0.0)), layout_unit(high.min(self.width)));
        (low <= high).then_some((low, high))
    }
}

/// The largest x of a segment swept by a disc of `radius` within the band `a..=b`.
fn capsule_max(p: (f64, f64), q: (f64, f64), radius: f64, a: f64, b: f64) -> Option<f64> {
    let (low_y, high_y) = (a - radius, b + radius);
    // The parameter range where the segment is within reach of the band.
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let dy = q.1 - p.1;
    // An edge that only touches the band is outside it, as in Chrome: the line above or
    // below a polygon, or at one of its steps, is not pushed aside. A zero-height band
    // keeps the inclusive test.
    let outside = |y0: f64, y1: f64| {
        if a < b {
            y1 <= low_y || y0 >= high_y
        } else {
            y1 < low_y || y0 > high_y
        }
    };
    if outside(p.1.min(q.1), p.1.max(q.1)) {
        return None;
    }
    if dy.abs() >= 1e-12 {
        let (ta, tb) = ((low_y - p.1) / dy, (high_y - p.1) / dy);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
        if t0 > t1 {
            return None;
        }
    }
    let value = |t: f64| {
        let x = p.0 + (q.0 - p.0) * t;
        let y = p.1 + dy * t;
        let distance = if y < a {
            a - y
        } else if y > b {
            y - b
        } else {
            0.0
        };
        x + (radius * radius - distance * distance).max(0.0).sqrt()
    };
    if radius <= 0.0 {
        return Some(value(t0).max(value(t1)));
    }
    // A linear term plus a concave one: ternary search finds the maximum.
    let (mut low, mut high) = (t0, t1);
    for _ in 0..80 {
        let m1 = low + (high - low) / 3.0;
        let m2 = high - (high - low) / 3.0;
        if value(m1) < value(m2) {
            low = m1;
        } else {
            high = m2;
        }
    }
    Some(value((low + high) / 2.0).max(value(t0)).max(value(t1)))
}

/// The float shapes of every floating box with a wrap shape, by model id, and the
/// problems of those that could not be resolved. A failed shape leaves the margin box.
pub(super) fn resolve_all(
    root: &BoxNode,
    inputs: &BTreeMap<String, WrapInput>,
    margins: &dyn Fn(&str) -> Option<EdgeSizes>,
) -> (BTreeMap<String, Arc<FloatShape>>, BTreeMap<String, String>) {
    let mut shapes = BTreeMap::new();
    let mut problems = BTreeMap::new();
    if inputs.is_empty() {
        return (shapes, problems);
    }
    let mut stack = vec![root];
    while let Some(parent) = stack.pop() {
        let containing_width = (parent.width
            - parent.border.left
            - parent.border.right
            - parent.padding.left
            - parent.padding.right)
            .max(0.0);
        for child in &parent.children {
            stack.push(child);
            let Some(input) = inputs.get(&child.id) else {
                continue;
            };
            let margin = margins(&child.id).unwrap_or_default();
            match input.resolve(child, margin, Some(containing_width)) {
                Ok(shape) => {
                    shapes.insert(child.id.clone(), Arc::new(shape));
                }
                Err(problem) => {
                    problems.insert(child.id.clone(), problem);
                }
            }
        }
    }
    (shapes, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(area: Area, margin: f64) -> FloatShape {
        FloatShape {
            area: area.grown(margin),
            margin,
            width: 100.0,
            height: 100.0,
        }
    }

    #[test]
    fn capsules_reach_the_band_by_the_margin_distance() {
        // Rectangle edges 0..40 x 20..60 grown by 10: the corner at (40, 20) rounds.
        let edges = vec![
            ((0.0, 20.0), (40.0, 20.0)),
            ((40.0, 20.0), (40.0, 60.0)),
            ((40.0, 60.0), (0.0, 60.0)),
            ((0.0, 60.0), (0.0, 20.0)),
        ];
        let area = shape(Area::Edges(edges), 10.0);
        let (_, high) = area.extent(0.0, 12.0).expect("reaches the band");
        assert!((high - 46.0).abs() < 1e-6, "{high}");
        assert_eq!(area.extent(60.0, 72.0).map(|(_, high)| high), Some(50.0));
        assert_eq!(area.extent(72.0, 84.0), None);
    }

    #[test]
    fn rounded_rectangles_use_the_corner_nearest_the_straight_edge() {
        let area = shape(
            Area::rounded(
                Rect {
                    x: 40.0,
                    y: 10.0,
                    width: 40.0,
                    height: 60.0,
                },
                [(10.0, 10.0); 4],
            ),
            0.0,
        );
        let (low, high) = area.extent(0.0, 12.0).expect("reaches the band");
        assert!((low - 44.0).abs() < 1e-9 && (high - 76.0).abs() < 1e-9);
        assert_eq!(area.extent(12.0, 24.0), Some((40.0, 80.0)));
    }
}

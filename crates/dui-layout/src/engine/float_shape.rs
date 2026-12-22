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

use std::collections::BTreeMap;
use std::sync::Arc;

use dui_core::source_model as sm;

use super::{BoxNode, EdgeSizes, LayoutEnvironment};

/// The wrap-shape styles of one floating element, resolved when its box is known.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WrapInput {
    value: sm::StyleValue,
    margin: Option<sm::StyleValue>,
    radii: [Option<sm::StyleValue>; 4],
    square_corners: bool,
    env: LayoutEnvironment,
    font_size: f64,
}

const RADII: [sm::StyleProperty; 4] = [
    sm::StyleProperty::BorderTopLeftRadius,
    sm::StyleProperty::BorderTopRightRadius,
    sm::StyleProperty::BorderBottomRightRadius,
    sm::StyleProperty::BorderBottomLeftRadius,
];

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
        let uniform = values.get(&sm::StyleProperty::BorderRadius);
        Some(Self {
            value: value.clone(),
            margin: values.get(&sm::StyleProperty::WrapShapeMargin).cloned(),
            radii: RADII.map(|corner| values.get(&corner).or(uniform).cloned()),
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

    fn length(&self, length: &sm::Length, basis: f64) -> Result<f64, String> {
        crate::style::length_px(length, self.env, self.font_size, basis)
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
            sm::StyleValue::ClipShape { clips } if clips.len() == 1 => &clips[0],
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
        let (w, h) = (reference.width, reference.height);
        let center = |given: Option<&sm::ClipShapeCenter>| -> Result<(f64, f64), String> {
            let Some(center) = given else {
                return Ok((reference.x + w / 2.0, reference.y + h / 2.0));
            };
            let axis = |axis: &sm::ClipShapeCenterAxis, size: f64| -> Result<f64, String> {
                let offset = match &axis.offset {
                    None => 0.0,
                    Some(length) => self.length(length, size)?,
                };
                Ok(axis.alignment * size + offset)
            };
            Ok((
                reference.x + axis(&center.x, w)?,
                reference.y + axis(&center.y, h)?,
            ))
        };
        // CSS Shapes 1 §3.1: closest-side and farthest-side of one axis.
        let extent = |radius: Option<&sm::ClipShapeRadius>,
                      at: f64,
                      low: f64,
                      high: f64,
                      basis: f64|
         -> Result<f64, String> {
            match radius {
                None
                | Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::ClosestSide)) => {
                    Ok((at - low).abs().min((high - at).abs()))
                }
                Some(sm::ClipShapeRadius::Extent(sm::ClipShapeRadialExtent::FarthestSide)) => {
                    Ok((at - low).abs().max((high - at).abs()))
                }
                Some(sm::ClipShapeRadius::Length(length)) => self.length(length, basis),
            }
        };
        let corners = |round: Option<&sm::ClipShapeCorners>| -> Result<[(f64, f64); 4], String> {
            let Some(round) = round else {
                return Ok([(0.0, 0.0); 4]);
            };
            let mut out = [(0.0, 0.0); 4];
            for (slot, corner) in out.iter_mut().zip([
                &round.top_left,
                &round.top_right,
                &round.bottom_right,
                &round.bottom_left,
            ]) {
                *slot = (
                    self.length(&corner.x, w)?.max(0.0),
                    self.length(&corner.y, h)?.max(0.0),
                );
            }
            Ok(out)
        };
        Ok(match shape {
            sm::ClipShape::Circle(circle) => {
                let (cx, cy) = center(circle.circle.center.as_ref())?;
                let radius = match circle.circle.radius.as_ref() {
                    Some(sm::ClipShapeRadius::Length(length)) => {
                        self.length(length, (w * w + h * h).sqrt() / 2f64.sqrt())?
                    }
                    other => {
                        let x = extent(other, cx, reference.x, reference.right(), w)?;
                        let y = extent(other, cy, reference.y, reference.bottom(), h)?;
                        if matches!(
                            other,
                            Some(sm::ClipShapeRadius::Extent(
                                sm::ClipShapeRadialExtent::FarthestSide
                            ))
                        ) {
                            x.max(y)
                        } else {
                            x.min(y)
                        }
                    }
                };
                Area::Ellipse {
                    cx,
                    cy,
                    rx: radius,
                    ry: radius,
                }
            }
            sm::ClipShape::Ellipse(ellipse) => {
                let e = &ellipse.ellipse;
                let (cx, cy) = center(e.center.as_ref())?;
                Area::Ellipse {
                    cx,
                    cy,
                    rx: extent(e.radius_x.as_ref(), cx, reference.x, reference.right(), w)?,
                    ry: extent(e.radius_y.as_ref(), cy, reference.y, reference.bottom(), h)?,
                }
            }
            sm::ClipShape::Inset(inset) => {
                let i = &inset.inset;
                let (top, right) = (self.length(&i.top, h)?, self.length(&i.right, w)?);
                let (bottom, left) = (self.length(&i.bottom, h)?, self.length(&i.left, w)?);
                Area::rounded(
                    Rect {
                        x: reference.x + left,
                        y: reference.y + top,
                        width: w - left - right,
                        height: h - top - bottom,
                    },
                    corners(i.round.as_ref())?,
                )
            }
            sm::ClipShape::Xywh(xywh) => {
                let r = &xywh.xywh;
                Area::rounded(
                    Rect {
                        x: reference.x + self.length(&r.x, w)?,
                        y: reference.y + self.length(&r.y, h)?,
                        width: self.length(&r.width, w)?,
                        height: self.length(&r.height, h)?,
                    },
                    corners(r.round.as_ref())?,
                )
            }
            sm::ClipShape::Rect(rect) => {
                let r = &rect.rect;
                let edge = |edge: &sm::ClipShapeRectEdge, basis: f64, auto: f64| match edge {
                    sm::ClipShapeRectEdge::Auto(_) => Ok(auto),
                    sm::ClipShapeRectEdge::Length(length) => self.length(length, basis),
                };
                let top = edge(&r.top, h, 0.0)?;
                let right = edge(&r.right, w, w)?;
                let bottom = edge(&r.bottom, h, h)?;
                let left = edge(&r.left, w, 0.0)?;
                // CSS Shapes 1 §3.1: an edge past its opposite is clamped to it.
                Area::rounded(
                    Rect {
                        x: reference.x + left,
                        y: reference.y + top,
                        width: right.max(left) - left,
                        height: bottom.max(top) - top,
                    },
                    corners(r.round.as_ref())?,
                )
            }
            sm::ClipShape::Polygon(polygon) => {
                if polygon
                    .polygon
                    .round
                    .as_ref()
                    .is_some_and(|round| round.value != 0.0)
                {
                    return Err("wrapShape: a rounded polygon is not modeled".to_owned());
                }
                let mut points = Vec::new();
                for point in &polygon.polygon.points {
                    points.push((
                        reference.x + self.length(&point.x, w)?,
                        reference.y + self.length(&point.y, h)?,
                    ));
                }
                // CSS Shapes 1 §3.1: fewer than three vertices enclose no area.
                if points.len() < 3 {
                    Area::Empty
                } else {
                    Area::Edges(
                        points
                            .iter()
                            .zip(points.iter().cycle().skip(1))
                            .map(|(a, b)| (*a, *b))
                            .collect(),
                    )
                }
            }
            sm::ClipShape::BoxPath(_) => {
                return Err("wrapShape: shape() is not modeled as a float area".into());
            }
            sm::ClipShape::Path(path) => Area::Edges(crate::motion::path_outline(
                &path.path.segments,
                (reference.x, reference.y),
            )),
            sm::ClipShape::Box(shaped) => {
                if !self.square_corners {
                    return Err(
                        "wrapShape: a box outline with shaped corners is not modeled".into(),
                    );
                }
                let rect = boxes(Some(shaped.shaped_box))?;
                let mut radii = [(0.0, 0.0); 4];
                for (slot, radius) in radii.iter_mut().zip(&self.radii) {
                    let Some(radius) = radius else {
                        continue;
                    };
                    let x =
                        crate::style::value_length_px(radius, self.env, self.font_size, rect.width);
                    let y = crate::style::value_length_px(
                        radius,
                        self.env,
                        self.font_size,
                        rect.height,
                    );
                    match (x, y) {
                        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                            *slot = (x.max(0.0), y.max(0.0));
                        }
                        _ => return Err("wrapShape: a border radius is unresolved".into()),
                    }
                }
                Area::rounded(rect, radii)
            }
            sm::ClipShape::Ray(_) => {
                return Err("wrapShape: a ray is a path, not an area".to_owned());
            }
        })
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
            Area::Empty | Area::Edges(_) => self,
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
        // CSS Shapes 1 §3.1: the float area is clipped to the margin box.
        let (low, high) = (low.max(0.0), high.min(self.width));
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

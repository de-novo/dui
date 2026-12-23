//! Blending clip shapes and paths (CSS Shapes 1 §3.2, SVG 2 §9.8, CSS Motion Path 1).

use super::Blend;
use super::length::{mix, optional, sum, sum_from_zero};
use crate::source_model::{
    ClipShape, ClipShapeCenter, ClipShapeCenterAxis, ClipShapeCircle, ClipShapeCircleShape,
    ClipShapeClip, ClipShapeCornerRadius, ClipShapeCorners, ClipShapeEllipse,
    ClipShapeEllipseShape, ClipShapeInset, ClipShapeInsets, ClipShapePath, ClipShapePathShape,
    ClipShapePoint, ClipShapePolygon, ClipShapePolygonShape, ClipShapeRadius, ClipShapeRay,
    ClipShapeRayShape, ClipShapeRectEdge, ClipShapeRectEdges, ClipShapeXywhRect, Length, LengthSum,
    LengthUnit, PathSegment,
};

pub(super) fn blend(
    from: &[ClipShapeClip],
    to: &[ClipShapeClip],
    p: f64,
) -> Blend<Vec<ClipShapeClip>> {
    if from.len() != to.len() {
        return Blend::Discrete;
    }
    let mut out = Vec::new();
    for (a, b) in from.iter().zip(to) {
        if a.reference_box != b.reference_box {
            return Blend::Discrete;
        }
        match one(&a.shape, &b.shape, p) {
            Blend::Value(shape) => out.push(ClipShapeClip {
                shape,
                reference_box: a.reference_box,
            }),
            Blend::Discrete => return Blend::Discrete,
            Blend::Unsupported(reason) => return Blend::Unsupported(reason),
        }
    }
    Blend::Value(out)
}

fn one(from: &ClipShape, to: &ClipShape, p: f64) -> Blend<ClipShape> {
    if let Some((a, b)) = as_inset(from).zip(as_inset(to)) {
        let inset = insets(&a, &b, p);
        return Blend::Value(ClipShape::Inset(ClipShapeInset { inset }));
    }
    let shape = match (from, to) {
        (ClipShape::Circle(a), ClipShape::Circle(b))
            if measured(&a.circle.radius) && measured(&b.circle.radius) =>
        {
            let circle = circle(&a.circle, &b.circle, p);
            ClipShape::Circle(ClipShapeCircle { circle })
        }
        (ClipShape::Ellipse(a), ClipShape::Ellipse(b)) => {
            let (a, b) = (&a.ellipse, &b.ellipse);
            let radii = [&a.radius_x, &a.radius_y, &b.radius_x, &b.radius_y];
            if !radii.into_iter().all(measured) {
                return Blend::Discrete;
            }
            let ellipse = ellipse(a, b, p);
            ClipShape::Ellipse(ClipShapeEllipse { ellipse })
        }
        (ClipShape::Polygon(a), ClipShape::Polygon(b))
            if a.polygon.points.len() == b.polygon.points.len()
                && a.polygon.fill_rule == b.polygon.fill_rule =>
        {
            let polygon = polygon(&a.polygon, &b.polygon, p);
            ClipShape::Polygon(ClipShapePolygon { polygon })
        }
        (ClipShape::Path(a), ClipShape::Path(b)) if a.path.fill_rule == b.path.fill_rule => {
            let Some(segments) = path(&a.path.segments, &b.path.segments, p) else {
                return Blend::Discrete;
            };
            let fill_rule = a.path.fill_rule;
            let path = ClipShapePathShape {
                segments,
                fill_rule,
            };
            ClipShape::Path(ClipShapePath { path })
        }
        (ClipShape::Ray(a), ClipShape::Ray(b))
            if a.ray.size == b.ray.size && a.ray.contain == b.ray.contain =>
        {
            let ray = ray(&a.ray, &b.ray, p);
            ClipShape::Ray(ClipShapeRay { ray })
        }
        _ => return Blend::Discrete,
    };
    Blend::Value(shape)
}

/// `inset()` with what `xywh()` and `rect()` compute to (CSS Shapes 1 §3.1): their far edges
/// count from the other side of the box.
fn as_inset(shape: &ClipShape) -> Option<ClipShapeInsets> {
    let from_far_side = |parts: &[&LengthSum]| {
        let whole = Length {
            value: 100.0,
            unit: LengthUnit::Percent,
        };
        (parts.iter()).fold(LengthSum::from(whole), |rest, part| {
            rest.plus(&(*part).clone().map(|value| -value))
        })
    };
    match shape {
        ClipShape::Inset(shape) => Some(shape.inset.clone()),
        ClipShape::Xywh(shape) => {
            let ClipShapeXywhRect {
                x,
                y,
                width,
                height,
                round,
            } = &shape.xywh;
            Some(ClipShapeInsets {
                top: y.clone(),
                right: from_far_side(&[x, width]),
                bottom: from_far_side(&[y, height]),
                left: x.clone(),
                round: round.clone(),
            })
        }
        ClipShape::Rect(shape) => {
            let ClipShapeRectEdges {
                top,
                right,
                bottom,
                left,
                round,
            } = &shape.rect;
            let near = |edge: &ClipShapeRectEdge| match edge {
                ClipShapeRectEdge::Auto(_) => LengthSum::px(0.0),
                ClipShapeRectEdge::Length(edge) => edge.clone(),
            };
            let far = |edge: &ClipShapeRectEdge| match edge {
                ClipShapeRectEdge::Auto(_) => LengthSum::px(0.0),
                ClipShapeRectEdge::Length(edge) => from_far_side(&[edge]),
            };
            Some(ClipShapeInsets {
                top: near(top),
                right: far(right),
                bottom: far(bottom),
                left: near(left),
                round: round.clone(),
            })
        }
        ClipShape::Circle(_)
        | ClipShape::Ellipse(_)
        | ClipShape::Polygon(_)
        | ClipShape::Path(_)
        | ClipShape::BoxPath(_)
        | ClipShape::Ray(_)
        | ClipShape::Box(_) => None,
    }
}

fn measured(radius: &Option<ClipShapeRadius>) -> bool {
    matches!(radius, Some(ClipShapeRadius::Length(_)))
}

fn insets(a: &ClipShapeInsets, b: &ClipShapeInsets, p: f64) -> ClipShapeInsets {
    ClipShapeInsets {
        top: sum(&a.top, &b.top, p),
        right: sum(&a.right, &b.right, p),
        bottom: sum(&a.bottom, &b.bottom, p),
        left: sum(&a.left, &b.left, p),
        round: corners(&a.round, &b.round, p),
    }
}

/// Without `round` the corners are square.
fn corners(
    a: &Option<ClipShapeCorners>,
    b: &Option<ClipShapeCorners>,
    p: f64,
) -> Option<ClipShapeCorners> {
    let square = ClipShapeCornerRadius {
        x: LengthSum::px(0.0),
        y: LengthSum::px(0.0),
    };
    let corner = |of: fn(&ClipShapeCorners) -> &ClipShapeCornerRadius| {
        let (a, b) = (
            a.as_ref().map_or(&square, of),
            b.as_ref().map_or(&square, of),
        );
        ClipShapeCornerRadius {
            x: sum_from_zero(&a.x, &b.x, p),
            y: sum_from_zero(&a.y, &b.y, p),
        }
    };
    (a.is_some() || b.is_some()).then(|| ClipShapeCorners {
        top_left: corner(|corners| &corners.top_left),
        top_right: corner(|corners| &corners.top_right),
        bottom_right: corner(|corners| &corners.bottom_right),
        bottom_left: corner(|corners| &corners.bottom_left),
    })
}

/// The radius between two that are [`measured`].
fn radius(
    a: &Option<ClipShapeRadius>,
    b: &Option<ClipShapeRadius>,
    p: f64,
) -> Option<ClipShapeRadius> {
    match (a, b) {
        (Some(ClipShapeRadius::Length(a)), Some(ClipShapeRadius::Length(b))) => {
            Some(ClipShapeRadius::Length(sum_from_zero(a, b, p)))
        }
        _ => None,
    }
}

fn center(
    a: &Option<ClipShapeCenter>,
    b: &Option<ClipShapeCenter>,
    p: f64,
) -> Option<ClipShapeCenter> {
    let middle = ClipShapeCenterAxis {
        alignment: 0.5,
        offset: None,
    };
    let axis = |of: fn(&ClipShapeCenter) -> &ClipShapeCenterAxis| {
        let (a, b) = (
            a.as_ref().map_or(&middle, of),
            b.as_ref().map_or(&middle, of),
        );
        ClipShapeCenterAxis {
            alignment: mix(a.alignment, b.alignment, p),
            offset: optional(&a.offset, &b.offset, p),
        }
    };
    (a.is_some() || b.is_some()).then(|| ClipShapeCenter {
        x: axis(|center| &center.x),
        y: axis(|center| &center.y),
    })
}

fn circle(a: &ClipShapeCircleShape, b: &ClipShapeCircleShape, p: f64) -> ClipShapeCircleShape {
    ClipShapeCircleShape {
        radius: radius(&a.radius, &b.radius, p),
        center: center(&a.center, &b.center, p),
    }
}

fn ellipse(a: &ClipShapeEllipseShape, b: &ClipShapeEllipseShape, p: f64) -> ClipShapeEllipseShape {
    ClipShapeEllipseShape {
        radius_x: radius(&a.radius_x, &b.radius_x, p),
        radius_y: radius(&a.radius_y, &b.radius_y, p),
        center: center(&a.center, &b.center, p),
    }
}

fn polygon(a: &ClipShapePolygonShape, b: &ClipShapePolygonShape, p: f64) -> ClipShapePolygonShape {
    let point = |(a, b): (&ClipShapePoint, &ClipShapePoint)| ClipShapePoint {
        x: sum(&a.x, &b.x, p),
        y: sum(&a.y, &b.y, p),
    };
    ClipShapePolygonShape {
        points: a.points.iter().zip(&b.points).map(point).collect(),
        fill_rule: a.fill_rule,
        round: optional(&a.round, &b.round, p),
    }
}

fn ray(a: &ClipShapeRayShape, b: &ClipShapeRayShape, p: f64) -> ClipShapeRayShape {
    ClipShapeRayShape {
        angle: mix(a.angle, b.angle, p),
        size: a.size,
        contain: a.contain,
        center: center(&a.center, &b.center, p),
    }
}

/// `None` when the commands differ. An arc flag that differs is set while the blend is above
/// zero (SVG 2 §9.8).
fn path(a: &[PathSegment], b: &[PathSegment], p: f64) -> Option<Vec<PathSegment>> {
    use PathSegment as S;
    if a.len() != b.len() {
        return None;
    }
    let m = |a: f64, b: f64| mix(a, b, p);
    let flag = |a: bool, b: bool| mix(f64::from(u8::from(a)), f64::from(u8::from(b)), p) > 0.0;
    a.iter()
        .zip(b)
        .map(|pair| {
            Some(match pair {
                (S::Move { x, y }, S::Move { x: tx, y: ty }) => S::Move {
                    x: m(*x, *tx),
                    y: m(*y, *ty),
                },
                (S::Line { x, y }, S::Line { x: tx, y: ty }) => S::Line {
                    x: m(*x, *tx),
                    y: m(*y, *ty),
                },
                (
                    S::Cubic {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    },
                    S::Cubic {
                        x1: a,
                        y1: b,
                        x2: c,
                        y2: d,
                        x: e,
                        y: f,
                    },
                ) => S::Cubic {
                    x1: m(*x1, *a),
                    y1: m(*y1, *b),
                    x2: m(*x2, *c),
                    y2: m(*y2, *d),
                    x: m(*x, *e),
                    y: m(*y, *f),
                },
                (
                    S::Quadratic { x1, y1, x, y },
                    S::Quadratic {
                        x1: a,
                        y1: b,
                        x: c,
                        y: d,
                    },
                ) => S::Quadratic {
                    x1: m(*x1, *a),
                    y1: m(*y1, *b),
                    x: m(*x, *c),
                    y: m(*y, *d),
                },
                (
                    S::Arc {
                        rx,
                        ry,
                        rotation,
                        large_arc,
                        sweep,
                        x,
                        y,
                    },
                    S::Arc {
                        rx: a,
                        ry: b,
                        rotation: c,
                        large_arc: large,
                        sweep: turn,
                        x: d,
                        y: e,
                    },
                ) => S::Arc {
                    rx: m(*rx, *a),
                    ry: m(*ry, *b),
                    rotation: m(*rotation, *c),
                    large_arc: flag(*large_arc, *large),
                    sweep: flag(*sweep, *turn),
                    x: m(*x, *d),
                    y: m(*y, *e),
                },
                (S::Close, S::Close) => S::Close,
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn clips(shape: Value) -> Vec<ClipShapeClip> {
        serde_json::from_value(json!([{ "shape": shape }])).expect("clip")
    }

    fn px(value: f64) -> Value {
        json!({"value": value, "unit": "px"})
    }

    #[test]
    fn one_kind_of_shape_blends_and_two_kinds_swap() {
        let inset = |v: f64| {
            clips(json!({"inset": {"top": px(v), "right": px(v), "bottom": px(v), "left": px(v)}}))
        };
        let Blend::Value(half) = blend(&inset(0.0), &inset(20.0), 0.5) else {
            panic!("a shape");
        };
        assert_eq!(half, inset(10.0));
        // `xywh()` and `rect()` compute to `inset()`.
        let bottom = json!({"sum": [
            {"value": 100, "unit": "percent"}, {"value": -40, "unit": "px"},
        ]});
        let rect = |bottom| {
            let edges = json!({"top": px(0.0), "right": "auto", "bottom": bottom, "left": "auto"});
            clips(json!({"rect": edges}))
        };
        let Blend::Value(whole) = blend(&rect(px(40.0)), &inset(0.0), 0.0) else {
            panic!("a shape");
        };
        let expected = json!({"top": px(0.0), "right": px(0.0), "bottom": bottom, "left": px(0.0)});
        assert_eq!(whole, clips(json!({"inset": expected})));
        let circle = clips(json!({"circle": {"radius": px(4.0)}}));
        assert!(matches!(blend(&inset(0.0), &circle, 0.5), Blend::Discrete));
        let nearest = clips(json!({"circle": {"radius": "closestSide"}}));
        assert!(matches!(blend(&nearest, &circle, 0.5), Blend::Discrete));
    }

    #[test]
    fn a_path_blends_when_its_commands_match() {
        let drawn = |x: f64, last: Value| {
            clips(json!({"path": {"segments": [{"kind": "move", "x": x, "y": 0}, last]}}))
        };
        let line = |x: f64| json!({"kind": "line", "x": x, "y": 10});
        let Blend::Value(half) = blend(&drawn(0.0, line(10.0)), &drawn(4.0, line(30.0)), 0.5)
        else {
            panic!("a path");
        };
        assert_eq!(half, drawn(2.0, line(20.0)));
        let closed = drawn(0.0, json!({"kind": "close"}));
        assert!(matches!(
            blend(&closed, &drawn(0.0, line(1.0)), 0.5),
            Blend::Discrete
        ));
    }
}

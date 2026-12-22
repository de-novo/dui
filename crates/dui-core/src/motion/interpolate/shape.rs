//! Blending clip shapes and paths (CSS Shapes 1 §3.2, SVG 2 §9.8, CSS Motion Path 1).

use super::Blend;
use super::length::{blend as length, mix};
use crate::source_model::{
    ClipShape, ClipShapeCenter, ClipShapeCenterAxis, ClipShapeCircle, ClipShapeCircleShape,
    ClipShapeClip, ClipShapeCornerRadius, ClipShapeCorners, ClipShapeEllipse,
    ClipShapeEllipseShape, ClipShapeInset, ClipShapeInsets, ClipShapePath, ClipShapePathShape,
    ClipShapePoint, ClipShapePolygon, ClipShapePolygonShape, ClipShapeRadius, ClipShapeRay,
    ClipShapeRayShape, Length, LengthUnit, PathSegment,
};

const MIXED: &str = "a shape blends lengths of two units, which it cannot hold";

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
    let made = match (from, to) {
        (ClipShape::Inset(a), ClipShape::Inset(b)) => {
            insets(&a.inset, &b.inset, p).map(|inset| ClipShape::Inset(ClipShapeInset { inset }))
        }
        (ClipShape::Circle(a), ClipShape::Circle(b)) => {
            if !measured(&a.circle.radius) || !measured(&b.circle.radius) {
                return Blend::Discrete;
            }
            circle(&a.circle, &b.circle, p)
                .map(|circle| ClipShape::Circle(ClipShapeCircle { circle }))
        }
        (ClipShape::Ellipse(a), ClipShape::Ellipse(b)) => {
            let (a, b) = (&a.ellipse, &b.ellipse);
            let radii = [&a.radius_x, &a.radius_y, &b.radius_x, &b.radius_y];
            if !radii.into_iter().all(measured) {
                return Blend::Discrete;
            }
            ellipse(a, b, p).map(|ellipse| ClipShape::Ellipse(ClipShapeEllipse { ellipse }))
        }
        (ClipShape::Polygon(a), ClipShape::Polygon(b)) => {
            let (a, b) = (&a.polygon, &b.polygon);
            if a.points.len() != b.points.len() || a.fill_rule != b.fill_rule {
                return Blend::Discrete;
            }
            polygon(a, b, p).map(|polygon| ClipShape::Polygon(ClipShapePolygon { polygon }))
        }
        (ClipShape::Path(a), ClipShape::Path(b)) => {
            if a.path.fill_rule != b.path.fill_rule {
                return Blend::Discrete;
            }
            let Some(segments) = path(&a.path.segments, &b.path.segments, p) else {
                return Blend::Discrete;
            };
            Some(ClipShape::Path(ClipShapePath {
                path: ClipShapePathShape {
                    segments,
                    fill_rule: a.path.fill_rule,
                },
            }))
        }
        (ClipShape::Ray(a), ClipShape::Ray(b)) => {
            if a.ray.size != b.ray.size || a.ray.contain != b.ray.contain {
                return Blend::Discrete;
            }
            ray(&a.ray, &b.ray, p).map(|ray| ClipShape::Ray(ClipShapeRay { ray }))
        }
        (ClipShape::Xywh(_) | ClipShape::Rect(_), _)
        | (_, ClipShape::Xywh(_) | ClipShape::Rect(_)) => {
            return Blend::Unsupported("xywh() and rect() blend as inset(), which needs the box");
        }
        _ => return Blend::Discrete,
    };
    made.map_or(Blend::Unsupported(MIXED), Blend::Value)
}

fn measured(radius: &Option<ClipShapeRadius>) -> bool {
    matches!(radius, Some(ClipShapeRadius::Length(_)))
}

fn insets(a: &ClipShapeInsets, b: &ClipShapeInsets, p: f64) -> Option<ClipShapeInsets> {
    Some(ClipShapeInsets {
        top: length(&a.top, &b.top, p)?,
        right: length(&a.right, &b.right, p)?,
        bottom: length(&a.bottom, &b.bottom, p)?,
        left: length(&a.left, &b.left, p)?,
        round: corners(&a.round, &b.round, p)?,
    })
}

fn corners(
    a: &Option<ClipShapeCorners>,
    b: &Option<ClipShapeCorners>,
    p: f64,
) -> Option<Option<ClipShapeCorners>> {
    let square = || {
        let corner = || {
            let zero = || Length {
                value: 0.0,
                unit: LengthUnit::Px,
            };
            ClipShapeCornerRadius {
                x: zero(),
                y: zero(),
            }
        };
        ClipShapeCorners {
            top_left: corner(),
            top_right: corner(),
            bottom_right: corner(),
            bottom_left: corner(),
        }
    };
    if a.is_none() && b.is_none() {
        return Some(None);
    }
    let (a, b) = (
        a.clone().unwrap_or_else(square),
        b.clone().unwrap_or_else(square),
    );
    let corner = |a: &ClipShapeCornerRadius, b: &ClipShapeCornerRadius| {
        Some(ClipShapeCornerRadius {
            x: length(&a.x, &b.x, p)?,
            y: length(&a.y, &b.y, p)?,
        })
    };
    Some(Some(ClipShapeCorners {
        top_left: corner(&a.top_left, &b.top_left)?,
        top_right: corner(&a.top_right, &b.top_right)?,
        bottom_right: corner(&a.bottom_right, &b.bottom_right)?,
        bottom_left: corner(&a.bottom_left, &b.bottom_left)?,
    }))
}

fn radius(
    a: &Option<ClipShapeRadius>,
    b: &Option<ClipShapeRadius>,
    p: f64,
) -> Option<Option<ClipShapeRadius>> {
    match (a, b) {
        (Some(ClipShapeRadius::Length(a)), Some(ClipShapeRadius::Length(b))) => {
            Some(Some(ClipShapeRadius::Length(length(a, b, p)?)))
        }
        _ => None,
    }
}

fn center(
    a: &Option<ClipShapeCenter>,
    b: &Option<ClipShapeCenter>,
    p: f64,
) -> Option<Option<ClipShapeCenter>> {
    if a.is_none() && b.is_none() {
        return Some(None);
    }
    let middle = || ClipShapeCenterAxis {
        alignment: 0.5,
        offset: None,
    };
    let middle = || ClipShapeCenter {
        x: middle(),
        y: middle(),
    };
    let (a, b) = (
        a.clone().unwrap_or_else(middle),
        b.clone().unwrap_or_else(middle),
    );
    let axis = |a: &ClipShapeCenterAxis, b: &ClipShapeCenterAxis| {
        Some(ClipShapeCenterAxis {
            alignment: mix(a.alignment, b.alignment, p),
            offset: super::length::optional(&a.offset, &b.offset, p)?,
        })
    };
    Some(Some(ClipShapeCenter {
        x: axis(&a.x, &b.x)?,
        y: axis(&a.y, &b.y)?,
    }))
}

fn circle(
    a: &ClipShapeCircleShape,
    b: &ClipShapeCircleShape,
    p: f64,
) -> Option<ClipShapeCircleShape> {
    Some(ClipShapeCircleShape {
        radius: radius(&a.radius, &b.radius, p)?,
        center: center(&a.center, &b.center, p)?,
    })
}

fn ellipse(
    a: &ClipShapeEllipseShape,
    b: &ClipShapeEllipseShape,
    p: f64,
) -> Option<ClipShapeEllipseShape> {
    Some(ClipShapeEllipseShape {
        radius_x: radius(&a.radius_x, &b.radius_x, p)?,
        radius_y: radius(&a.radius_y, &b.radius_y, p)?,
        center: center(&a.center, &b.center, p)?,
    })
}

fn polygon(
    a: &ClipShapePolygonShape,
    b: &ClipShapePolygonShape,
    p: f64,
) -> Option<ClipShapePolygonShape> {
    let point = |(a, b): (&ClipShapePoint, &ClipShapePoint)| {
        Some(ClipShapePoint {
            x: length(&a.x, &b.x, p)?,
            y: length(&a.y, &b.y, p)?,
        })
    };
    Some(ClipShapePolygonShape {
        points: a
            .points
            .iter()
            .zip(&b.points)
            .map(point)
            .collect::<Option<_>>()?,
        fill_rule: a.fill_rule,
        round: super::length::optional(&a.round, &b.round, p)?,
    })
}

fn ray(a: &ClipShapeRayShape, b: &ClipShapeRayShape, p: f64) -> Option<ClipShapeRayShape> {
    Some(ClipShapeRayShape {
        angle: mix(a.angle, b.angle, p),
        size: a.size,
        contain: a.contain,
        center: center(&a.center, &b.center, p)?,
    })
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

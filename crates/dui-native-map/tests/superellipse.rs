//! Compare the cubic outline to the measured Flutter path at the original
//! quarter-pixel tolerance (radii of 100 pixels).
use dui_core::source_model::DrawSegment as S;
use dui_native_map::drawing::{shapes::Rect, superellipse};
use serde::Deserialize;
use serde_json::json;

type Point = [f64; 2];

fn flatten(segments: &[S]) -> Vec<Point> {
    let mut points = vec![];
    for segment in segments {
        match *segment {
            S::Move { x, y } | S::Line { x, y } => points.push([x, y]),
            S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let [a, b] = *points.last().expect("start");
                for i in 1..=32 {
                    let t = f64::from(i) / 32.;
                    let s = 1. - t;
                    let along = |a, b, c, d| {
                        s * s * s * a + 3. * s * s * t * b + 3. * s * t * t * c + t * t * t * d
                    };
                    points.push([along(a, x1, x2, x), along(b, y1, y2, y)]);
                }
            }
            S::Close => points.push(points[0]),
            S::Quad { .. } | S::Arc { .. } => panic!("expected cubic outline"),
        }
    }
    points
}

fn distance([x, y]: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length == 0. {
        0.
    } else {
        (((x - a[0]) * dx + (y - a[1]) * dy) / length).clamp(0., 1.)
    };
    (x - a[0] - t * dx).hypot(y - a[1] - t * dy)
}

#[derive(Deserialize)]
struct Sample {
    width: f64,
    height: f64,
    radii: Vec<Point>,
    points: Vec<Point>,
}

#[test]
fn measured_outlines() {
    let table: serde_json::Value = serde_json::from_str(include_str!(
        "../../../rules/controls/measured/flutter-drawing.v1.json"
    ))
    .expect("measurements");
    let cases: Vec<Sample> =
        serde_json::from_value(table["measured"]["superellipses"].clone()).expect("cases");
    assert_eq!(cases.len(), 21);
    for case in cases {
        let rect = Rect {
            left: 0.,
            top: 0.,
            right: case.width,
            bottom: case.height,
        };
        let list = case
            .radii
            .iter()
            .map(|[x, y]| json!({"x":x,"y":y}))
            .collect::<Vec<_>>();
        let input = serde_json::from_value(json!({"radii":list})).expect("radii");
        let outline =
            superellipse::outline(rect, rect.radii(&input).expect("corners")).expect("outline");
        let points = flatten(&outline);
        for at in case.points {
            assert!(
                points
                    .windows(2)
                    .any(|pair| distance(at, pair[0], pair[1]) <= 0.25),
                "{} by {} at {at:?}",
                case.width,
                case.height
            );
        }
    }
}

#[test]
fn unequal_radii_shrink_together() {
    let rect = Rect {
        left: 0.,
        top: 0.,
        right: 40.,
        bottom: 20.,
    };
    let list = [30, 20, 0, 10].map(|r| json!({"x":r,"y":r}));
    let input = serde_json::from_value(json!({"radii":list})).expect("radii");
    let corners = rect.radii(&input).expect("corners");
    assert_eq!(corners.map(|r| r.x), [15., 10., 0., 5.]);
    assert!(matches!(
        rect.outline(Some(corners)).as_slice(),
        [
            S::Move { .. },
            S::Arc {
                cx: 30.,
                cy: 10.,
                ..
            },
            S::Line { .. },
            S::Arc {
                cx: 5.,
                cy: 15.,
                ..
            },
            S::Arc { .. },
            S::Close
        ]
    ));
}

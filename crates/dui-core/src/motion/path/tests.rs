//! The curves against the ways the frameworks gave (tools/check/examples/motion/samples.rs).

use super::*;
use crate::motion::easing::{EasingInput, ease};
use crate::source_model::animation::Easing;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Samples {
    compose: Compose,
    flutter: Flutter,
}

#[derive(Deserialize)]
struct Compose {
    points: Vec<Way>,
    boxes: Vec<ComposeBox>,
}

#[derive(Deserialize)]
struct Flutter {
    points: Vec<Way>,
    boxes: Vec<FlutterBox>,
    indicators: Vec<Indicator>,
}

/// The mark under the chosen tab, every hundredth of a second.
#[derive(Deserialize)]
struct Indicator {
    from: Edges,
    to: Edges,
    samples: Vec<Edges>,
}

#[derive(Deserialize)]
struct Way {
    mode: Option<String>,
    easing: Option<String>,
    to: Point,
    samples: Vec<Point>,
}

type Edges = [f64; 4];

#[derive(Deserialize)]
struct ComposeBox {
    mode: String,
    from: Edges,
    to: Edges,
    samples: Vec<Edges>,
}

#[derive(Deserialize)]
struct FlutterBox {
    from: Edges,
    to: Edges,
    corners: Vec<Edges>,
    center: Vec<Edges>,
}

fn samples() -> Samples {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/native-motion/samples.json"
    ))
    .expect("fixture")
}

fn curve(value: serde_json::Value) -> PathCurve {
    serde_json::from_value(value).expect("a curve")
}

/// The share of the way at each of the evenly spaced samples.
fn steps<T>(samples: &[T]) -> impl Iterator<Item = (f64, &T)> {
    let last = u32::try_from(samples.len() - 1).expect("few samples");
    (0..=last)
        .zip(samples)
        .map(move |(step, sample)| (f64::from(step) / f64::from(last), sample))
}

fn near(actual: &[f64], expected: &[f64], tolerance: f64, what: &str) {
    for (a, b) in actual.iter().zip(expected) {
        assert!(
            (a - b).abs() <= tolerance,
            "{what}: {actual:?}, not {expected:?}"
        );
    }
}

fn laid_out([left, top, right, bottom]: Edges) -> LaidOutBox {
    LaidOutBox {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

fn check(path: &GeometryPath, from: Edges, to: Edges, samples: &[Edges], tolerance: f64) {
    for (p, expected) in steps(samples) {
        let at = frame(path, &laid_out(from), &laid_out(to), p);
        let edges = [at.x, at.y, at.x + at.width, at.y + at.height];
        near(&edges, expected, tolerance, &format!("{path:?} at {p}"));
    }
}

#[test]
fn an_ellipse_is_walked_as_compose_walks_it() {
    let bent = |mode: &str| curve(json!({ "kind": "quarterEllipse", "bend": mode }));
    let Compose { points, boxes } = samples().compose;
    let mut checked = 0;
    for way in &points {
        let mode = way.mode.as_deref().expect("a mode");
        if mode == "linear" || way.easing.as_deref() != Some("linear") {
            continue;
        }
        for (p, &(x, y)) in steps(&way.samples) {
            let at = place(&bent(mode), way.to, p);
            near(
                &[at.0, at.1],
                &[x, y],
                0.02,
                &format!("{mode} {:?} at {p}", way.to),
            );
        }
        checked += 1;
    }
    for one in boxes.iter().filter(|one| one.mode != "linear") {
        let path = GeometryPath {
            curve: bent(&one.mode),
            points: PathPoints::Corners,
        };
        check(&path, one.from, one.to, &one.samples, 0.02);
        checked += 1;
    }
    assert_eq!(checked, 18);
}

#[test]
fn a_part_of_a_circle_is_walked_as_flutter_walks_it() {
    let Flutter { points, boxes, .. } = samples().flutter;
    for way in &points {
        // Flutter draws a line where one side is at most two pixels.
        if way.to.0.abs().min(way.to.1.abs()) <= 2.0 && way.to.1 != 0.0 {
            continue;
        }
        for (p, &(x, y)) in steps(&way.samples) {
            let at = place(&PathCurve::CircleArc, way.to, p);
            near(
                &[at.0, at.1],
                &[x, y],
                1e-3,
                &format!("{:?} at {p}", way.to),
            );
        }
    }
    let path = |points| GeometryPath {
        curve: PathCurve::CircleArc,
        points,
    };
    for one in &boxes {
        check(
            &path(PathPoints::FacingCorners),
            one.from,
            one.to,
            &one.corners,
            1e-3,
        );
        check(
            &path(PathPoints::Center),
            one.from,
            one.to,
            &one.center,
            1e-3,
        );
    }
}

#[test]
fn a_box_stretches_as_the_mark_under_a_tab_of_flutter_does() {
    let path = GeometryPath {
        curve: PathCurve::Stretch,
        points: PathPoints::Corners,
    };
    // Flutter's `Curves.ease`.
    let curve = Easing::CubicBezier {
        points: [0.25, 0.1, 0.25, 1.0],
    };
    let eased = |progress| {
        let input = EasingInput {
            progress,
            duration_ms: 300.0,
            before: false,
        };
        ease(&curve, input)
    };
    let Flutter { indicators, .. } = samples().flutter;
    assert_eq!(indicators.len(), 4);
    for one in &indicators {
        let edges = |progress| {
            let at = frame(
                &path,
                &laid_out(one.from),
                &laid_out(one.to),
                eased(progress),
            );
            [at.x, at.y, at.x + at.width, at.y + at.height]
        };
        for (progress, expected) in steps(&one.samples) {
            // Flutter solves its curve for the time only this closely.
            let (early, late) = (edges(progress - 0.001), edges(progress + 0.001));
            for ((edge, early), late) in expected.iter().zip(early).zip(late) {
                assert!(
                    (early.min(late) - 1e-3..=early.max(late) + 1e-3).contains(edge),
                    "the mark at {progress}: {edge} is not from {early} to {late}"
                );
            }
        }
    }
}

#[test]
fn an_arc_keeps_within_its_angles_and_runs_back_on_itself() {
    let arc = |across: f64, down: f64| {
        curve(json!({ "kind": "limitedArc", "minAcross": across, "minDown": down, "max": 70 }))
    };
    // Half way, the curve is 3/8 of the height of the tip above the chord.
    let depth = |angle: f64, chord: f64| (angle / 2.0).to_radians().tan() * chord / 2.0 * 0.375;
    let half = |curve: &PathCurve, way| place(curve, way, 0.5);
    near(
        &[half(&arc(0.0, 0.0), (200.0, 0.0)).1],
        &[0.0],
        1e-9,
        "level",
    );
    let sagging = half(&arc(30.0, 0.0), (200.0, 0.0));
    near(
        &[sagging.0, sagging.1],
        &[100.0, depth(30.0, 200.0)],
        1e-6,
        "level",
    );
    let upright = half(&arc(0.0, 40.0), (0.0, 200.0));
    near(
        &[upright.0, upright.1],
        &[depth(40.0, 200.0), 100.0],
        1e-6,
        "upright",
    );
    // A quarter circle would be 90 degrees.
    let diagonal = half(&arc(0.0, 0.0), (100.0, 100.0));
    let out = depth(70.0, 100.0 * 2_f64.sqrt()) / 2_f64.sqrt();
    near(
        &[diagonal.0, diagonal.1],
        &[50.0 - out, 50.0 + out],
        1e-6,
        "steep",
    );
    for way in [(200.0, 100.0), (60.0, -140.0), (-90.0, 90.0)] {
        for p in [0.2, 0.5, 0.9] {
            let there = place(&arc(0.0, 0.0), way, p);
            let back = place(&arc(0.0, 0.0), (-way.0, -way.1), 1.0 - p);
            near(
                &[there.0 - way.0, there.1 - way.1],
                &[back.0, back.1],
                1e-6,
                "back",
            );
        }
    }
}

#[test]
fn a_pattern_is_turned_and_scaled_onto_the_way() {
    // Up to (0.5, 0.5) and down to the end, in straight lines.
    let peak = curve(json!({ "kind": "pattern", "segments": [
        [0.0, 0.0, 0.5, 0.5, 0.5, 0.5], [0.5, 0.5, 1.0, 0.0, 1.0, 0.0]
    ] }));
    let at = |way, p| {
        let point = place(&peak, way, p);
        [point.0, point.1]
    };
    near(&at((100.0, 0.0), 0.5), &[50.0, 50.0], 1e-6, "level");
    near(&at((0.0, 100.0), 0.25), &[-25.0, 25.0], 1e-6, "upright");
    near(&at((0.0, 100.0), 1.0), &[0.0, 100.0], 1e-6, "the end");
    // An easing that overshoots goes on straight.
    near(
        &at((100.0, 0.0), 1.1),
        &[110.0, -10.0],
        1e-6,
        "past the end",
    );
}

/// What `ChangeBounds` did on the Android host (scripts/platforms/android-motion.mjs).
#[derive(Deserialize)]
struct Host {
    takes: std::collections::BTreeMap<String, serde_json::Value>,
}

#[test]
fn a_box_follows_the_path_motions_of_android() {
    let host: Host = serde_json::from_str(include_str!(
        "../../../../../fixtures/native-motion/android.json"
    ))
    .expect("fixture");
    let third = 1.0 / 3.0;
    // `M10 10 L10 30 Q20 30 30 10`, as the way from (0, 0) to (1, 0).
    let pattern = json!([
        [0.0, third, 0.0, 2.0 * third, 0.0, 1.0],
        [third, 1.0, 2.0 * third, 2.0 * third, 1.0, 0.0]
    ]);
    let cases = [
        (
            "arcMotion",
            json!({ "kind": "limitedArc", "minAcross": 0, "minDown": 0, "max": 70 }),
        ),
        (
            "arcMotion-limited",
            json!({ "kind": "limitedArc", "minAcross": 40, "minDown": 30, "max": 80 }),
        ),
        (
            "patternPathMotion",
            json!({ "kind": "pattern", "segments": pattern }),
        ),
    ];
    for (name, given) in cases {
        let path = GeometryPath {
            curve: curve(given),
            points: PathPoints::Corners,
        };
        let take = &host.takes[&format!("changeBounds-{name}")];
        let frames: Vec<[f64; 5]> =
            serde_json::from_value(take["frames"].clone()).expect("a time and four edges");
        let last = frames.last().expect("frames");
        let from = laid_out([0.0, 0.0, 20.0, 20.0]);
        let to = laid_out([last[1], last[2], last[3], last[4]]);
        for [time, edges @ ..] in &frames {
            // The transition starts two frames after the call and takes 300 ms.
            let progress = ((time - 40.0) / 300.0).clamp(0.0, 1.0);
            let eased = (1.0 - (progress * std::f64::consts::PI).cos()) / 2.0;
            let at = frame(&path, &from, &to, eased);
            // Android cuts the path into lines within half a pixel of it and puts the view on
            // whole pixels, which adds as much again. A pixel is half a dp here.
            near(
                &[at.x, at.y, at.x + at.width, at.y + at.height],
                edges,
                0.5,
                &format!("{name} at {time}"),
            );
        }
    }
}

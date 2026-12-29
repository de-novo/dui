//! Verify the bar outline, including tangency at the circular notch.
use super::*;
fn outline(shape: V, top: Option<i32>, margin: bool) -> V {
    let mut around = vec![json!(["rendering.RenderBox.size",{"width":dp(400),"height":dp(80)}])];
    if let Some(top) = top {
        around.push(json!(["material.ScaffoldGeometry.floatingActionButtonArea",{"left":172,"top":top,"right":228,"bottom":top+56}]))
    }
    let mut facts = vec![json!(["material.BottomAppBar.shape", shape])];
    if margin {
        facts.push(json!(["material.BottomAppBar.notchMargin", dp(10)]))
    }
    request(json!(facts), json!(around))
}
fn segments(row: &V) -> &[V] {
    style(row, "", "boxShape").expect("outline")["clips"][0]["shape"]["boxPath"]["segments"]
        .as_array()
        .expect("segments")
}
fn axis(v: &V, name: &str) -> f64 {
    v[name]["value"].as_f64().expect("coordinate")
}
fn point(v: &V) -> [f64; 2] {
    [axis(v, "x"), axis(v, "y")]
}
fn distance([x, y]: [f64; 2], [a, b]: [f64; 2]) -> f64 {
    (x - a).hypot(y - b)
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} and {b}")
}
#[test]
fn circle_tangency_margin_and_nonintersection() {
    let circle = json!({"type":"CircularNotchedRectangle"});
    let rows = run(vec![
        outline(
            json!({"type":"CircularNotchedRectangle","inverted":false}),
            Some(-28),
            false,
        ),
        outline(
            json!({"type":"CircularNotchedRectangle","inverted":true}),
            Some(40),
            false,
        ),
        outline(circle.clone(), Some(-28), false),
        outline(circle.clone(), Some(-28), true),
        outline(circle, Some(-90), false),
    ]);
    for (row, (cy, edge)) in rows.iter().zip([(0., 32.), (68., 36.)]) {
        let path = segments(row);
        let curves: Vec<_> = path
            .iter()
            .enumerate()
            .filter(|(_, s)| s["kind"] == "quadratic")
            .collect();
        let arcs: Vec<_> = path
            .iter()
            .filter(|s| s["kind"] == "cubic")
            .map(point)
            .collect();
        let [x, y] = point(curves[0].1);
        assert!(arcs.iter().any(|p| distance(*p, [200., edge]) < 1e-3));
        for end in [[x, y], *arcs.last().expect("arc")] {
            near(distance(end, [200., cy]), 32.)
        }
        let q = curves[0].1;
        near(
            (axis(q, "x1") - x) * (200. - x) + (axis(q, "y1") - y) * (cy - y),
            0.,
        );
        near(
            axis(curves[1].1, "x") + axis(&path[curves[0].0 - 1], "x"),
            400.,
        );
    }
    assert_eq!(
        axis(&segments(&rows[2])[1], "x") - axis(&segments(&rows[3])[1], "x"),
        6.
    );
    assert_eq!(segments(&rows[4]).len(), 5);
}
fn cut(guest: V) -> V {
    json!({"type":"AutomaticNotchedShape","host":{"type":"RoundedRectangleBorder"},"guest":guest})
}
#[test]
fn automatic_guest_shapes_and_unsupported_cases() {
    let mut rounded = json!({"type":"RoundedRectangleBorder"});
    for corner in ["topLeft", "topRight", "bottomRight", "bottomLeft"] {
        for axis in ["x", "y"] {
            rounded[format!("{corner}.{axis}")] = dp(8)
        }
    }
    let circle = cut(json!({"type":"CircleBorder"}));
    let rows = run(vec![
        outline(circle.clone(), Some(-28), false),
        outline(cut(rounded), Some(-28), false),
        outline(
            json!({"type":"AutomaticNotchedShape","host":{"type":"RoundedRectangleBorder"}}),
            None,
            false,
        ),
        outline(json!({"type":"MyShape"}), Some(-28), false),
        outline(json!({"type":"CircularNotchedRectangle"}), None, false),
        outline(
            json!({"type":"AutomaticNotchedShape","host":{"type":"StarBorder"}}),
            Some(-28),
            false,
        ),
        outline(circle, Some(10), false),
    ]);
    let passes = |row: &V, points: &[[f64; 2]]| {
        for p in points {
            assert!(
                segments(row)
                    .iter()
                    .any(|s| s.get("x").is_some() && distance(point(s), *p) < 1e-3),
                "{p:?}"
            )
        }
    };
    passes(&rows[0], &[[168., 0.], [200., 32.], [232., 0.]]);
    passes(
        &rows[1],
        &[
            [168., 0.],
            [168., 24.],
            [176., 32.],
            [224., 32.],
            [232., 24.],
            [232., 0.],
        ],
    );
    assert!(
        segments(&rows[2])
            .iter()
            .all(|s| matches!(s["kind"].as_str(), Some("move" | "line" | "close")))
    );
    for (row, gap) in rows[3..].iter().zip([
        "code of the app",
        "floatingActionButtonArea",
        "StarBorder",
        "top edge",
    ]) {
        assert!(reason(row).contains(gap))
    }
}

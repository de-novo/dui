use dui_core::source_model::DrawSegment as S;
use dui_native_map::drawing::{geometry as g, swift_mesh};
use serde_json::{Value as V, json};
use std::f64::consts::{PI, TAU};

fn circle(r: f64) -> Vec<S> {
    vec![
        S::Arc {
            cx: 0.,
            cy: 0.,
            rx: r,
            ry: r,
            rotation: 0.,
            start: 0.,
            end: TAU,
            counterclockwise: false,
        },
        S::Close,
    ]
}

fn square() -> Vec<S> {
    vec![
        S::Move { x: 0., y: 0. },
        S::Line { x: 10., y: 0. },
        S::Line { x: 10., y: 10. },
        S::Line { x: 0., y: 10. },
        S::Close,
    ]
}

#[test]
fn sweeps_and_lengths() {
    assert_eq!(g::sweep(0., -PI / 2., false), 1.5 * PI);
    assert_eq!(g::sweep(0., PI / 2., true), -1.5 * PI);
    assert_eq!(g::sweep(0., 7., false), TAU);
    assert_eq!(g::sweep(1., 1., false), 0.);
    assert_eq!(g::length(&square()), 40.);
    assert!((g::length(&circle(10.)) - TAU * 10.).abs() < 0.02);
}

#[test]
fn reverse_swaps_handles_and_keeps_the_closing_edge() {
    let reversed = g::reverse(&square());
    assert_eq!(
        reversed,
        [
            S::Move { x: 0., y: 10. },
            S::Line { x: 10., y: 10. },
            S::Line { x: 10., y: 0. },
            S::Line { x: 0., y: 0. },
            S::Close
        ]
    );
    assert_eq!(g::reverse(&reversed), square());
    let c = S::Cubic {
        x1: 1.,
        y1: 2.,
        x2: 3.,
        y2: 4.,
        x: 5.,
        y: 6.,
    };
    assert_eq!(
        g::reverse(&[S::Move { x: 0., y: 0. }, c]),
        [
            S::Move { x: 5., y: 6. },
            S::Cubic {
                x1: 3.,
                y1: 4.,
                x2: 1.,
                y2: 2.,
                x: 0.,
                y: 0.
            }
        ]
    );
}

#[test]
fn trim_crosses_the_closing_edge_and_preserves_curves() {
    let s = square();
    let part = g::trim(&s, 0.25, 0.875);
    assert_eq!(g::length(&part), 25.);
    assert_eq!(part[0], S::Move { x: 10., y: 0. });
    assert_eq!(part.last(), Some(&S::Line { x: 0., y: 5. }));
    assert!(g::trim(&s, 0.5, 0.5).is_empty());
    assert_eq!(g::trim(&s, 0., 1.), s);
    let cubic = [
        S::Move { x: 0., y: 0. },
        S::Cubic {
            x1: 10.,
            y1: 0.,
            x2: 20.,
            y2: 0.,
            x: 30.,
            y: 0.,
        },
    ];
    assert!((g::length(&cubic) - 30.).abs() < 1e-6);
    assert!((g::end(&g::trim(&cubic, 0., 0.25)[1]).x - 7.5).abs() < 1e-6);
    let p = g::end(g::trim(&circle(10.), 0., 0.5).last().expect("half circle"));
    assert!((p.x + 10.).abs() < 0.001 && p.y.abs() < 0.001);
}

#[test]
fn flatten_and_count_contours() {
    let flat = g::flatten(&circle(50.), 0.6);
    assert!(
        flat.iter()
            .all(|s| matches!(s, S::Line { .. } | S::Move { .. } | S::Close))
    );
    assert!(flat.len() > 16);
    assert!((g::end(&flat[flat.len() - 2]).x - 50.).abs() < 1e-9);
    assert_eq!(g::flatten(&square(), 0.6), square());
    assert_eq!(g::contours(&square()), 1);
    assert_eq!(
        g::contours(&[square(), vec![S::Move { x: 3., y: 3. }], square()].concat()),
        2
    );
    assert_eq!(g::subpaths(&[S::Line { x: 4., y: 0. }])[0].start.x, 0.);
}

// JSON has a single numeric type. A rectangle of width 36.0 and
// one of width 36 describe the same pixels.
fn canonical(v: &V) -> V {
    match v {
        V::Number(n) => json!(n.as_f64()),
        V::Array(values) => V::Array(values.iter().map(canonical).collect()),
        V::Object(fields) => V::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), canonical(v)))
                .collect(),
        ),
        V::String(_) | V::Null | V::Bool(_) => v.clone(),
    }
}

#[test]
fn measured_mesh_sources() {
    let data: V = serde_json::from_str(include_str!(
        "../../../fixtures/mesh-gradients/swiftui.json"
    ))
    .expect("fixture");
    let cases = data["cases"].as_object().expect("cases");
    assert_eq!(cases.len(), 7);
    for (name, case) in cases {
        let got = swift_mesh::mesh(&case["given"], true).expect("mesh");
        assert_eq!(canonical(&got), canonical(&case["source"]), "{name}");
    }
}

#[test]
fn handle_bisects_the_two_adjacent_sides() {
    let points =
        [[0, 0], [3, 0], [3, 4], [0, 9], [6, 9], [9, 9]].map(|[x, y]| json!({"x":x,"y":y}));
    let mut input = json!({"width":3,"height":2,"points":points,"colors":vec![[0,0,255,255];6]});
    let paint = swift_mesh::mesh(&input, true).expect("mesh");
    let points = &paint["gradient"]["points"];
    assert_eq!(points[0].as_object().expect("vertex").len(), 3);
    let middle = &points[1];
    let k = std::f64::consts::FRAC_1_SQRT_2 / 3.;
    for (side, axis, length) in [("right", "x", 4.), ("right", "y", 4.), ("left", "x", -3.)] {
        assert!((middle[side][axis].as_f64().expect("handle") * 9. - length * k).abs() < 1e-4)
    }
    assert!(middle.get("bottom").is_none());
    input["background"] = json!([0, 0, 0, 255]);
    let paint = swift_mesh::mesh(&input, true).expect("composite");
    assert_eq!(paint["destination"]["color"], "#000000ff");
    assert_eq!(paint["source"]["kind"], "meshGradient");
    input["points"] = json!([]);
    assert!(
        swift_mesh::mesh(&input, true)
            .expect_err("no points")
            .contains("a point for each")
    );
}

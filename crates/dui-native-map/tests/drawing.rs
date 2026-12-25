use dui_core::source_model::{DrawSegment as S, FillPaint};
use dui_native_map::{
    FactValue,
    drawing::{
        compose_mesh,
        path::{self, Pen},
    },
};
use serde_json::{Value, json};
use std::f64::consts::{PI, TAU};

fn segments(text: &str) -> Vec<S> {
    path::segments(&FactValue::Text(text.into()), &mut Pen::default()).expect("valid path")
}

#[test]
fn paths_keep_the_complete_prefix_and_read_packed_flags() {
    let nodes = path::parse("M1-2.5.5 0l3 4 5 6 X").expect("prefix");
    assert_eq!(nodes.len(), 4);
    assert_eq!(nodes[1].op, "lineTo");
    assert_eq!(nodes[3].op, "relativeLineTo");
    let nodes = path::parse("M0 0a5 5 0 1020 0").expect("arc");
    let data = serde_json::to_value(&nodes[1]).expect("node");
    assert_eq!(data["largeArc"], true);
    assert_eq!(data["sweep"], false);
    assert_eq!(data["x"], 20.);
    assert!(path::parse("5 5").is_err());
    for invalid in [
        r#"[{"op":"lineTo","x":1}]"#,
        r#"[{"op":"spiralTo","x":1,"y":1}]"#,
    ] {
        assert!(
            path::segments(
                &serde_json::from_str(invalid).expect("json"),
                &mut Pen::default()
            )
            .is_err()
        )
    }
}

#[test]
fn relative_commands_and_reflection_follow_the_current_subpath() {
    let s = segments("M10 10h5v5H0V0 C1 1 2 2 3 3S5 5 6 6Q7 7 8 8T10 10");
    assert_eq!(s[1], S::Line { x: 15., y: 10. });
    assert_eq!(s[3], S::Line { x: 0., y: 15. });
    assert_eq!(
        s[6],
        S::Cubic {
            x1: 4.,
            y1: 4.,
            x2: 5.,
            y2: 5.,
            x: 6.,
            y: 6.
        }
    );
    assert_eq!(
        s[8],
        S::Quad {
            x1: 9.,
            y1: 9.,
            x: 10.,
            y: 10.
        }
    );
    assert_eq!(
        segments("M1 2T3 4")[1],
        S::Quad {
            x1: 1.,
            y1: 2.,
            x: 3.,
            y: 4.
        }
    );
    assert_eq!(segments("M1 2l5 6zl1 1")[3], S::Line { x: 2., y: 3. });
}

#[test]
fn endpoint_arcs_and_degenerate_radii() {
    let s = segments("M0 0A10 10 0 0 1 20 0");
    let S::Arc {
        cx,
        cy,
        start,
        end,
        counterclockwise,
        ..
    } = s[1]
    else {
        panic!("arc")
    };
    assert_eq!((cx, cy, counterclockwise), (10., 0., false));
    assert!((start - PI).abs() < 1e-9 && (end - TAU).abs() < 1e-9);
    assert!(matches!(
        segments("M0 0A1 1 0 0 0 20 0")[1],
        S::Arc {
            rx: 10.,
            counterclockwise: true,
            ..
        }
    ));
    assert_eq!(segments("M0 0A0 5 0 0 1 4 0")[1], S::Line { x: 4., y: 0. });
    assert_eq!(segments("M0 0A5 5 0 0 1 0 0").len(), 1);
    assert!(
        matches!(segments("M0 0A10 5 90 0 1 0 20")[1],S::Arc{rotation,..} if (rotation-PI/2.).abs()<1e-9)
    );
}

#[test]
fn measured_mesh_paints_match() {
    let table: Value = serde_json::from_str(include_str!(
        "../../../rules/controls/measured/compose-drawing.v1.json"
    ))
    .expect("measurements");
    let meshes = table["measured"]["meshes"].as_object().expect("meshes");
    assert_eq!(meshes.len(), 14);
    for (name, case) in meshes {
        let given = serde_json::from_value(case["given"].clone()).expect("input");
        let layer = compose_mesh(&given).expect("mesh");
        let expected: FillPaint = serde_json::from_value(case["paint"].clone()).expect("paint");
        assert_eq!(layer.paint, expected, "{name}");
        assert!(layer.size.is_none());
    }
}

#[test]
fn sparse_mesh_handles_and_bounds() {
    let vertex = |column, x, y| json!({"row":0,"column":column,"position":{"x":x,"y":y},"color":[255,0,0,255]});
    let mut first = vertex(0, 0., 0.);
    first["rightControlPoint"] = json!({"x":0.1,"y":0.2});
    let mesh = |vertices: Value| {
        compose_mesh(
            &serde_json::from_value(
                json!({"rows":1,"columns":2,"vertices":vertices,"hasBicubicColor":true}),
            )
            .expect("mesh input"),
        )
    };
    let layer = mesh(json!([first, vertex(1, 0.5, 0.3), vertex(2, 1., 0.)])).expect("layer");
    let FillPaint::MeshGradient(g) = layer.paint else {
        panic!("mesh")
    };
    assert!(g.points[0].left.is_none() && g.points[0].top.is_none());
    assert_eq!(g.points[0].right.expect("specified").x, 0.1);
    assert_eq!(g.points[1].right.expect("implicit").x, 0.192421);
    assert_eq!(g.points[1].left.expect("implicit").x, -0.192421);
    assert_eq!(g.points[5].color, "#00000000");
    assert!(mesh(json!([vertex(3, 1., 1.)])).is_none());
    first["color"] = json!("red");
    assert!(mesh(json!([first])).is_none());
}

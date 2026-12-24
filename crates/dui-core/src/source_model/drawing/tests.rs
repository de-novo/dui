use super::*;

#[test]
fn commands_read_and_write_their_json_form() {
    let json = serde_json::json!({
        "source": "canvas-2d", "width": 300.0, "height": 150.0,
        "commands": [
            {"op": "setTransform", "matrix": [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]},
            {"op": "fill", "fillRule": "nonzero",
             "path": {"segments": [{"kind": "move", "x": 0.0, "y": 0.0},
                                   {"kind": "line", "x": 10.0, "y": 0.0}, {"kind": "close"}]},
             "paint": {"source": {"kind": "color", "color": "#ff0000ff"},
                       "opacity": 1.0, "blend": "source-over"}},
            {"op": "unsupported", "name": "filter", "reason": "a filter is not modeled"}
        ]
    });
    let drawing: Drawing = serde_json::from_value(json.clone()).expect("drawing");
    assert_eq!(drawing.commands.len(), 3);
    assert_eq!(serde_json::to_value(&drawing).expect("json"), json);
    assert_eq!(drawing.first_non_finite(), None);
}

#[test]
fn out_of_range_values_are_found_with_their_pointer() {
    let paint = |color: &str, opacity| DrawPaint {
        source: DrawPaintSource::Color {
            color: color.into(),
        },
        opacity,
        blend: DrawBlend::SourceOver,
        shadow: None,
        antialias: true,
        dither: false,
    };
    let fill = |paint| DrawCommand::Fill {
        path: DrawPath::default(),
        paint,
        fill_rule: DrawFillRule::Nonzero,
    };
    let drawing = |commands| Drawing {
        source: DrawingSource::Canvas2d,
        width: 10.0,
        height: 10.0,
        commands,
        color_space: DrawColorSpace::Srgb,
        replaces_element: None,
    };
    assert_eq!(
        drawing(vec![fill(paint("#000000ff", 1.0))]).first_invalid(),
        None
    );
    assert_eq!(
        drawing(vec![DrawCommand::Save, fill(paint("red", 1.0))])
            .first_invalid()
            .map(|(at, _)| at),
        Some("/commands/1".to_owned())
    );
    assert!(
        drawing(vec![fill(paint("#000000ff", 2.0))])
            .first_invalid()
            .is_some()
    );
    assert!(
        drawing(vec![DrawCommand::BeginLayer {
            opacity: 1.0,
            blend: DrawBlend::SourceOver,
            filters: Vec::new(),
            filter_color_space: DrawColorSpace::Srgb,
            projection: None,
        }])
        .first_invalid()
        .is_some()
    );
    let layer = |filter| {
        drawing(vec![
            DrawCommand::BeginLayer {
                opacity: 1.0,
                blend: DrawBlend::SourceOver,
                filters: vec![filter],
                filter_color_space: DrawColorSpace::Srgb,
                projection: None,
            },
            DrawCommand::EndLayer,
        ])
        .first_invalid()
    };
    assert_eq!(layer(DrawFilter::Offset { dx: 1.0, dy: 2.0 }), None);
    assert!(
        layer(DrawFilter::Blur {
            std_deviation_x: -1.0,
            std_deviation_y: 1.0,
            past: DrawTile::Decal,
        })
        .is_some()
    );
    assert!(
        layer(DrawFilter::ColorMatrix {
            values: vec![1.0; 4]
        })
        .is_some()
    );
    assert!(
        drawing(vec![DrawCommand::EndLayer])
            .first_invalid()
            .is_some()
    );
    let mut infinite = drawing(Vec::new());
    infinite.commands.push(DrawCommand::Transform {
        matrix: [1.0, 0.0, 0.0, f64::INFINITY, 0.0, 0.0],
    });
    assert_eq!(
        infinite.first_non_finite(),
        Some("/commands/0/matrix/3".to_owned())
    );
}

#[test]
fn the_optional_parts_read_and_write_only_when_they_are_used() {
    let paint = |source: serde_json::Value| {
        serde_json::json!({
            "source": source, "opacity": 1.0, "blend": "source-over"
        })
    };
    let atlas = serde_json::json!({"kind": "asset", "asset": "atlas.png"});
    let tile = serde_json::json!({
        "kind": "image", "image": atlas, "x": 0.0, "y": 0.0,
        "tileX": "reflect", "tileY": "decal", "sourceRect": [0.0, 0.0, 8.0, 8.0]
    });
    let json = serde_json::json!({
        "source": "compose-draw-scope", "width": 40.0, "height": 30.0,
        "colorSpace": "srgb-linear",
        "commands": [
            {"op": "beginLayer", "opacity": 1.0, "blend": "source-over",
             "projection": [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.01, 0.0, 1.0],
             "filterColorSpace": "srgb-linear",
             "filters": [
                {"kind": "shadow", "color": "#000000ff", "stdDeviation": 2.0, "dx": 0.0,
                 "dy": 1.0, "inverted": true},
                {"kind": "alphaThreshold", "min": 0.5, "max": 1.0, "color": "#ff0000ff"}]},
            {"op": "content"},
            {"op": "image", "image": {"kind": "element", "element": "star"}, "x": 5.0,
             "y": 5.0, "anchor": [0.5, 0.5], "opacity": 1.0, "blend": "source-over"},
            {"op": "fill", "fillRule": "nonzero", "path": {"segments": []},
             "paint": paint(serde_json::json!({
                "kind": "composite", "destination": tile,
                "source": {"kind": "backdrop"}, "blend": "multiply"}))},
            {"op": "endLayer"}
        ]
    });
    let drawing: Drawing = serde_json::from_value(json.clone()).expect("drawing");
    assert_eq!(serde_json::to_value(&drawing).expect("json"), json);
    assert_eq!(drawing.first_invalid(), None);
    let broken = |pointer: &str, value: serde_json::Value| {
        let mut json = json.clone();
        *json.pointer_mut(pointer).expect("field") = value;
        let drawing: Drawing = serde_json::from_value(json).expect("drawing");
        drawing.first_invalid().is_some()
    };
    assert!(broken("/commands/0/projection/0", 0.0.into()));
    assert!(broken("/commands/2/anchor/0", 2.0.into()));
    assert!(broken("/commands/0/filters/1/min", 2.0.into()));
    assert!(broken(
        "/commands/3/paint/source/destination/sourceRect/2",
        0.0.into()
    ));
}

#[test]
fn a_mesh_names_its_own_points_and_colors_each_of_them() {
    let first_invalid = |change: fn(&mut DrawMesh)| {
        let mut mesh = DrawMesh {
            points: vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]],
            colors: vec!["#ff0000ff".to_owned(); 3],
            triangles: vec![[0, 1, 2]],
        };
        change(&mut mesh);
        mesh.first_invalid()
    };
    assert_eq!(first_invalid(|_| {}), None);
    assert!(first_invalid(|mesh| mesh.triangles[0][2] = 3).is_some());
    assert!(first_invalid(|mesh| mesh.colors.truncate(2)).is_some());
    assert!(first_invalid(|mesh| mesh.colors[1] = "red".to_owned()).is_some());
}

//! Mesh gradients next to the pixels of the platforms that have them.

use super::*;
use serde_json::json;

fn mesh(points: &[(f64, f64, &str)], columns: usize, more: Value) -> Mesh {
    let points = points
        .iter()
        .map(|(x, y, color)| json!({"x": x, "y": y, "color": color}))
        .collect::<Vec<_>>();
    let mut paint = json!({"kind": "meshGradient", "columns": columns,
        "rows": points.len() / (columns + 1) - 1, "points": points});
    for (name, value) in more.as_object().into_iter().flatten() {
        paint[name] = value.clone();
    }
    Mesh::new(&paint, 100.0, 100.0).expect("mesh")
}

fn close(actual: Channels, expected: Channels) {
    for (a, b) in actual.iter().zip(expected) {
        assert!((a - b).abs() < 0.004, "{actual:?} {expected:?}");
    }
}

#[test]
fn colors_run_between_the_four_corners() {
    let square = [
        (0.0, 0.0, "#000000"),
        (1.0, 0.0, "#ff0000"),
        (0.0, 1.0, "#0000ff"),
        (1.0, 1.0, "#ff00ff00"),
    ];
    let mesh = mesh(&square, 1, json!({}));
    close(mesh.color(50.0, 0.5), [0.5, 0.0, 0.005, 0.9975]);
    close(mesh.color(25.0, 75.0), [0.25, 0.0, 0.75, 0.8125]);
    close(mesh.color(99.9, 99.9), [0.999, 0.0, 0.999, 0.002]);
}

#[test]
fn a_smooth_run_differs_at_its_ends_and_where_it_turns() {
    let line = |curve: &str| {
        let row = |y: f64| {
            [
                (0.0, y, "#000000"),
                (0.5, y, "#cccccc"),
                (1.0, y, "#000000"),
            ]
        };
        let points = [row(0.0), row(1.0)].concat();
        mesh(&points, 2, json!({"curve": curve})).color(25.0, 50.0)[0]
    };
    assert!((line("linear") - 0.4).abs() < 0.004);
    // The slope is 0.4 at the first point and none at the second.
    assert!((line("smooth") - 0.45).abs() < 0.004);
    assert!((line("smoothLevel") - 0.4).abs() < 0.004);
    let ends = mesh(
        &[
            (0.0, 0.0, "#000000"),
            (1.0, 0.0, "#ffffff"),
            (0.0, 1.0, "#000000"),
            (1.0, 1.0, "#ffffff"),
        ],
        1,
        json!({"curve": "smoothLevel"}),
    );
    assert!((ends.color(25.0, 50.0)[0] - 0.15625).abs() < 0.004);
}

#[test]
fn level_runs_are_those_that_swiftui_drew() {
    // rules/controls/measured/swiftui-drawing.v1.json, `columns [0.0, 1.0, 0.5, 0.0]
    // smoothed`: 40 pixels with columns at 0, 10, 20 and 40.
    const DRAWN: [f32; 40] = [
        2., 16., 40., 72., 108., 147., 182., 215., 240., 252., 254., 250., 241., 229., 215., 200.,
        182., 165., 149., 135., 125., 117., 110., 102., 94., 85., 78., 68., 61., 52., 43., 37.,
        30., 23., 17., 12., 7., 4., 1., 0.,
    ];
    let row = |y: f64| {
        [
            (0.0, y, "#000000"),
            (0.25, y, "#ffffff"),
            (0.5, y, "#808080"),
            (1.0, y, "#000000"),
        ]
    };
    let points = [row(0.0), row(1.0)].concat();
    let mesh = mesh(&points, 3, json!({"curve": "smoothLevel"}));
    for (pixel, drawn) in DRAWN.iter().enumerate() {
        let own = mesh.color((pixel as f32 + 0.5) * 2.5, 50.0)[0] * 255.0;
        assert!((own - drawn).abs() <= 2.0, "{pixel}: {own} {drawn}");
    }
}

#[test]
fn a_steep_step_after_a_short_one_starts_as_slowly_as_in_swiftui() {
    // A SwiftUI `MeshGradient` on macOS 26, 400 pixels wide, with grays of 0.2, 0.25, 0.9,
    // 0.95 and 1 at even places. The slope at the second point is three times the step of
    // 0.05, not half of 0.7.
    const DRAWN: [(f32, f32); 12] = [
        (30., 52.),
        (70., 55.),
        (110., 72.),
        (130., 103.),
        (150., 148.),
        (170., 191.),
        (190., 223.),
        (210., 233.),
        (250., 239.),
        (290., 240.),
        (330., 247.),
        (370., 253.),
    ];
    let grays = ["#333333", "#404040", "#e6e6e6", "#f2f2f2", "#ffffff"];
    let row = |y: f64| {
        let places = [0.0, 0.25, 0.5, 0.75, 1.0];
        places
            .into_iter()
            .zip(grays)
            .map(move |(x, gray)| (x, y, gray))
    };
    let points: Vec<_> = row(0.0).chain(row(1.0)).collect();
    let mesh = mesh(&points, 4, json!({"curve": "smoothLevel"}));
    for (pixel, drawn) in DRAWN {
        let own = mesh.color((pixel + 0.5) / 4.0, 50.0)[0] * 255.0;
        assert!((own - drawn).abs() <= 2.0, "{pixel}: {own} {drawn}");
    }
}

#[test]
fn the_meshes_of_compose_have_the_pixels_that_it_drew() {
    // The desktop host mixes a color at the corners of triangles about 8 pixels apart and
    // fills them in sRGB, which is up to 12 levels off the exact color where a mix leaves
    // sRGB. An edge of the mesh is as coarse, so a few pixels beside it are not compared.
    let file = "../../rules/controls/measured/compose-drawing.v1.json";
    let text = std::fs::read_to_string(file).expect("measured file");
    let measured: Value = serde_json::from_str(&text).expect("measured facts");
    let meshes = measured["measured"]["meshes"].as_object().expect("meshes");
    for (name, facts) in meshes {
        let mesh = Mesh::new(&facts["paint"], 160.0, 160.0).expect("mesh");
        let rows = facts["argb"].as_array().expect("rows");
        let mut far = 0;
        for (row, line) in rows.iter().enumerate() {
            for (column, argb) in line.as_str().expect("row").split(' ').enumerate() {
                let argb = u32::from_str_radix(argb, 16).expect("color");
                let [alpha, red, green, blue] = argb.to_be_bytes().map(f32::from);
                let own = mesh
                    .color(column as f32 * 10.0 + 5.5, row as f32 * 10.0 + 5.5)
                    .map(|channel| channel.clamp(0.0, 1.0) * 255.0);
                // Weak pixels hold their color in few levels.
                let inked = alpha.max(own[3]) / 255.0;
                let away = [red - own[0], green - own[1], blue - own[2]]
                    .map(|channel| channel.abs() * inked)
                    .into_iter()
                    .fold((alpha - own[3]).abs(), f32::max);
                far += usize::from(away > 12.0);
            }
        }
        assert!(far <= 2, "{name}: {far} pixels");
    }
}

#[test]
fn a_bent_edge_leaves_the_tile_without_paint() {
    let points = json!([
        {"x": 0, "y": 0.5, "color": "#ff0000", "right": {"x": 0.25, "y": -0.5}},
        {"x": 1, "y": 0.5, "color": "#ff0000", "left": {"x": -0.25, "y": -0.5}},
        {"x": 0, "y": 1, "color": "#ff0000"},
        {"x": 1, "y": 1, "color": "#ff0000"},
    ]);
    let mesh = mesh(&[(0.0, 0.0, "#000000"); 4], 1, json!({ "points": points }));
    // The top of the edge is three quarters of the way to its handles.
    assert_eq!(mesh.color(50.0, 11.0)[3], 0.0);
    assert_eq!(mesh.color(50.0, 14.0)[3], 1.0);
    assert_eq!(mesh.color(2.0, 40.0)[3], 0.0);
}

#[test]
fn the_meshes_of_swiftui_have_the_pixels_that_it_drew() {
    let read = |file: &str| -> Value {
        let text = std::fs::read_to_string(format!("../../{file}")).expect("file");
        serde_json::from_str(&text).expect("facts")
    };
    let measured = read("rules/controls/measured/swiftui-drawing.v1.json");
    let fixture = read("fixtures/mesh-gradients/swiftui.json");
    for (name, case) in fixture["cases"].as_object().expect("cases") {
        let source = &case["source"];
        let [x, y, width, height] = ["x", "y", "width", "height"]
            .map(|part| source[part].as_f64().expect("a number") as f32);
        let mesh = Mesh::whole(&source["gradient"], (width, height), 1.0).expect("mesh");
        let pixels = measured["measured"]["meshes"][name]
            .as_array()
            .expect("pixels");
        // Four places a side of 40 points, or five of 400.
        let (count, first, step) = if pixels.len() == 16 {
            (4, 5.5, 10.0)
        } else {
            (5, 40.5, 80.0)
        };
        assert_eq!(pixels.len(), count * count, "{name}");
        // What SwiftUI draws in steps is up to 5 levels off where colors mix in Oklab.
        let room = if name.ends_with("perceptual") {
            5.0
        } else {
            3.0
        };
        let mut compared = 0;
        for (index, drawn) in pixels.iter().enumerate() {
            let place = |at: usize| first + step * at as f32;
            let own = mesh.color(place(index % count) - x, place(index / count) - y);
            let drawn = [0, 1, 2, 3].map(|part| drawn[part].as_f64().expect("level") as f32);
            if own[3] < 1.0 || drawn[3] < 255.0 {
                continue;
            }
            compared += 1;
            for (own, drawn) in own.iter().zip(drawn) {
                let away = (own.clamp(0.0, 1.0) * 255.0 - drawn).abs();
                assert!(away <= room, "{name} {index}: {own} {drawn}");
            }
        }
        assert!(compared >= 6, "{name}: {compared}");
    }
}

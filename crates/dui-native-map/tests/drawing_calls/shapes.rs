use super::*;
use dui_native_map::drawing::calls::{operation, symbol};
use std::collections::BTreeSet;
use std::f64::consts::FRAC_PI_2;

const VNODE: &str = "graphics.vector.VNode.draw";
fn rect() -> V {
    json!({"left":10,"top":20,"right":50,"bottom":40})
}
fn red() -> V {
    json!({"color":[255,0,0,255]})
}
fn with(mut v: V, more: V) -> V {
    for (key, value) in more.as_object().expect("fields") {
        v[key] = value.clone()
    }
    v
}

#[test]
fn the_rules_name_each_api_once_with_an_operation_that_is_drawn() {
    let rules: V = serde_json::from_str(include_str!("../../../../rules/input/drawing.v1.json"))
        .expect("rules");
    let mut seen = BTreeSet::new();
    for entry in array(&rules["entries"]) {
        let input = entry["input"].as_str().expect("an input");
        assert!(seen.insert(input), "{input} twice");
        let (platform, path) = input.split_once('/').expect("a platform");
        assert_eq!(operation(platform, path), entry["op"].as_str(), "{input}");
        // An operation the converter does not know says so, whatever its arguments.
        let commands = try_drawing(&[fact(platform, path, json!({}))], [9., 9.]);
        for c in array(&commands.map_or_else(|_| json!([]), |d| d["commands"].clone())) {
            assert_ne!(
                c["reason"], "this drawing operation is not modeled",
                "{input}"
            )
        }
    }
    assert_eq!(seen.len(), 222);
}

#[test]
fn mangled_kotlin_overloads_find_their_rule() {
    let scope = "androidx.compose.ui.graphics.drawscope.DrawScope";
    assert_eq!(
        symbol(&format!("{scope}.drawRect-n-J9OG0$default")),
        format!("{scope}.drawRect")
    );
    assert_eq!(
        operation("Compose", &format!("{scope}.drawArc-illE91I")),
        Some("arc")
    );
    assert_eq!(operation("Compose", "save"), Some("save"));
    assert_eq!(operation("Compose", &format!("{scope}.none")), None);
}

#[test]
fn shapes_become_paths_painted_by_their_style() {
    let circle = json!({"center":{"x":5,"y":5},"radius":4,"paint":{"color":[255,0,0,255],
        "style":"stroke","strokeWidth":2,"cap":"round","dash":{"intervals":[3,1],"phase":1}}});
    let drawing = drawing(
        &[
            scope(
                "drawRect-n-J9OG0",
                json!({"rect":rect(),"paint":with(red(),json!({"alpha":0.5}))}),
            ),
            scope("drawCircle", circle),
        ],
        [100., 60.],
    );
    assert_eq!(drawing["source"], "compose-draw-scope");
    let [fill, stroke] = &array(&drawing["commands"])[..] else {
        panic!("two commands")
    };
    assert_eq!(fill["op"], "fill");
    same(
        &fill["paint"],
        json!({"source":{"kind":"color","color":"#ff0000ff"},"opacity":0.5,"blend":"source-over"}),
    );
    same(
        &fill["path"]["segments"][2],
        json!({"kind":"line","x":50,"y":40}),
    );
    assert_eq!(stroke["op"], "stroke");
    same(
        &stroke["stroke"],
        json!({"width":2,"cap":"round","join":"miter","miterLimit":4,"dash":[3,1],"dashOffset":1}),
    );
    assert_eq!(stroke["path"]["segments"][0]["kind"], "arc");
}

#[test]
fn arcs_take_the_angle_unit_of_the_api_and_a_center_when_asked() {
    let arc = json!({"rect":rect(),"start":90,"sweep":-180,"useCenter":true,"paint":red()});
    let commands = draw(&[scope("drawArc", arc)], [100., 60.]);
    let segments = &commands[0]["path"]["segments"];
    assert_eq!(segments[0]["kind"], "move");
    near(&segments[1]["start"], FRAC_PI_2, 1e-12);
    near(&segments[1]["end"], -FRAC_PI_2, 1e-12);
    assert_eq!(segments[1]["counterclockwise"], true);
}

#[test]
fn a_layer_ends_at_the_restore_of_its_save_and_open_saves_are_closed() {
    let commands = draw(
        &[
            canvas("saveLayer", json!({"alpha":0.5})),
            canvas("rotate", json!({"angle":90,"pivot":{"x":10,"y":10}})),
            canvas("restore", json!({})),
            canvas("save", json!({})),
            canvas("skew", json!({"x":45,"y":0})),
        ],
        [100., 60.],
    );
    assert_eq!(
        ops(&commands),
        [
            "save",
            "beginLayer",
            "transform",
            "transform",
            "transform",
            "endLayer",
            "restore",
            "save",
            "transform",
            "restore"
        ]
    );
}

#[test]
fn what_the_model_cannot_express_is_named() {
    let commands = draw(
        &[
            canvas("enableZ", json!({})),
            canvas("clipRect", json!({"rect":rect(),"op":"union"})),
            scope(
                "drawPath",
                json!({"path":{"segments":[{"op":"conicTo"}]},"paint":red()}),
            ),
        ],
        [100., 60.],
    );
    assert_eq!(ops(&commands), ["unsupported"; 3]);
    let names: Vec<_> = commands.iter().map(|c| c["name"].clone()).collect();
    assert_eq!(
        names,
        [
            "androidx.compose.ui.graphics.Canvas.enableZ",
            "clipRect",
            "path"
        ]
    );
}

#[test]
fn a_broken_record_is_refused_as_a_whole() {
    let size = [10., 10.];
    assert_eq!(
        try_drawing(&[], size),
        Err("Expected recorded drawing facts".into())
    );
    let radius = |name, value| try_drawing(&[scope(name, value)], size);
    for (name, value) in [
        ("drawRect", json!({"rect":{"left":1,"top":2,"right":3}})),
        ("drawCircle", json!({"center":{"x":5,"y":5},"paint":red()})),
        (
            "drawRect",
            json!({"rect":rect(),"paint":{"style":"stroke","cap":"flat"}}),
        ),
    ] {
        assert!(radius(name, value.clone()).is_err(), "{name} {value}")
    }
    let negative = json!({"imageFilter":{"kind":"blur","sigmaX":-2,"sigmaY":2,"tileMode":"decal"}});
    assert!(try_drawing(&[canvas("saveLayer", negative)], size).is_err());
}

#[test]
fn a_vector_image_draws_its_groups_and_paths_scaled_from_the_viewport() {
    let path = json!({"path":{"data":"M2 2h20v20H2z","fillType":"evenodd"},"fill":red(),
        "fillAlpha":0.5,"stroke":{"color":[0,0,255,255]},"strokeWidth":2,"cap":"round"});
    let group = json!({"rotation":90,"pivot":{"x":12,"y":12},"clip":{"data":"M0 0H24V12H0z"},
        "children":[{"path":path}]});
    let image = json!({"rect":{"left":0,"top":0,"right":48,"bottom":48},
        "viewport":{"width":24,"height":24},"root":{"children":[{"group":group}]}});
    let commands = draw(&[compose(VNODE, image)], [48., 48.]);
    assert_eq!(
        ops(&commands),
        [
            "save",
            "transform",
            "transform",
            "save",
            "transform",
            "clip",
            "fill",
            "stroke",
            "restore",
            "restore"
        ]
    );
    same(&commands[2]["matrix"], json!([2, 0, 0, 2, 0, 0]));
    // Rotation about the pivot: T(p) R T(-p).
    for (n, expected) in array(&commands[4]["matrix"])
        .iter()
        .zip([0., 1., -1., 0., 24., 0.])
    {
        near(n, expected, 1e-9)
    }
    assert_eq!(commands[6]["fillRule"], "evenodd");
    assert_eq!(commands[6]["paint"]["opacity"], 0.5);
    assert_eq!(commands[7]["stroke"]["width"], 2.);
    assert_eq!(commands[7]["stroke"]["cap"], "round");
}

#[test]
fn a_tinted_vector_image_keeps_its_shape_in_the_tint_color() {
    let image = json!({"rect":rect(),"viewport":{"width":4,"height":2},"alpha":0.5,
        "tint":{"color":[0,128,0,255]},
        "root":{"children":[{"path":{"path":{"data":"M0 0h4v2z"},"fill":red()}}]}});
    let commands = draw(&[compose(VNODE, image)], [60., 60.]);
    assert_eq!(of(&commands, "beginLayer")[0]["opacity"], 0.5);
    let fills = of(&commands, "fill");
    let tint = &fills[fills.len() - 1]["paint"];
    assert_eq!(tint["blend"], "source-in");
    assert_eq!(tint["source"]["color"], "#008000ff");
}

fn vector_path(path: V, side: f64) -> Vec<V> {
    let image = json!({"rect":{"left":0,"top":0,"right":side,"bottom":side},
        "viewport":{"width":side,"height":side},"root":{"children":[{"path":path}]}});
    draw(&[compose(VNODE, image)], [60., 60.])
}

#[test]
fn what_a_vector_image_needs_beyond_the_model_is_reported_by_name() {
    for (path, expected) in [
        (
            json!({"path":{"data":"M0 0h4"},"fill":red(),"stroke":red(),"trimEnd":0.5,"strokeWidth":1}),
            "a filled trimmed vector path is not modeled",
        ),
        (
            json!({"path":{"data":"M0 0h4M0 1h4"},"stroke":red(),"trimEnd":0.5,"strokeWidth":1}),
            "a trimmed vector path of more than one contour is not modeled",
        ),
        (
            json!({"path":{"data":"M0 0h4"},"stroke":red()}),
            "a hairline stroke (width 0) is not modeled",
        ),
    ] {
        let commands = vector_path(path, 4.);
        let reported = of(&commands, "unsupported");
        assert_eq!(reported.len(), 1);
        assert_eq!(reported[0]["reason"], expected);
    }
}

#[test]
fn a_trimmed_vector_path_strokes_the_kept_part_past_the_end_from_the_start() {
    let stroke = |trim| {
        let path = json!({"path":{"data":"M0 0H40V40H0Z"},"stroke":red(),"strokeWidth":2});
        let commands = vector_path(with(path, trim), 40.);
        of(&commands, "stroke")[0]["path"]["segments"].clone()
    };
    same(
        &stroke(json!({"trimEnd":0.25})),
        json!([{"kind":"move","x":0,"y":0},{"kind":"line","x":40,"y":0}]),
    );
    // Shifted by 0.875, the quarter runs over the closing edge into the first one.
    let wrapped = stroke(json!({"trimEnd":0.25,"trimOffset":0.875}));
    let wrapped = array(&wrapped);
    same(&wrapped[0], json!({"kind":"move","x":0,"y":20}));
    same(
        &wrapped[wrapped.len() - 1],
        json!({"kind":"line","x":20,"y":0}),
    );
}

#[test]
fn recorded_paths_take_path_data_nodes_and_strings() {
    let path = json!({"segments":[{"op":"moveTo","x":0,"y":0},{"op":"relativeHorizontalTo","x":5},
        {"op":"svg","data":"M10 10v5"},{"op":"relativeReflectiveQuadTo","x":1,"y":1}]});
    let commands = draw(
        &[scope("drawPath", json!({"path":path,"paint":red()}))],
        [60., 60.],
    );
    same(
        &commands[0]["path"]["segments"],
        json!([{"kind":"move","x":0,"y":0},{"kind":"line","x":5,"y":0},{"kind":"move","x":10,"y":10},
            {"kind":"line","x":10,"y":15},{"kind":"quad","x1":10,"y1":15,"x":11,"y":16}]),
    );
}

#[test]
fn text_the_platform_lays_out_becomes_a_text_box_at_its_rectangle_or_point() {
    let font = json!({"families":["sans-serif"],"size":12});
    let commands = draw(
        &[
            compose(
                "text.TextPainterKt.drawText-d8-rzKo",
                json!({"text":"Hello there","rect":rect(),"font":font,"paint":red(),"align":"center","maxLines":2}),
            ),
            fact(
                "iOS",
                "SwiftUICore.GraphicsContext.draw(_:in:)",
                json!({"text":"Hi","point":{"x":5,"y":6},"anchor":{"x":0.5,"y":0.5},"font":font}),
            ),
        ],
        [60., 60.],
    );
    let [box_, point] = &commands[..] else {
        panic!("two texts")
    };
    assert_eq!(ops(&commands), ["textBox"; 2]);
    same(
        &json!([box_["x"], box_["y"], box_["width"], box_["height"]]),
        json!([10, 20, 40, 20]),
    );
    same(&box_["anchor"], json!([0, 0]));
    assert_eq!(box_["align"], "center");
    assert_eq!(box_["maxLines"], 2);
    same(
        &json!([point["x"], point["y"], point["anchor"]]),
        json!([5, 6, [0.5, 0.5]]),
    );
    assert_eq!(point.get("width"), None);
}

#[test]
fn points_draw_as_dots_or_squares_line_pairs_or_one_polyline_by_their_mode() {
    let draw = |mode, cap, width| {
        let paint = json!({"color":[255,0,0,255],"strokeWidth":width,"cap":cap,"style":"stroke"});
        let points = json!({"mode":mode,"points":[10,10,30,10,30,30],"paint":paint});
        draw(&[scope("drawPoints", points)], [60., 60.])
    };
    let squares = draw("points", "butt", 4);
    assert_eq!(squares[0]["op"], "fill");
    let segments = &squares[0]["path"]["segments"];
    same(&segments[0], json!({"kind":"move","x":8,"y":8}));
    same(&segments[1], json!({"kind":"line","x":12,"y":8}));
    let dots = draw("points", "round", 4);
    let segments = array(&dots[0]["path"]["segments"]);
    assert_eq!(segments.iter().filter(|s| s["kind"] == "arc").count(), 3);
    assert_eq!(segments[0]["rx"], 2.);
    // Lines take pairs and ignore an odd last point.
    let lines = draw("lines", "butt", 4);
    assert_eq!(lines[0]["op"], "stroke");
    same(
        &lines[0]["path"]["segments"],
        json!([{"kind":"move","x":10,"y":10},{"kind":"line","x":30,"y":10}]),
    );
    let polygon = draw("polygon", "butt", 4);
    assert_eq!(array(&polygon[0]["path"]["segments"]).len(), 3);
    assert_eq!(
        reason(&draw("points", "butt", 0)),
        "a hairline point (width 0) is not modeled"
    );
}

#[test]
fn a_graphics_layer_replays_its_facts_placed_clipped_and_composited() {
    let layer = |v| {
        compose(
            "graphics.layer.GraphicsLayerKt.drawLayer",
            json!({"layer":v}),
        )
    };
    let commands = draw(
        &[layer(
            json!({"topLeft":{"x":10,"y":20},"size":{"width":40,"height":20},"alpha":0.5,
            "rotation":90,"clip":true,
            "facts":[scope("drawRect", json!({"rect":rect(),"paint":red()}))]}),
        )],
        [100., 60.],
    );
    assert_eq!(
        ops(&commands),
        [
            "save",
            "transform",
            "clip",
            "beginLayer",
            "fill",
            "endLayer",
            "restore"
        ]
    );
    // Rotated a quarter turn about its center (20, 10), placed at (10, 20).
    let m: Vec<f64> = serde_json::from_value(commands[1]["matrix"].clone()).expect("matrix");
    let at = |x, y| [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]].map(f64::round);
    assert_eq!(at(20., 10.), [30., 30.]);
    assert_eq!(at(0., 0.), [40., 10.]);
    assert_eq!(commands[3]["opacity"], 0.5);
    assert_eq!(
        reason(&draw(
            &[layer(json!({"rotationX":30,"facts":[]}))],
            [10., 10.]
        )),
        "a graphics layer rotated about x or y needs a perspective transform"
    );
}

#[test]
fn a_gradient_says_how_it_continues_past_its_ends() {
    let source = |more| {
        let shader = json!({"kind":"linear","from":{"x":0,"y":0},"to":{"x":10,"y":0},
            "colors":[[255,0,0,255],[0,0,255,255]]});
        let paint = json!({"shader":with(shader, more)});
        let fact = scope("drawRect", json!({"rect":rect(),"paint":paint}));
        draw(&[fact], [100., 60.])[0]["paint"]["source"].clone()
    };
    assert_eq!(source(json!({})).get("spread"), None);
    for (more, spread) in [
        (json!({"tileMode":"repeated"}), "repeat"),
        (json!({"options":["mirror"]}), "reflect"),
        (json!({"tileMode":"decal"}), "decal"),
    ] {
        assert_eq!(source(more)["spread"], spread)
    }
    assert_eq!(
        source(json!({"options":["linearColor"]}))["colorSpace"],
        "srgb-linear"
    );
}

#[test]
fn a_uikit_frame_fills_a_point_wide_band_inside_the_rectangle() {
    let frame = json!({"rect":{"left":10,"top":10,"right":30,"bottom":20},"paint":red()});
    let commands = draw(&[fact("iOS", "UIKit.UIRectFrame(_:)", frame)], [40., 30.]);
    assert_eq!(ops(&commands), ["fill"]);
    assert_eq!(commands[0]["fillRule"], "evenodd");
    let starts: Vec<_> = array(&commands[0]["path"]["segments"])
        .iter()
        .filter(|s| s["kind"] == "move")
        .map(point)
        .collect();
    assert_eq!(starts, [[10., 10.], [11., 11.]]);
}

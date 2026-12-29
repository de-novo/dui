//! What a call leaves for the calls after it, and the element's own content.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI};

const SIZE: [f64; 2] = [40., 20.];
fn flutter(path: &str, value: V) -> V {
    fact("Flutter", path, value)
}
fn painted(paint: V) -> V {
    let rect = json!({"left":1,"top":2,"right":5,"bottom":6});
    canvas("drawRect", json!({"rect":rect,"paint":paint}))
}
fn fill() -> V {
    painted(json!({"color":"#ff0000"}))
}
fn add(filter: V) -> V {
    let options = filter["options"].clone();
    swift(
        "addFilter(_:options:)",
        json!({"filter":filter,"options":options}),
    )
}
fn scale(x: i32, y: i32) -> V {
    swift("scaleBy(x:y:)", json!({"x":x,"y":y}))
}
fn save() -> V {
    json!({"path":"save"})
}
fn restore() -> V {
    json!({"path":"restore"})
}

#[test]
fn a_filter_works_on_every_later_operation_alone_in_the_space_where_it_was_added() {
    let commands = draw(
        &[
            scale(2, 2),
            add(json!({"kind":"shadow","color":"#0000ff","radius":3,"x":1,"y":0})),
            scale(2, 1),
            painted(json!({"color":"#ff0000","alpha":0.5,"blend":"multiply"})),
            fill(),
        ],
        SIZE,
    );
    let layers = of(&commands, "beginLayer");
    let look = |v: &V| json!([v["opacity"], v["blend"]]);
    assert_eq!(layers.len(), 2);
    same(&look(layers[0]), json!([0.5, "multiply"]));
    same(&look(layers[1]), json!([1, "source-over"]));
    same(
        &layers[0]["filters"],
        json!([{"kind":"shadow","color":"#0000ffff","stdDeviation":6,"dx":2,"dy":0}]),
    );
    for fill in of(&commands, "fill") {
        same(&look(&fill["paint"]), json!([1, "source-over"]))
    }
}

#[test]
fn the_filter_added_last_works_first_and_a_clip_cuts_at_its_own_place_among_them() {
    let rect = json!({"left":0,"top":0,"right":9,"bottom":9});
    let path = json!({"segments":[{"op":"addRect","rect":rect}]});
    let commands = draw(
        &[
            add(json!({"kind":"blur","radius":1})),
            swift("clip(to:style:)", json!({"path":path})),
            add(json!({"kind":"brightness","amount":0.25})),
            fill(),
        ],
        SIZE,
    );
    assert_eq!(
        ops(&commands),
        [
            "save",
            "setTransform",
            "beginLayer",
            "setTransform",
            "clip",
            "setTransform",
            "beginLayer",
            "setTransform",
            "fill",
            "endLayer",
            "endLayer",
            "restore"
        ]
    );
    let layers = of(&commands, "beginLayer");
    assert_eq!(layers[0]["filters"][0]["kind"], "blur");
    assert_eq!(layers[1]["filters"][0]["kind"], "colorMatrix");
}

#[test]
fn a_layer_is_filtered_as_one_and_what_is_drawn_in_it_starts_without_filters() {
    let commands = draw(
        &[
            save(),
            add(json!({"kind":"blur","radius":1})),
            swift("drawLayer(content:)", json!({})),
            fill(),
            fill(),
            restore(),
            restore(),
            fill(),
        ],
        SIZE,
    );
    let layers = of(&commands, "beginLayer");
    assert_eq!(layers.len(), 2);
    let filtered = layers.iter().filter(|l| l.get("filters").is_some());
    assert_eq!(filtered.count(), 1);
    assert_eq!(ops(&commands).last(), Some(&"fill"));
}

#[test]
fn the_shadow_of_what_is_empty_takes_the_alpha_of_the_shapes_color() {
    let shadow = json!({"kind":"shadow","color":"#0000ff","radius":0,"options":["invertsAlpha"]});
    let commands = draw(&[add(shadow), painted(json!({"color":"#ff000080"}))], SIZE);
    let shade = of(&commands, "beginLayer")
        .into_iter()
        .find(|l| l.get("filters").is_some())
        .expect("a shadow");
    same(
        &shade["filters"][0],
        json!({"kind":"shadow","color":"#0000ff80","stdDeviation":0,"dx":0,"dy":0,"only":true,
            "inverted":true}),
    );
    let colors: Vec<_> = of(&commands, "fill")
        .iter()
        .map(|c| c["paint"]["source"]["color"].clone())
        .collect();
    assert_eq!(colors, ["#ff0000ff", "#ff000080"]);
}

#[test]
fn a_clip_to_a_layer_keeps_or_removes_the_alpha_of_what_the_layer_draws() {
    let mask = json!({"opacity":0.5,"options":["inverse"],
        "facts":[painted(json!({"color":"#00ff00"}))]});
    let commands = draw(
        &[swift("clipToLayer(opacity:options:)", mask), fill()],
        SIZE,
    );
    let looks: Vec<_> = of(&commands, "beginLayer")
        .iter()
        .map(|l| json!([l["opacity"], l["blend"]]))
        .collect();
    same(
        &json!(looks),
        json!([[1, "source-over"], [0.5, "destination-out"]]),
    );
}

#[test]
fn the_color_filters_are_the_measured_matrices() {
    let color = [0.6, 0.3, 0.3];
    // What SwiftUI drew for that color on macOS 26.
    for (filter, measured) in [
        (
            json!({"kind":"brightness","amount":0.2}),
            [204., 128., 128.],
        ),
        (json!({"kind":"contrast","amount":1.5}), [166., 51., 51.]),
        (json!({"kind":"saturation","amount":0.5}), [123., 85., 85.]),
        (json!({"kind":"grayscale","amount":1}), [93., 93., 93.]),
        (
            json!({"kind":"hueRotation","angle":FRAC_PI_2}),
            [77., 104., 33.],
        ),
        (
            json!({"kind":"colorInvert","amount":0.25}),
            [140., 102., 102.],
        ),
        (
            json!({"kind":"colorMultiply","color":[128,64,255,128]}),
            [77., 19., 77.],
        ),
    ] {
        let commands = draw(&[add(filter.clone()), fill()], SIZE);
        let values = &of(&commands, "beginLayer")[0]["filters"][0]["values"];
        for (row, expected) in measured.iter().enumerate() {
            let m = |k: usize| values[row * 5 + k].as_f64().expect("a number");
            let sum: f64 = (0..3).map(|k| m(k) * color[k]).sum();
            let value = (255. * (sum + m(4))).round();
            assert!((value - expected).abs() <= 1., "{filter}: {value}")
        }
    }
}

#[test]
fn what_is_drawn_under_a_projective_matrix_is_a_layer_seen_through_it() {
    // Compose's Matrix with Perspective0 = 0.01, after a move by 10.
    let matrix = json!([1, 0, 0, 0.01, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    let commands = draw(
        &[
            save(),
            canvas("translate", json!({"x":10,"y":0})),
            canvas("concat", json!({"matrix":matrix})),
            fill(),
            restore(),
            fill(),
        ],
        SIZE,
    );
    assert_eq!(
        ops(&commands),
        [
            "save",
            "transform",
            "beginLayer",
            "fill",
            "endLayer",
            "restore",
            "fill"
        ]
    );
    let p: Vec<f64> =
        serde_json::from_value(commands[2]["projection"].clone()).expect("a projection");
    // The point at 10 stays, the one at 30 comes to 10 + 20 / 1.2.
    for (x, expected) in [(10., 10.), (30., 10. + 20. / 1.2)] {
        near(
            &json!((p[0] * x + p[2]) / (p[6] * x + p[8])),
            expected,
            1e-9,
        )
    }
    let flat = json!([2, 0, 5, 0, 0, 3, 7, 0, 1, 1, 1, 0, 4, 6, 9, 1]);
    let commands = draw(&[canvas("concat", json!({"matrix":flat}))], SIZE);
    same(&commands[0]["matrix"], json!([2, 0, 0, 3, 4, 6]));
}

#[test]
fn the_content_is_drawn_once_over_its_backgrounds_and_under_its_foregrounds() {
    let facts = json!([fill()]);
    let painter = "widgets.CustomPaint.foregroundPainter";
    let above = draw(&[flutter(painter, json!({"facts":facts}))], SIZE);
    assert_eq!(ops(&above), ["content", "save", "fill", "restore"]);
    let bounds = json!([{"left":3,"top":4},{"left":0,"top":20}]);
    let both = draw(
        &[
            compose(
                "text.DrawAnnotation.drawBehind",
                json!({"facts":facts,"bounds":bounds}),
            ),
            compose("text.DrawAnnotation.drawOver", json!({"facts":facts})),
        ],
        SIZE,
    );
    assert_eq!(of(&both, "content").len(), 1);
    assert_eq!(both[8]["op"], "content");
    same(&both[1]["matrix"], json!([1, 0, 0, 1, 3, 4]));
    let content = compose("graphics.drawscope.ContentDrawScope.drawContent", json!({}));
    let own = draw(&[fill(), content, fill()], SIZE);
    assert_eq!(ops(&own), ["fill", "content", "fill"]);
}

#[test]
fn the_calls_of_a_flutter_painter_draw_as_skia_draws_them() {
    let call = |name: &str, value| flutter(&format!("dart:ui.Canvas.{name}"), value);
    let rect = json!({"left":0,"top":0,"right":40,"bottom":20});
    let paint = json!({"color":"#336699"});
    let line = json!({"segments":[{"op":"moveTo","x":0,"y":0},{"op":"lineTo","x":9,"y":9}]});
    let commands = draw(
        &[
            call("save", json!({})),
            call("translate", json!({"x":4,"y":2})),
            call("rotate", json!({"angle":FRAC_PI_2})),
            call("scale", json!({"x":2})),
            call("skew", json!({"x":0.5,"y":0})),
            call("clipRect", json!({"rect":rect})),
            call("drawRect", json!({"rect":rect,"paint":paint})),
            call(
                "drawRRect",
                json!({"rect":rect,"rx":4,"ry":4,"paint":paint}),
            ),
            call("drawOval", json!({"rect":rect,"paint":paint})),
            call(
                "drawCircle",
                json!({"center":{"x":9,"y":9},"radius":4,"paint":paint}),
            ),
            call(
                "drawArc",
                json!({"rect":rect,"start":0,"sweep":PI,"useCenter":true,"paint":paint}),
            ),
            call(
                "drawLine",
                json!({"from":{"x":0,"y":0},"to":{"x":9,"y":9},"paint":paint}),
            ),
            call(
                "drawPath",
                json!({"path":line,"paint":{"color":"#336699","style":"stroke","strokeWidth":2}}),
            ),
            call("drawColor", json!({"color":"#ffffff"})),
            call("restore", json!({})),
        ],
        SIZE,
    );
    let counts = ["unsupported", "fill", "stroke"].map(|op| of(&commands, op).len());
    assert_eq!(counts, [0, 6, 2]);
    // The angles of `dart:ui` are radians: a quarter turn.
    for (n, expected) in array(&commands[3]["matrix"])
        .iter()
        .zip([0., 1., -1., 0., 0., 0.])
    {
        near(n, expected, 1e-6)
    }
}

#[test]
fn particles_are_turned_and_tinted_sprites_as_many_as_were_spawned() {
    let sprite = json!({"rect":{"left":0,"top":0,"right":8,"bottom":8},"asset":"dot.png"});
    let one = json!({"centerX":10,"centerY":10,"width":4,"height":4});
    let mut red = one.clone();
    red["color"] = json!("#ff0000");
    let drawn = |more: V| {
        let mut v =
            json!({"atlas":{"width":8,"height":8,"sprites":[sprite]},"particles":[one,red]});
        for (key, value) in more.as_object().expect("fields") {
            v[key] = value.clone()
        }
        let path = "androidx.compose.foundation.particles.ParticlesKt.particles";
        let commands = draw(&[fact("Compose", path, v)], SIZE);
        ops(&commands)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let mut marks = drawn(json!({}));
    marks.retain(|op| op == "image" || op == "fill");
    assert_eq!(marks, ["image", "image", "fill"]);
    let images = drawn(json!({"maxParticles":1}));
    assert_eq!(images.iter().filter(|op| *op == "image").count(), 1);
    let none = json!({"emitter":{"particlesPerSecond":2},"seconds":0.4});
    assert_eq!(drawn(none).len(), 0);
    assert_eq!(drawn(json!({"particles":null})), ["unsupported"]);
}

#[test]
fn a_shader_mask_is_a_paint_over_the_content_in_one_layer() {
    let shader = json!({"kind":"linear","from":{"x":0,"y":0},"to":{"x":40,"y":0},
        "colors":["#000000","#ffffff"]});
    let rect = json!({"left":0,"top":0,"right":40,"bottom":20});
    let commands = draw(
        &[flutter(
            "rendering.ShaderMaskLayer.shader",
            json!({"rect":rect,"shader":shader}),
        )],
        SIZE,
    );
    assert_eq!(
        ops(&commands),
        ["beginLayer", "content", "fill", "endLayer"]
    );
    assert_eq!(commands[2]["paint"]["blend"], "modulate");
}

#[test]
fn a_linear_canvas_mixes_its_colors_in_linear_light() {
    let space = |mode| {
        let mode = fact(
            "macOS",
            "SwiftUICore.Canvas.colorMode",
            json!({"mode":mode}),
        );
        drawing(&[mode, fill()], SIZE).get("colorSpace").cloned()
    };
    assert_eq!(space("linear"), Some(json!("srgb-linear")));
    assert_eq!(space("nonLinear"), None);
}

#[test]
fn a_rounded_superellipse_clips_a_flutter_layer() {
    let part = json!({"op":"addRSuperellipse","rect":{"left":2,"top":0,"right":42,"bottom":40},
        "radii":[{"x":10,"y":10}]});
    let commands = draw(
        &[flutter(
            "rendering.ClipRSuperellipseLayer.clipRSuperellipse",
            json!({"path":{"segments":[part]}}),
        )],
        [44., 40.],
    );
    assert_eq!(commands[0]["op"], "clip");
    same(
        &commands[0]["path"]["segments"][0],
        json!({"kind":"move","x":22,"y":0}),
    );
}

#[test]
fn a_mesh_paint_keeps_its_opacity() {
    let points = json!([{"x":0,"y":0},{"x":40,"y":0},{"x":0,"y":40},{"x":40,"y":40}]);
    let colors = json!([
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255]
    ]);
    let shader = json!({"kind":"mesh","width":2,"height":2,"points":points,"colors":colors});
    let rect = json!({"left":0,"top":0,"right":40,"bottom":40});
    let commands = draw(
        &[canvas(
            "drawRect",
            json!({"rect":rect,"paint":{"shader":shader,"alpha":0.5}}),
        )],
        [40., 40.],
    );
    assert_eq!(commands[0]["paint"]["source"]["kind"], "meshGradient");
    assert_eq!(commands[0]["paint"]["opacity"], 0.5);
}

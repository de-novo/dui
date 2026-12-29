//! Filters of layers, shadows of outlines and what a path effect makes of a line.
use super::*;
use std::f64::consts::FRAC_1_SQRT_2;

fn rect() -> V {
    json!({"left":10,"top":20,"right":50,"bottom":40})
}
/// A layer with an image filter after some moves of the space.
fn filtered(moves: &[V], filter: V) -> Vec<V> {
    let layer = canvas("saveLayer", json!({"imageFilter":filter}));
    draw(&[moves, &[layer]].concat(), [40., 20.])
}
fn concat(matrix: [f64; 6]) -> V {
    canvas("concat", json!({"matrix":matrix}))
}
/// A replayed layer of a size, in a drawing of 40 by 20.
fn replayed(size: [i32; 2], more: V) -> Vec<V> {
    let mut layer = json!({"size":{"width":size[0],"height":size[1]},"facts":[]});
    for (key, value) in more.as_object().expect("fields") {
        layer[key] = value.clone()
    }
    let path = "graphics.layer.GraphicsLayerKt.drawLayer";
    draw(&[compose(path, json!({"layer":layer}))], [40., 20.])
}

#[test]
fn effects_become_filters_the_inner_one_of_a_chain_first() {
    let chain = json!({"kind":"chain","outer":{"kind":"offset","x":2,"y":3},
        "inner":{"kind":"blur","sigmaX":4,"sigmaY":1,"tileMode":"decal"}});
    same(
        &filtered(&[], chain)[1]["filters"],
        json!([{"kind":"blur","stdDeviationX":4,"stdDeviationY":1},{"kind":"offset","dx":2,"dy":3}]),
    );
    says(
        &filtered(&[], json!({"kind":"blur","sigmaX":4})),
        "edge mode",
    );
}

#[test]
fn a_blur_radius_is_measured_and_its_layer_goes_on_past_the_edges_by_default() {
    let blur = |more: V| {
        let mut blur = json!({"kind":"blur","radiusX":8,"radiusY":0});
        blur["tileMode"] = more;
        json!({"renderEffect":blur})
    };
    let whole = replayed([40, 20], blur(V::Null));
    let filter = &of(&whole, "beginLayer")[0]["filters"][0];
    assert_eq!(filter["past"], "pad");
    near(&filter["stdDeviationX"], 5.1188, 1e-9);
    assert_eq!(filter["stdDeviationY"], 0.);
    assert_eq!(filter.as_object().expect("a filter").len(), 4);
    let part = replayed([20, 20], blur(V::Null));
    assert_eq!(
        of(&part, "unsupported")[0]["reason"],
        "a blur that continues the edges of a layer other than the whole drawing is not modeled"
    );
    let decal = replayed([20, 20], blur(json!("decal")));
    assert_eq!(of(&decal, "beginLayer")[0]["filters"][0].get("past"), None);
}

#[test]
fn the_offsets_of_a_color_matrix_move_from_0_to_255_into_0_to_1() {
    let filter = |v| draw(&[canvas("saveLayer", json!({"colorFilter":v}))], [40., 20.]);
    let values: Vec<_> = (0..20).map(|at| if at % 5 == 4 { 51 } else { 1 }).collect();
    let commands = filter(json!({"kind":"matrix","values":values}));
    let out = &commands[1]["filters"][0]["values"];
    assert_eq!(out[4], 0.2);
    assert_eq!(out[0], 1.);
    says(&filter(json!({"kind":"tint"})), "not modeled");
    assert_eq!(filter(V::Null)[1].get("filters"), None);
}

#[test]
fn filters_move_into_the_space_of_the_drawing_by_the_transform_of_their_layer() {
    let chain = json!({"kind":"chain","inner":{"kind":"offset","x":3,"y":0},
        "outer":{"kind":"blur","sigmaX":4,"sigmaY":1,"tileMode":"decal"}});
    let commands = draw(
        &[
            canvas("save", json!({})),
            concat([0., 2., -2., 0., 5., 5.]),
            canvas("saveLayer", json!({"imageFilter":chain})),
            canvas("restore", json!({})),
            canvas("restore", json!({})),
            canvas(
                "saveLayer",
                json!({"imageFilter":{"kind":"offset","x":3,"y":0}}),
            ),
        ],
        [40., 20.],
    );
    let layers = of(&commands, "beginLayer");
    same(
        &layers[0]["filters"],
        json!([{"kind":"offset","dx":0,"dy":6},{"kind":"blur","stdDeviationX":2,"stdDeviationY":8}]),
    );
    // After the restore the transform is the drawing's own again.
    same(
        &layers[1]["filters"],
        json!([{"kind":"offset","dx":3,"dy":0}]),
    );
    let turn = FRAC_1_SQRT_2;
    let turned = |y| {
        let blur = json!({"kind":"blur","sigmaX":2,"sigmaY":y,"tileMode":"decal"});
        filtered(&[concat([turn, turn, -turn, turn, 0., 0.])], blur)
    };
    let even = turned(2);
    near(
        &of(&even, "beginLayer")[0]["filters"][0]["stdDeviationX"],
        2.,
        1e-9,
    );
    let uneven = turned(1);
    assert_eq!(uneven[2]["op"], "unsupported");
    assert_eq!(uneven[3]["op"], "beginLayer");
    assert_eq!(uneven[3].get("filters"), None);
}

#[test]
fn the_render_effect_and_color_filter_of_a_graphics_layer_filter_it() {
    let commands = replayed(
        [40, 20],
        json!({"rotation":90,"renderEffect":{"kind":"offset","x":5,"y":0},
            "colorFilter":{"kind":"matrix","values":vec![0; 20]}}),
    );
    // A quarter turn moves the layer's x axis onto the drawing's y axis.
    let filters = &of(&commands, "beginLayer")[0]["filters"];
    near(&filters[0]["dx"], 0., 1e-9);
    near(&filters[0]["dy"], 5., 1e-9);
    assert_eq!(filters[1]["kind"], "colorMatrix");
}

#[test]
fn the_paint_of_a_saved_layer_filters_it_and_a_mask_filter_blurs_its_shape() {
    let blur = json!({"kind":"blur","sigmaX":2,"sigmaY":2,"tileMode":"decal"});
    let paint = json!({"color":[255,0,0,255],
        "maskFilter":{"kind":"blur","style":"outer","sigma":3}});
    let commands = draw(
        &[
            canvas("saveLayer", json!({"alpha":1,"imageFilter":blur})),
            canvas("restore", json!({})),
            scope("drawRect", json!({"rect":rect(),"paint":paint})),
        ],
        [100., 60.],
    );
    same(
        &commands[1]["filters"],
        json!([{"kind":"blur","stdDeviationX":2,"stdDeviationY":2}]),
    );
    let blurred = &commands[4..];
    assert_eq!(
        ops(blurred),
        [
            "beginLayer",
            "beginLayer",
            "fill",
            "endLayer",
            "fill",
            "endLayer"
        ]
    );
    assert_eq!(blurred[2]["paint"]["blend"], "source-over");
    assert_eq!(blurred[4]["paint"]["blend"], "destination-out");
    same(
        &blurred[1]["filters"],
        json!([{"kind":"blur","stdDeviationX":3,"stdDeviationY":3}]),
    );
}

fn shadow(inner: bool, outline: V, shadow: V) -> Vec<V> {
    let kind = if inner { "Inner" } else { "Drop" };
    let mut v = json!({"color":"#ff000080"});
    for (key, value) in shadow.as_object().expect("fields") {
        v[key] = value.clone()
    }
    let mut outline = outline;
    outline["rect"] = json!({"left":40,"top":40,"right":120,"bottom":120});
    let path = format!("graphics.shadow.ShadowContext.create{kind}ShadowPainter");
    draw(
        &[compose(&path, json!({"outline":outline,"shadow":v}))],
        [160., 160.],
    )
}
/// The least and the most x of a path.
fn bounds(command: &V) -> [f64; 2] {
    let x = array(&command["path"]["segments"])
        .iter()
        .filter_map(|s| s["x"].as_f64());
    [
        x.clone().fold(f64::INFINITY, f64::min),
        x.fold(f64::NEG_INFINITY, f64::max),
    ]
}

#[test]
fn a_drop_shadow_is_the_grown_outline_blurred_and_ends_a_radius_outside_it() {
    let commands = shadow(
        false,
        json!({"kind":"rectangle"}),
        json!({"radius":10,"spread":6,"offset":{"x":5,"y":0}}),
    );
    let layers = of(&commands, "beginLayer");
    let filter = layers
        .iter()
        .find_map(|l| l.get("filters"))
        .expect("a blur");
    assert_eq!(filter[0]["kind"], "blur");
    near(&filter[0]["stdDeviationX"], 6.2735, 1e-9);
    let fills = of(&commands, "fill");
    assert_eq!(bounds(fills[0]), [34., 126.]);
    assert_eq!(bounds(of(&commands, "clip")[0]), [29., 141.]);
    assert_eq!(fills[1]["paint"]["source"]["color"], "#ff000080");
    assert_eq!(fills[1]["paint"]["blend"], "source-in");
}

#[test]
fn an_inner_shadow_is_what_the_blurred_inner_outline_leaves_of_the_shape() {
    let commands = shadow(
        true,
        json!({"kind":"rectangle"}),
        json!({"radius":0,"spread":6,"blend":"multiply"}),
    );
    let layers = of(&commands, "beginLayer");
    assert_eq!(layers[0]["blend"], "multiply");
    assert_eq!(layers[1]["filters"][0]["only"], true);
    assert_eq!(layers[1]["filters"][0]["inverted"], true);
    assert_eq!(bounds(of(&commands, "clip")[0]), [40., 120.]);
    assert_eq!(bounds(of(&commands, "fill")[0]), [46., 114.]);
}

#[test]
fn round_corners_keep_their_radius_and_a_path_is_grown_by_a_band_along_it() {
    let spread = json!({"spread":6});
    let round = json!({"kind":"rounded","radii":[{"x":20,"y":20}]});
    let commands = shadow(false, round, spread.clone());
    let arc = array(&of(&commands, "fill")[0]["path"]["segments"])
        .iter()
        .find(|s| s["kind"] == "arc")
        .expect("a corner");
    same(&json!([arc["rx"], arc["cx"]]), json!([20, 106]));
    let band = |inner| {
        let path = json!({"kind":"generic","path":{"data":"M40 40 L120 40 L40 120 Z"}});
        of(&shadow(inner, path, spread.clone()), "stroke")[0].clone()
    };
    let outward = band(false);
    assert_eq!(outward["stroke"]["width"], 12.);
    assert_eq!(outward["paint"]["blend"], "source-over");
    assert_eq!(band(true)["paint"]["blend"], "destination-out");
}

#[test]
fn a_shadow_with_a_brush_is_inked_with_the_brush_in_place_of_a_color() {
    let shader = json!({"kind":"linear","from":{"x":40,"y":0},"to":{"x":120,"y":0},
        "colors":["#ff0000ff","#0000ffff"]});
    let commands = shadow(
        false,
        json!({"kind":"rectangle"}),
        json!({"radius":4,"color":null,"shader":shader}),
    );
    assert_eq!(of(&commands, "unsupported").len(), 0);
    let paint = &of(&commands, "fill")[1]["paint"];
    assert_eq!(paint["source"]["kind"], "linearGradient");
    assert_eq!(paint["blend"], "source-in");
}

/// The line from (0, 0) to (100, 0) and (100, 30) under a path effect.
fn line(data: &str, effect: V) -> V {
    let paint = json!({"color":"#ff0000","style":"stroke","strokeWidth":2,"pathEffect":effect});
    let path = canvas("drawPath", json!({"path":{"data":data},"paint":paint}));
    draw(&[path], [120., 60.])[0].clone()
}
const BENT: &str = "M0 0 L100 0 L100 30";
fn stamped(style: &str, advance: i32, phase: i32) -> V {
    let shape = json!({"data":"M0 0 L12 3 L0 6 Z"});
    line(
        BENT,
        json!({"kind":"stamped","shape":shape,"advance":advance,"phase":phase,"style":style}),
    )
}
fn starts(command: &V) -> Vec<[f64; 2]> {
    array(&command["path"]["segments"])
        .iter()
        .filter(|s| s["kind"] == "move")
        .map(|s| point(s).map(|n| (n * 100.).round() / 100.))
        .collect()
}
fn reaches(command: &V, [x, y]: [f64; 2]) -> bool {
    array(&command["path"]["segments"])
        .iter()
        .map(point)
        .any(|p| (p[0] - x).hypot(p[1] - y) < 1e-6)
}

#[test]
fn a_corner_is_cut_a_radius_before_and_after_it_or_halfway_along_a_short_line() {
    let cut = |data, radius| {
        line(data, json!({"kind":"corner","radius":radius}))["path"]["segments"].clone()
    };
    same(
        &cut(BENT, 20),
        json!([{"kind":"move","x":0,"y":0},{"kind":"line","x":20,"y":0},{"kind":"line","x":80,"y":0},
            {"kind":"quad","x1":100,"y1":0,"x":100,"y":15},{"kind":"line","x":100,"y":30}]),
    );
    let closed = cut("M0 0 L100 0 L100 30 Z", 5);
    let closed = array(&closed);
    same(&closed[0], json!({"kind":"move","x":5,"y":0}));
    assert_eq!(closed[closed.len() - 1]["kind"], "close");
    assert_eq!(closed.iter().filter(|s| s["kind"] == "quad").count(), 3);
}

#[test]
fn a_phase_moves_the_stamps_back_along_the_line() {
    for (phase, first) in [(0, 0.), (7, 13.), (27, 13.), (-7, 7.)] {
        assert_eq!(starts(&stamped("translate", 20, phase))[0][0], first)
    }
    assert_eq!(
        starts(&stamped("translate", 40, 0)),
        [[0., 0.], [40., 0.], [80., 0.], [100., 20.]]
    );
}

#[test]
fn a_stamp_turns_about_its_origin_or_bends_along_the_line() {
    assert!(reaches(&stamped("rotate", 110, 0), [97., 22.]));
    // The tip is 12 along the line from 96, 8 past the corner, and 3 to its right side.
    assert!(reaches(&stamped("morph", 200, -96), [97., 8.]));
}

#[test]
fn stamps_are_filled_a_dash_stays_the_strokes_own_and_effects_are_chained() {
    assert_eq!(stamped("rotate", 20, 0)["op"], "fill");
    let dash = json!({"kind":"dash","intervals":[6,4],"phase":1});
    let corner = json!({"kind":"corner","radius":10});
    let chain =
        |outer: &V, inner: &V| line(BENT, json!({"kind":"chain","outer":outer,"inner":inner}));
    same(&line(BENT, dash.clone())["stroke"]["dash"], json!([6, 4]));
    let both = chain(&dash, &corner);
    same(&both["stroke"]["dash"], json!([6, 4]));
    let segments = array(&both["path"]["segments"]);
    assert!(segments.iter().any(|s| s["kind"] == "quad"));
    let cut = chain(&corner, &dash);
    assert_eq!(cut["stroke"].get("dash"), None);
    assert_eq!(starts(&cut).len(), 14);
    assert_eq!(line(BENT, json!({"kind":"wave"}))["op"], "unsupported");
}

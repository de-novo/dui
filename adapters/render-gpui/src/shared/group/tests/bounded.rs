//! Composition of finite layers, ordinary clips and overlapping paint.
use super::{area, at, blue, draw, keyword, opacity, red};
use serde_json::json;

#[test]
fn an_opaque_layer_still_limits_the_source_to_its_own_box() {
    for scale in [1, 2] {
        for (mode, outside) in [("group", 1.0), ("bounded-group", 0.0)] {
            let mut parent = red();
            parent["opacityCompositing"] = keyword(mode);
            let specs = [
                ("box", None, [4., 4., 12., 12., 0.], parent),
                ("child", Some("box"), [8., 8., 12., 12., 0.], blue()),
            ];
            let out = draw(&specs, area(24., 24.), scale as f32);
            assert_eq!(at(&out, 10 * scale, 10 * scale), [0., 0., 1., 1.]);
            assert_eq!(at(&out, 18 * scale, 10 * scale)[3], outside);
            assert_eq!(at(&out, 10 * scale, 18 * scale)[3], outside);
        }
    }
}

#[test]
fn a_clip_preserves_the_opacity_of_each_paint_step() {
    let zero = json!({"value":0,"unit":"px"});
    let clip = json!({"kind":"clipShape", "clips":[{"shape":{"inset":{
        "left":zero,"top":zero,"right":zero,"bottom":zero
    }}}]});
    for (mode, expected) in [
        ("per-draw", [0.25, 0., 0.5, 0.75]),
        ("bounded-group", [0., 0., 0.5, 0.5]),
    ] {
        let mut parent = red();
        parent["opacityCompositing"] = keyword(mode);
        parent["clipShape"] = clip.clone();
        parent["opacity"] = opacity(0.5);
        let specs = [
            ("box", None, [0., 0., 20., 20., 0.], parent),
            ("child", Some("box"), [10., 0., 10., 20., 0.], blue()),
        ];
        let out = draw(&specs, area(20., 20.), 1.);
        assert_eq!(at(&out, 4, 10), [0.5, 0., 0., 0.5]);
        assert_eq!(at(&out, 14, 10), expected);
    }
}

#[test]
fn a_layer_inside_a_faded_parent_keeps_both_fades_once() {
    for mode in ["per-draw", "group", "bounded-group"] {
        let outer = json!({"opacity":opacity(0.5),"opacityCompositing":keyword(mode)});
        let mut inner = red();
        inner["opacity"] = opacity(0.5);
        inner["opacityCompositing"] = keyword("bounded-group");
        let specs = [
            ("outer", None, [0., 0., 40., 40., 0.], outer),
            ("inner", Some("outer"), [4., 4., 20., 20., 0.], inner),
            ("child", Some("inner"), [14., 8., 20., 20., 0.], blue()),
        ];
        let out = draw(&specs, area(40., 40.), 1.);
        assert_eq!(at(&out, 6, 10), [0.25, 0., 0., 0.25], "{mode}");
        assert_eq!(at(&out, 16, 10), [0., 0., 0.25, 0.25], "{mode}");
        assert_eq!(at(&out, 26, 10), [0.; 4], "{mode}");
    }
}

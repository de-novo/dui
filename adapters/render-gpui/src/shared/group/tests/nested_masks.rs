//! A mask on a leaf needs its own coverage even when its ancestor paints offscreen.

use super::{area, at, blue, draw, draw_tree, near, red, scene, transform};
use serde_json::{Value, json};

fn fade() -> Value {
    json!({"kind":"fillLayers","layers":[{"paint":{"kind":"linearGradient","angle":90,
        "stops":[{"color":"#000000"},{"color":"#00000000"}]}}]})
}

#[test]
fn nested_masks_multiply_in_each_box_without_fading_siblings() {
    let render = |mask: Option<Value>| {
        let mut leaf = red();
        if let Some(mask) = mask {
            leaf["maskLayers"] = mask;
        }
        let specs = [
            (
                "parent",
                None,
                [10., 4., 80., 40., 0.],
                json!({"maskLayers":fade()}),
            ),
            ("leaf", Some("parent"), [22., 8., 40., 12., 0.], leaf),
            ("sibling", Some("parent"), [22., 24., 40., 12., 0.], blue()),
        ];
        draw(&specs, area(100., 48.), 1.)
    };
    let inherited = render(Some(json!({"kind":"keyword","value":"inherit"})));
    let literal = render(Some(fade()));
    let omitted = render(None);
    assert_eq!(literal.pixels, inherited.pixels);
    for x in 22..62 {
        let centre = x as f32 + 0.5;
        let outer = 1. - (centre - 10.) / 80.;
        let both = outer * (1. - (centre - 22.) / 40.);
        assert!(near(at(&literal, x, 12), [both, 0., 0., both]));
        assert!(near(at(&omitted, x, 12), [outer, 0., 0., outer]));
        assert!(near(at(&literal, x, 28), [0., 0., outer, outer]));
    }
    assert_eq!(at(&literal, 15, 12), [0.; 4]);
}

#[test]
fn moved_scaled_mask_and_group_opacity_leave_the_backdrop_intact() {
    let mut leaf = red();
    leaf["maskLayers"] = fade();
    let specs = [
        (
            "group",
            None,
            [0., 0., 60., 40., 0.],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("behind", Some("group"), [0., 0., 60., 40., 0.], blue()),
        ("leaf", Some("group"), [0., 0., 20., 10., 0.], leaf),
    ];
    let (context, mut tree) = scene(&specs);
    tree.children[1].transform =
        Some(serde_json::from_value(transform(2., 10., 8., false)).expect("move and scale"));
    let out = draw_tree((&context, &tree), area(60., 40.), 1., None, 1.);
    for x in 10..50 {
        let coverage = 1. - (x as f32 + 0.5 - 10.) / 40.;
        let red = coverage * 0.5;
        assert!(near(at(&out, x, 15), [red, 0., 0.5 - red, 0.5]));
    }
    assert!(near(at(&out, 5, 15), [0., 0., 0.5, 0.5]));
    assert!(near(at(&out, 15, 32), [0., 0., 0.5, 0.5]));
}

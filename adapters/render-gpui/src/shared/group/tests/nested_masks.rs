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

fn preflight(specs: &[super::Spec<'_>]) -> crate::RenderReport {
    let mut model = crate::test_support::proven_model(json!([]));
    model["components"][0]["root"] = super::model_node(specs, specs[0].0);
    crate::analyze_model(&model, &crate::RenderEnv::default())
}

#[test]
fn a_cleared_descendant_shadow_keeps_the_positioned_mask_drawable() {
    let render = |x: i32, y: i32, cleared: bool| {
        let axis = |offset: i32| json!({"alignment":0,"offset":{"unit":"px","value":offset}});
        let mask = json!({"kind":"fillLayers","layers":[{
            "paint":{"kind":"solid","color":"#000000ff"},
            "repeat":{"x":"noRepeat","y":"noRepeat"},
            "size":{"kind":"explicit","width":{"unit":"px","value":4},"height":{"unit":"px","value":3}},
            "position":{"x":axis(x),"y":axis(y)}
        }]});
        let mut child = json!({"background":{"kind":"color","value":"#0000ff"}});
        if cleared {
            child["textShadow"] = json!({"kind":"textShadows","layers":[]});
        }
        let bounds = [0., 0., 16., 12., 0.];
        let specs = [
            ("group", None, bounds, json!({"maskLayers":mask})),
            ("child", Some("group"), bounds, child),
        ];
        let report = preflight(&specs);
        assert!(report.unrenderable.is_empty(), "{report:?}");
        assert!(report.unresolved.is_empty(), "{report:?}");
        let image = draw(&specs, area(16., 12.), 1.);
        for row in 0..12 {
            for column in 0..16 {
                let inside = (x..x + 4).contains(&column) && (y..y + 3).contains(&row);
                let expected = if inside { [0., 0., 1., 1.] } else { [0.; 4] };
                assert_eq!(at(&image, column, row), expected, "{column},{row}");
            }
        }
        image.pixels
    };
    let positioned = render(7, 5, true);
    assert_eq!(positioned, render(7, 5, false));
    assert_ne!(positioned, render(1, 5, true));
    assert_ne!(positioned, render(7, 1, true));
}

#[test]
fn a_clear_does_not_hide_a_nested_shadow_or_an_unreadable_declaration() {
    let bounds = [0., 0., 20., 10., 0.];
    let shadow = json!({"kind":"textShadows","layers":[{
        "x":{"unit":"px","value":1},"y":{"unit":"px","value":1},
        "blur":{"unit":"px","value":2},"color":"#11223380"
    }]});
    let mut specs = [
        ("group", None, bounds, json!({"maskLayers":fade()})),
        (
            "box",
            Some("group"),
            bounds,
            json!({"textShadow":{"kind":"textShadows","layers":[]}}),
        ),
        (
            "label",
            Some("box"),
            bounds,
            json!({"#lines":[[null,0,0,5,4]],"textShadow":shadow}),
        ),
        (
            "text",
            Some("label"),
            bounds,
            json!({"#text":true,"#nobox":true}),
        ),
    ];
    assert!(super::refused(&specs).is_some_and(|reason| reason.contains("text shadows")));
    for value in [
        shadow,
        json!({"kind":"textShadows"}),
        json!({"kind":"textShadows","layers":null}),
        json!({"kind":"fillLayers","layers":[]}),
    ] {
        specs[2].3["textShadow"] = value;
        let report = preflight(&specs);
        assert!(
            report
                .unrenderable
                .iter()
                .any(|issue| issue.property == "maskLayers"
                    && issue.reason.contains("offscreen group")),
            "{report:?}"
        );
    }
}

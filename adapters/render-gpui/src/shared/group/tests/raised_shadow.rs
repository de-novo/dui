//! A raised box that fades with its content, next to the pixels of Android's own renderer
//! (`faded-picture-*` in fixtures/native-motion/android.json).

use super::{Blocks, Spec, area, at, near, scene};
use crate::shared::{group::Drawer, painter::SharedPainter, text_runs::GlyphCoverage};
use crate::{RenderEnv, paint_order::Step, raster, raster::Raster};
use gpui::{point, px};
use serde_json::{Value, json};

const SCALE: f32 = 2.0;

/// The first of the boxes, which is a group, over white.
fn drawn(specs: &[Spec<'_>], env: &RenderEnv, side: f32) -> Raster {
    let (context, node) = scene(specs);
    let coverage = GlyphCoverage::default();
    let painter = SharedPainter::new(&context, env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let [Step::Group(of, _, inner)] = &steps[..] else {
        panic!("one group");
    };
    let mut out = Raster::new(area(side, side), SCALE).expect("raster");
    let drawer = Drawer {
        painter: &painter,
        shift: point(px(0.0), px(0.0)),
        page: None,
        cull: None,
        resampled: false,
    };
    let group = drawer.group(&mut out, of, inner, None, &mut Blocks);
    group.expect("drawn");
    let white = raster::color_pixel(0xffffffff);
    for pixel in &mut out.pixels {
        let mut under = white;
        raster::over(&mut under, *pixel);
        *pixel = under;
    }
    out
}

fn color(value: &str) -> Value {
    json!({"kind": "color", "value": value})
}

fn keyword(value: &str) -> Value {
    json!({"kind": "keyword", "value": value})
}

/// A red box with a blue one over its left half.
fn boxes(side: f64, opacity: f64, elevation: f64, compositing: &str) -> [Spec<'static>; 2] {
    let style = json!({
        "backgroundColor": color("#ff0000"),
        "opacity": {"kind": "number", "value": opacity},
        "elevation": {"kind": "length", "value": elevation, "unit": "px"},
        "elevationLight": keyword("window"),
        "elevationUnderBox": keyword("whole"),
        "opacityCompositing": keyword(compositing),
    });
    let inside = json!({"backgroundColor": color("#0000ff")});
    [
        ("box", None, [0.0, 0.0, side, side, 0.0], style),
        (
            "inside",
            Some("box"),
            [0.0, 0.0, side / 2.0, side, 0.0],
            inside,
        ),
    ]
}

#[test]
fn the_shadow_of_a_faded_view_shows_through_it_as_on_android() {
    let text = include_str!("../../../../../../fixtures/native-motion/android.json");
    let recorded: Value = serde_json::from_str(text).expect("samples of the Android host");
    let number = |value: &Value| value.as_f64().expect("a number");
    for name in ["faded-picture-0.5", "faded-picture-0.75"] {
        let take = &recorded["takes"][name];
        let given = &take["given"];
        let side = number(&given["container"][0]);
        let env = RenderEnv {
            width: number(&given["page"][0]) as f32,
            height: number(&given["page"][1]) as f32,
            ..RenderEnv::default()
        };
        let (opacity, elevation) = (number(&given["alpha"]), number(&given["elevation"]));
        let specs = boxes(side, opacity, elevation, "shadow-apart");
        let picture = drawn(&specs, &env, side as f32);
        for row in take["frames"].as_array().expect("a row of pixels") {
            let x = (number(&row[0]) * f64::from(SCALE)) as i32;
            let ours = at(&picture, x, picture.height / 2);
            for channel in 0..3 {
                let theirs = number(&row[channel + 1]);
                let off = (f64::from(ours[channel]) * 255.0 - theirs).abs();
                assert!(off <= 1.5, "{name} at {x}: {ours:?}, not {row}");
            }
        }
    }
}

#[test]
fn a_box_that_fades_as_one_picture_hides_its_shadow() {
    let specs = boxes(100.0, 0.5, 10.0, "group");
    let picture = drawn(&specs, &RenderEnv::default(), 100.0);
    assert!(near(at(&picture, 50, 100), [0.5, 0.5, 1.0, 1.0]));
}

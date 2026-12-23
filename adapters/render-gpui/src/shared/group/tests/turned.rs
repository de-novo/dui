//! Boxes that their transform turns, skews or projects inside a faded group.

use super::{Blocks, Spec, area, at, blue, near, red, scene};
use crate::RenderEnv;
use crate::shared::{
    group::{Drawer, plan::step_area, refusals::refusal},
    painter::SharedPainter,
    text_runs::GlyphCoverage,
};
use crate::{paint_order::Step, raster::Raster};
use gpui::{point, px};
use serde_json::{Value, json};

const SIDE: f32 = 60.0;

fn matrix(local: &Value) -> Value {
    json!({"local": local, "page": [[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]],
        "pageDepth": [[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0],[0.0,0.0,1.0,0.0],[0.0,0.0,0.0,1.0]]})
}

/// A 45 degree turn about `(30, 30)`, for the box at `(20, 20)` whose own origin it maps.
fn eighth() -> Value {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    // The middle of the box, `(10, 10)` from its corner, stays in its place.
    json!([
        [half, -half, 0.0, 10.0],
        [half, half, 0.0, 10.0 - 20.0 * half],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// A half faded group over a blue box, holding a red box of 20 by `local` in its middle.
fn faded(own: Value, local: &Value) -> (Option<&'static str>, Raster, gpui::Bounds<gpui::Pixels>) {
    let specs: [Spec<'_>; 3] = [
        (
            "g",
            None,
            [0.0, 0.0, 60.0, 60.0, 0.0],
            json!({"opacity":{"kind":"number","value":0.5}}),
        ),
        ("under", Some("g"), [30.0, 0.0, 30.0, 60.0, 0.0], blue()),
        ("turned", Some("g"), [20.0, 20.0, 20.0, 20.0, 0.0], own),
    ];
    let (context, mut node) = scene(&specs);
    let (env, coverage) = (RenderEnv::default(), GlyphCoverage::default());
    node.children[1].transform = Some(serde_json::from_value(matrix(local)).expect("transform"));
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let [Step::Group(of, _, inner)] = &steps[..] else {
        panic!("one group");
    };
    let inside = inner.iter().find(|step| matches!(step, Step::Group(..)));
    let reached = step_area(&painter, inside.expect("the turned box"));
    let mut out = Raster::new(area(SIDE, SIDE), 1.0).expect("raster");
    let refused = refusal(&painter, of, inner);
    if refused.is_none() {
        let drawer = Drawer {
            painter: &painter,
            shift: point(px(0.0), px(0.0)),
            page: None,
            cull: None,
            resampled: false,
        };
        let drawn = drawer.group(&mut out, of, inner, true, &mut Blocks);
        drawn.expect("drawn");
    }
    (refused, out, reached)
}

#[test]
fn a_turned_box_fades_with_its_group() {
    let (refused, out, reached) = faded(red(), &eighth());
    assert_eq!(refused, None);
    // The red diamond hides the blue box under it before the group fades.
    assert!(near(at(&out, 27, 30), [0.5, 0.0, 0.0, 0.5]));
    assert!(near(at(&out, 33, 30), [0.5, 0.0, 0.0, 0.5]));
    // Its corners reach past the upright box, whose own corners it leaves.
    assert!(near(at(&out, 30, 18), [0.5, 0.0, 0.0, 0.5]));
    assert!(near(at(&out, 21, 21), [0.0; 4]));
    assert!(near(at(&out, 38, 21), [0.0, 0.0, 0.5, 0.5]));
    let left = 30.0 - 200f32.sqrt();
    assert!((f32::from(reached.origin.x) - left).abs() < 0.01);
    assert!((f32::from(reached.size.width) - 800f32.sqrt()).abs() < 0.01);
}

#[test]
fn the_edge_of_a_turned_box_covers_its_share_of_a_pixel() {
    let (_, out, _) = faded(red(), &eighth());
    let ink: f32 = (0..60 * 30)
        .map(|index| at(&out, index % 30, index / 30)[3])
        .sum();
    // The left half of a square of 20, half faded.
    assert!((ink - 100.0).abs() < 0.5, "{ink}");
}

#[test]
fn a_turned_box_that_mixes_with_what_is_behind_it_is_refused() {
    let mut own = red();
    own["blendMode"] = json!({"kind":"keyword","value":"multiply"});
    let (refused, ..) = faded(own, &eighth());
    assert!(refused.is_some_and(|reason| reason.contains("turned")));
}

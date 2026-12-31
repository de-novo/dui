//! What a card says when a group that hides something is not drawn.

use super::*;
use crate::shared::group::cover;

const DECORATIVE: Option<&str> = Some("A blur or mask is not drawn");

fn said(property: &str, specs: &[Spec<'_>]) -> Option<&'static str> {
    let (context, node) = scene(specs);
    let env = crate::RenderEnv::default();
    let coverage = crate::shared::text_runs::GlyphCoverage::default();
    let painter = SharedPainter::new(&context, &env, &coverage, 1.0);
    let steps = crate::paint_order::order(&painter, &node);
    let steps = match &steps[..] {
        [Step::Group(_, _, inner)] => inner,
        steps => steps,
    };
    cover::missing(&painter, (&node, property), steps)
}

/// A square of 60 pixels under `effect`. A red band at its top can hold a text.
fn square(effect: Value, words: bool) -> Vec<Spec<'static>> {
    let mut band = red();
    if words {
        band["#lines"] = json!([["t", 0, 0, 20, 10]]);
    }
    let mut all = vec![
        ("g", None, [0.0, 0.0, 60.0, 60.0, 0.0], effect),
        ("a", Some("g"), [0.0, 0.0, 60.0, 20.0, 0.0], band),
    ];
    all.extend(words.then(|| text("t", "a", 0.0)));
    all
}

fn text(id: &'static str, parent: &'static str, top: f64) -> Spec<'static> {
    let look = json!({"#text":true,"#nobox":true,"color":color("#000000")});
    (id, Some(parent), [0.0, top, 20.0, 10.0, 0.0], look)
}

fn filter(kind: Value) -> Value {
    json!({"filter":{"kind":"filters","operations":[kind]}})
}

#[test]
fn a_missing_blur_is_named_by_what_it_covers() {
    let blur = || filter(json!({"kind":"blur","radius":{"kind":"length","value":7,"unit":"px"}}));
    assert_eq!(said("filter", &square(blur(), true)), Some(cover::READABLE));
    assert_eq!(said("filter", &square(blur(), false)), DECORATIVE);
    let shadow = || {
        let length = |value: i32| json!({"kind":"length","value":value,"unit":"px"});
        filter(json!({"kind":"dropShadow","x":length(1),"y":length(1),"blur":length(2)}))
    };
    // It hides nothing.
    assert_eq!(said("filter", &square(shadow(), true)), None);
    assert_eq!(said("opacity", &square(json!({}), true)), None);
}

#[test]
fn a_missing_blur_behind_a_panel_is_named_where_text_is_behind_it() {
    let panel = |top: f64| {
        let glass = json!({"backdropBlur":{"kind":"length","value":7,"unit":"px"},
            "#lines":[["bt",0,0,20,10]]});
        let mut all = square(json!({}), true);
        all.push(("b", Some("g"), [0.0, top, 60.0, 20.0, 0.0], glass));
        all.push(text("bt", "b", top));
        all
    };
    assert_eq!(said("backdropBlur", &panel(5.0)), Some(cover::READABLE));
    // Its own text does not count.
    assert_eq!(said("backdropBlur", &panel(40.0)), None);
}

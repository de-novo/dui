//! Small clocks and layouts of Android windows, popups, scenes, vectors and selectors.
use super::*;
use serde_json::json as facts;

fn side() -> serde_json::Value {
    facts!({
        "platform": "Android", "motion": "windowTransition", "attribute": "windowEnterTransition",
        "theme": "Theme.Material", "items": {"windowEnterTransition": "side"}, "density": 2,
        "root": [0, 0, 40, 60], "node": [0], "views": [{"box": [0, 0, 40, 60]}],
        "transitions": {"side": {"type": "slide", "arguments": {"slideEdge": "start"}}},
    })
}
fn shift(animation: &F) -> Option<f64> {
    let first = animation
        .at("tracks")
        .items()
        .first()?
        .at("keyframes")
        .items()
        .first()?;
    first
        .at("value")
        .at("operations")
        .items()
        .first()?
        .at("translate")
        .at("x")
        .at("value")
        .number()
}

#[test]
fn overlap_waits_and_reflects_the_logical_slide_edge() {
    for (direction, start) in [("ltr", -40.), ("rtl", 40.)] {
        let mut given = side();
        given["items"]["windowAllowEnterTransitionOverlap"] = false.into();
        given["direction"] = direction.into();
        given["waitsMs"] = 12.into();
        let own = rec! {"line" => 3., "opaque" => handle(7.)};
        let mut given = fact(given);
        given.put("from", rec! {"location" => &own});
        let result = converted("card", &[given]);
        let [animation] = result.at("animations").items() else {
            panic!("one animation: {result:?}")
        };
        assert_eq!(animation.at("timing").at("delayMs").number(), Some(12.));
        assert_eq!(shift(animation), Some(start), "{direction}: {animation:?}");
        assert_eq!(animation.at("location"), &own);
    }
}

#[test]
fn a_missing_popup_anchor_differs_from_an_empty_one() {
    let mut given = fact(facts!({
        "platform": "Android", "motion": "popupTransition", "attribute": "popupEnterTransition",
        "items": {"popupEnterTransition": "fade"}, "size": [12, 20], "density": 2,
        "transitions": {"fade": {"type": "fade", "arguments": {"duration": 12}}},
    }));
    refused(with_cx(|c| scene::popup_transition(c, &given)), "anchor");
    given.put("epicenter", F::Null);
    let shown = with_cx(|c| scene::popup_transition(c, &given)).expect("popup");
    assert_eq!(shown.len(), 1);
}

#[test]
fn a_scene_keeps_its_matched_node_and_compares_local_boxes() {
    let mut given = fact(facts!({
        "platform": "Android", "motion": "sceneTransition", "node": [0], "refreshRate": 60,
        "root": [0, 0, 40, 60], "before": [{"id": "a", "box": [0, 0, 40, 60]}],
        "after": [{"id": "a", "box": [2, 0, 40, 60]}],
    }));
    let matched = handle(3.);
    given.put("matched", matched.clone());
    let moves = with_cx(|c| scene::scene_transition(c, &given)).expect("scene");
    let [animation] = &moves[..] else {
        panic!("one animation: {moves:?}")
    };
    assert_eq!(
        animation.at("geometry").at("matched"),
        &matched,
        "{animation:?}"
    );
    assert!(!truth(animation.at("timing").field("delayMs")));
}

#[test]
fn coordinates_that_are_not_finite_are_no_window_position() {
    for x in [
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        None,
    ] {
        let before = F::List(vec![x.map_or(F::Null, F::numeric), F::numeric(1.)]);
        let given = rec! {"theme" => "Theme", "before" => before, "after" => [0., 1.]};
        refused(with_cx(|c| scene::window_move(c, &given)), "layout: before");
    }
}

fn drawable(kind: &str, animation: serde_json::Value) -> serde_json::Value {
    facts!({
        "platform": "Android", "motion": "animatedVector",
        "targets": [{"name": "v", "animation": animation}], "nodes": {"v": {"id": "v", "type": kind}},
    })
}
fn fade(duration: f64) -> serde_json::Value {
    facts!({
        "type": "objectAnimator",
        "arguments": {"propertyName": "alpha", "valueFrom": 0, "valueTo": 1, "duration": duration},
    })
}

#[test]
fn a_selector_runs_the_chosen_drawable_back_on_its_own_node() {
    let transition = facts!({
        "fromId": "a", "toId": "b", "reversible": true, "drawable": drawable("vector", fade(10.)),
    });
    let hit = scene::chosen(&[fact(transition.clone())], &text("b"), &text("a"));
    assert_eq!(hit, Ok(Some((0, true))));
    let own = handle(9.);
    let transition = fact(transition);
    let nodes = rec! {"v" => rec!{"id" => &own, "type" => "vector"}};
    let given = with(
        transition.at("drawable"),
        rec! {"nodes" => nodes, "reversed" => true},
    );
    let runs = with_cx(|c| scene::vector(c, &given)).expect("the run back");
    let run = runs.last().expect("the run of the vector");
    assert_eq!(run.at("node"), &own);
    assert_eq!(run.at("timing").string("direction"), Some("reverse"));
}

#[test]
fn path_strings_that_do_not_morph_leave_a_reason() {
    let animation = facts!({
        "type": "objectAnimator",
        "arguments": {"propertyName": "pathData", "valueFrom": "#123", "valueTo": "#fff"},
    });
    let given = fact(drawable("path", animation));
    let reason = with_cx(|c| scene::vector(c, &given)).expect_err("no morph");
    assert_eq!(
        reason,
        "The path data of the animator cannot morph: Android refuses the drawable: #123 → #fff"
    );
}

#[test]
fn an_endless_first_animator_pushes_the_next_one_out_of_the_clock() {
    let set = facts!({
        "type": "set", "arguments": {"ordering": "sequentially"},
        "children": [fade(10.), fade(5.)],
    });
    let mut given = fact(drawable("vector", set));
    let mut children = given.at("targets").items()[0]
        .at("animation")
        .at("children")
        .items()
        .to_vec();
    let endless = with(
        children[0].at("arguments"),
        rec! {"duration" => f64::INFINITY},
    );
    children[0].put("arguments", endless);
    let animation = with(
        given.at("targets").items()[0].at("animation"),
        rec! {"children" => children},
    );
    given.put(
        "targets",
        F::List(vec![rec! {"name" => "v", "animation" => animation}]),
    );
    let reason = with_cx(|c| scene::vector(c, &given)).expect_err("no end");
    assert!(
        reason.contains("duration is not known") || reason.contains("finite numbers"),
        "{reason}"
    );
}

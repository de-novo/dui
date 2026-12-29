//! The scroll and transformable calls of Compose that
//! fixtures/native-motion/compose-started.json does not sample: a pager that jumps backwards, a
//! lazy item out of view, and the facts that only the application has.
use super::*;

const SNAP: &str = "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior";
const PAGER: &str = "PagerState.animateScrollToPage";

fn convert(fact: V) -> V {
    let from = json!({
        "syntax": "call", "text": "sample",
        "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}
    });
    let base = json!({
        "from": from, "platform": "Compose", "motion": "started", "input": "translationX",
        "unit": "px"
    });
    call(
        "scripts/platforms/convert-motion.mts#convertMotion",
        json!([[with(base, fact)], {"target": "card"}]),
    )
}

/// The value of the first animation at each time.
fn values(made: &V, times: &[i32]) -> Vec<f64> {
    let animation = &made["animations"][0];
    assert!(known(animation), "{}", made["unresolved"]);
    let name = "scripts/platforms/started-values.mts#valueAt";
    let calls = times.iter().map(|time| json!([name, [animation, time]]));
    batch(calls.collect()).iter().map(num).collect()
}

fn end(made: &V) -> f64 {
    values(made, &[10_000])[0]
}

fn reason(made: &V) -> &V {
    &made["unresolved"][0]["reason"]
}

#[track_caller]
fn stays_open(fact: V, said: &str) {
    let made = convert(fact);
    same!(made["animations"], []);
    says(reason(&made), &[said]);
}

#[test]
fn a_pager_jumps_to_a_page_far_out_of_view_first_the_way_it_goes() {
    for (from, to, visible, ends) in [
        (8, 2, 1, [1200.0, 800.0]),
        (0, 2, 1, [0.0, 800.0]),
        (0, 6, 2, [1600.0, 2400.0]),
        (0, 1, 3, [0.0, 400.0]),
    ] {
        let made = convert(json!({
            "call": PAGER, "values": {"from": from, "to": to}, "pageSize": 400,
            "visiblePages": visible
        }));
        assert_eq!(values(&made, &[0, 5000]), ends);
    }
}

#[test]
fn a_pager_without_its_layout_stays_unresolved() {
    let fact = json!({"call": PAGER, "values": {"from": 0, "to": 5}});
    stays_open(fact, "`pageSize` and `visiblePages`");
}

#[test]
fn a_lazy_item_out_of_view_stays_unresolved() {
    let call = "LazyGridState.animateScrollToItem";
    let fact = json!({"call": call, "values": {"from": 0, "to": 5000}});
    stays_open(fact, "only a target in view");
}

#[test]
fn a_transformable_change_that_moves_nothing_known_stays_unresolved() {
    let call = "TransformableStateKt.animateZoomBy";
    let fact = json!({"call": call, "values": {"from": 1, "to": 2}, "input": undef()});
    stays_open(fact, "The application decides what the change of zoom");
}

#[test]
fn zoom_pan_and_rotation_together_need_all_their_distances_and_the_default_specs() {
    let by = |more: V| {
        let call = "TransformableStateKt.animateBy";
        let fact = json!({"call": call, "values": {"from": 0, "to": 300}});
        convert(with(fact, more))
    };
    says(reason(&by(json!({}))), &["distances of all of them"]);
    let spec = json!({"panAnimationSpec": view("tween", json!({}))});
    let own = by(json!({"together": [1, 300, 0, 45], "arguments": spec}));
    says(reason(&own), &["specs of their own"]);
    let lasts = |distance: i32| {
        let made = by(json!({"together": [0, distance, 0, 0]}));
        num(&made["animations"][0]["timing"]["durationMs"])
    };
    assert!(lasts(3000) > lasts(300));
}

#[test]
fn a_snapping_fling_needs_the_layout_the_screen_and_a_provider_whose_rules_are_known() {
    let fling = |call: &str, more: V| {
        let fact = json!({
            "call": call, "values": {"from": 0}, "velocity": 2000, "itemSize": 50,
            "snapPoints": [25, 75, 575, 625], "frameMs": 16, "density": 1
        });
        convert(with(fact, more))
    };
    same!(fling(SNAP, json!({}))["unresolved"], []);
    says(
        reason(&fling(SNAP, json!({"snapPoints": undef()}))),
        &["`itemSize`", "`snapPoints`"],
    );
    says(
        reason(&fling(SNAP, json!({"frameMs": undef()}))),
        &["`frameMs` and the `density`"],
    );
    let provided = |kind: &str| {
        let provider = json!({"snapLayoutInfoProvider": view(kind, json!({}))});
        let call = "SnapFlingBehaviorKt.rememberSnapFlingBehavior";
        fling(call, json!({"arguments": provider}))
    };
    let known = provided("LazyListSnapLayoutInfoProviderKt.SnapLayoutInfoProvider");
    same!(known["unresolved"], []);
    says(
        reason(&provided("MyProvider")),
        &["A provider of the application"],
    );
}

#[test]
fn a_fling_too_slow_to_pass_the_snap_point_goes_to_the_nearest_one_and_one_that_ends_on_it_stays() {
    let fling = |velocity: i32, points: V| {
        convert(json!({
            "call": SNAP, "values": {"from": 0}, "velocity": velocity, "itemSize": 50,
            "snapPoints": points, "frameMs": 16, "density": 1
        }))
    };
    assert_eq!(values(&fling(0, json!([-20, 30])), &[5000]), [-20.0]);
    assert_eq!(values(&fling(0, json!([0, 50])), &[5000]), [0.0]);
    let points: V = (0..40).map(|item| json!(item * 50)).collect();
    assert_eq!(end(&fling(3000, points)) % 50.0, 0.0);
}

#[test]
fn a_slow_fling_of_a_pager_goes_by_the_drag_that_ended_in_it() {
    let fling = |from: i32, drag: V| {
        convert(json!({
            "call": "PagerDefaults.flingBehavior", "values": {"from": from}, "velocity": 100,
            "pageSize": 400, "pageCount": 10, "bounds": [0, 3600], "dragDelta": drag,
            "frameMs": 16, "density": 1
        }))
    };
    // Without a drag it goes to the nearest page; past half a page of drag to the next one; past
    // 56 dp back to the page it left; and at the end of the pager it stays.
    for (from, drag, page) in [
        (120, 0, 0.0),
        (300, 0, 400.0),
        (120, -210, 400.0),
        (120, -100, 0.0),
        (300, -100, 0.0),
        (300, -20, 400.0),
        (3600, -100, 3600.0),
    ] {
        assert_eq!(end(&fling(from, json!(drag))), page, "{from} {drag}");
    }
    says(reason(&fling(0, undef())), &["`dragDelta`"]);
}

#[test]
fn an_anchored_box_picks_its_anchor_as_compose_does_and_a_spring_stops_there() {
    let fling = |from: i32, velocity: i32, more: V| {
        let fact = json!({
            "call": "AnchoredDraggableDefaults.flingBehavior", "values": {"from": from},
            "velocity": velocity, "anchors": [0, 200, 400], "frameMs": 16, "density": 1
        });
        convert(with(fact, more))
    };
    for (from, velocity, anchor) in [
        (130, 0, 200.0),
        (90, 0, 0.0),
        (330, -1000, 200.0),
        (330, -50, 400.0),
        (230, -50, 200.0),
    ] {
        let made = fling(from, velocity, json!({}));
        assert_eq!(end(&made), anchor, "{from} {velocity}");
    }
    let spring = json!({"animationSpec": view("spring", json!({"dampingRatio": 0.2}))});
    let bouncy = fling(130, 3000, json!({"arguments": spring}));
    let shown = values(&bouncy, &[0, 50, 100, 200, 400, 800]);
    assert!(shown.iter().all(|value| *value <= 200.0), "{shown:?}");
    let own = json!({"arguments": {"positionalThreshold": {"type": "lambda"}}});
    says(
        reason(&fling(80, 50, own)),
        &["positional threshold of the application"],
    );
    says(
        reason(&fling(80, 50, json!({"anchors": undef()}))),
        &["`anchors`"],
    );
}

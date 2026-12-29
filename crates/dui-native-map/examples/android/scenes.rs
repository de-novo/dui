//! A change of scene on Android against what the framework did on the Android host (`scene-*` in
//! fixtures/native-motion/android.json): the layout of the scene that goes fades or slides out,
//! the title, which both scenes have, moves, and the layout of the scene that comes fades or
//! slides in.
use super::motion::{column, convert, half_cosine, takes};
use super::*;
use crate::played::window_values;

const NEAR: f64 = 0.001;
/// The transition starts on the frame after the change, its animators one later; frames of 20 ms.
const LATE: f64 = 40.0;

/// The scenes of SceneTakes: a layout each, with the title and one view of its own.
fn layout(title: V, other: V) -> V {
    json!([{"box": [0, 0, 360, 640], "children": [{"box": title, "id": "@id/title"}, {"box": other}]}])
}

fn manager(arguments: V) -> V {
    json!({"type": "transitionManager", "children": [view("transition", arguments)]})
}

/// The animations of one view of the change: `node` of the scene after, or `gone` of the one before.
fn converted(kind: &str, more: V) -> V {
    let (first, second) = ("@layout/first", "@layout/second");
    let manager = match kind {
        "slide" => manager(json!({
            "fromScene": first, "toScene": second, "transition": "@transition/slide"
        })),
        _ => undef(),
    };
    let fact = json!({
        "motion": "sceneTransition",
        "before": layout(json!([0, 0, 100, 40]), json!([0, 50, 100, 40])),
        "after": layout(json!([0, 100, 100, 40]), json!([0, 0, 100, 40])),
        "root": [0, 0, 360, 640], "density": 2, "refreshRate": 50,
        "fromScene": first, "toScene": second, "manager": manager,
        "transitions": {"@transition/slide": view("slide", json!({"slideEdge": "left"}))}
    });
    convert(with(fact, more), "view")
}

fn reason(made: &V) -> &V {
    &made["unresolved"][0]["reason"]
}

/// The animations that move the box of the view.
fn moves(made: &V) -> Vec<&V> {
    let rows = list(&made["animations"]).iter();
    rows.filter(|a| !a["geometry"].is_null()).collect()
}

fn title() -> V {
    json!({"node": [0, 0], "matched": "first/title"})
}

fn whole() -> V {
    json!({"changes": "both", "keepsPlace": true, "keepsContent": true, "matched": "first/title"})
}

#[test]
fn the_layouts_of_two_scenes_come_and_go_as_the_frameworks_transition_takes_them() {
    let takes = takes();
    for kind in ["auto", "slide"] {
        let take = &takes[format!("scene-{kind}")];
        for (side, more, alpha, x) in [
            ("comes", json!({"node": [0]}), "comesAlpha", "comesX"),
            ("goes", json!({"gone": [0]}), "goesAlpha", "goesX"),
        ] {
            let made = converted(kind, more);
            check(&made["unresolved"], &json!([]), &format!("{kind} {side}"));
            let ends = list(&made["animations"]).iter().map(|a| {
                let timing = &a["timing"];
                timing["delayMs"].as_f64().unwrap_or(0.0) + num(&timing["durationMs"])
            });
            let gone = ends.fold(f64::NEG_INFINITY, f64::max);
            let rows: Vec<_> = list(&take["frames"])[1..]
                .iter()
                .filter(|row| side == "comes" || num(&row[0]) - LATE < gone)
                .collect();
            let times: Vec<_> = rows.iter().map(|row| num(&row[0]) - LATE).collect();
            let shown = window_values(&made["animations"], &times, &json!(360), &json!(640));
            for (row, shown) in rows.iter().zip(&shown) {
                for (key, name) in [("alpha", alpha), ("x", x)] {
                    let note = format!("{kind} {side} {name} at {} ms", row[0]);
                    near(num(&shown[key]), num(&row[column(take, name)]), NEAR, &note);
                }
            }
        }
    }
}

#[test]
fn the_title_moves_by_change_bounds_once_the_old_scene_has_faded_and_a_slide_moves_it_at_once() {
    let takes = takes();
    let made = converted("auto", title());
    let moved = moves(&made)[0];
    same!(moved["geometry"], whole());
    let take = &takes["scene-auto"];
    let timing = &moved["timing"];
    let [delay, length] = ["delayMs", "durationMs"].map(|k| num(&timing[k]));
    for row in &list(&take["frames"])[1..] {
        let top = 100.0 * half_cosine((num(&row[0]) - LATE - delay) / length);
        let measured = num(&row[column(take, "titleTop")]);
        near(top, measured, 0.5, &format!("title at {} ms", row[0]));
    }
    same!(converted("slide", title())["animations"], []);
    let slid = &list(&takes["scene-slide"]["frames"])[1..];
    assert!(slid.iter().all(|row| num(&row[2]) == 100.0));
}

#[test]
fn the_transition_of_a_scene_its_matches_and_a_window_that_sets_its_content_again() {
    // Views match by transition name before id; a list with stable ids matches at run time.
    let page = |height: i32| json!([{"box": [0, 0, 360, height], "transitionName": "page", "children": []}]);
    let made = converted(
        "auto",
        json!({"before": page(640), "after": page(600), "node": [0], "matched": "first/page"}),
    );
    assert_eq!(moves(&made).len(), 1);
    let listed = json!({"before": [{"box": [0, 0, 10, 10], "itemId": 3}], "node": [0]});
    says(reason(&converted("auto", listed)), &["stable ids"]);
    says(
        reason(&converted("auto", json!({"node": [0, 0]}))),
        &["matches is a fact"],
    );
    // A window changes scene only with content transitions, and not for its first content.
    let window = |items: V, more: V| {
        let own = json!({"window": true, "theme": "Theme.Material", "items": items, "node": [0]});
        converted("auto", with(own, more))
    };
    let content = json!({"windowContentTransitions": true});
    let first = json!({"first": true});
    for (items, more, moved) in [
        (json!({}), json!({}), 0),
        (content.clone(), json!({}), 1),
        (content.clone(), first, 0),
    ] {
        assert_eq!(list(&window(items, more)["animations"]).len(), moved);
    }
    let own = json!({"windowContentTransitionManager": "@transition/manager"});
    says(
        reason(&window(with(content, own), json!({}))),
        &["transition manager is a fact"],
    );
}

/// The scenes of SceneTakes.reparented: the title is in a holder of each scene, which lie apart.
fn held(holder: V, title: V, more: V) -> V {
    let title = json!([{"box": title, "id": "@id/title"}]);
    let holder = with(json!({"box": holder, "children": title}), more);
    json!([{"box": [0, 0, 360, 640], "children": [holder]}])
}

fn held_before(more: V) -> V {
    held(json!([0, 0, 200, 100]), json!([10, 10, 100, 40]), more)
}

fn held_after(more: V) -> V {
    held(json!([40, 300, 200, 100]), json!([60, 330, 100, 40]), more)
}

/// The title of the scene after, which a change of scene with `transition` moves to its new holder.
fn reparented(transition: V) -> V {
    let change = "@transition/change";
    converted(
        "auto",
        json!({
            "before": held_before(json!({})), "after": held_after(json!({})),
            "manager": manager(json!({"toScene": "@layout/second", "transition": change})),
            "transitions": {change: transition}, "node": [0, 0, 0], "matched": "first/title"
        }),
    )
}

fn set(bounds: V, transform: V) -> V {
    json!({"type": "transitionSet", "arguments": {}, "children": [
        view("changeBounds", bounds), view("changeTransform", transform)
    ]})
}

#[test]
fn a_view_whose_parent_changes_moves_on_the_screen_from_the_old_parent_in_the_overlay_unless_the_transition_says_not()
 {
    let takes = takes();
    let in_place = json!({"reparentWithOverlay": false});
    for (name, transform) in [
        ("scene-reparent", json!({})),
        ("scene-reparent-in-place", in_place),
    ] {
        let made = reparented(set(json!({}), transform));
        check(&made["unresolved"], &json!([]), name);
        let moved = moves(&made)[0];
        same!(moved["geometry"], whole());
        let mut tracks = list(&made["animations"])
            .iter()
            .flat_map(|a| list(&a["tracks"]));
        let above = tracks.any(|t| t["property"] == "topLayer");
        let take = &takes[name];
        let length = num(&moved["timing"]["durationMs"]);
        for row in &list(&take["frames"])[1..] {
            // The box goes from where the old holder put the title to where the new one does;
            // ChangeBounds sets its part in whole pixels, of 0.5 dp, as for the title above.
            let time = num(&row[0]) - LATE;
            let share = half_cosine(time / length);
            let note = format!("{name} at {} ms", row[0]);
            for (key, way) in [("x", 50.0), ("y", 320.0)] {
                near(10.0 + way * share, num(&row[column(take, key)]), 0.5, &note);
            }
            let over = above && time < length;
            same!(row[column(take, "overlay")], i32::from(over));
        }
    }
}

#[test]
fn a_view_of_a_new_parent_says_what_it_cannot_follow() {
    let alone = view("changeBounds", json!({}));
    says(reason(&reparented(alone)), &["reparent"]);
    let apart = set(json!({"duration": 200}), json!({}));
    says(reason(&reparented(apart)), &["different timing"]);
    let curved = with(
        view("changeTransform", json!({})),
        json!({"children": [view("arcMotion", json!({}))]}),
    );
    says(reason(&reparented(curved)), &["curve"]);
    // The same holder in both scenes, moved: a title that keeps its place in it moves with it, and
    // one that moves in it too would move twice.
    let named = json!({"id": "@id/holder"});
    let in_holder = |after: V| {
        let before = held_before(named.clone());
        let more = json!({
            "before": before, "after": after, "node": [0, 0, 0], "matched": "first/title"
        });
        converted("auto", more)
    };
    let kept = held(
        json!([40, 300, 200, 100]),
        json!([50, 310, 100, 40]),
        named.clone(),
    );
    same!(in_holder(kept), {"animations": [], "parts": [], "unresolved": []});
    says(
        reason(&in_holder(held_after(named.clone()))),
        &["moves the parent too"],
    );
}

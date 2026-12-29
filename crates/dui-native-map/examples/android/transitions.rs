//! The views of an Android window while a side of a navigation runs its content transition,
//! against what the framework did on the Android host (`content-*` and `popup-*` in
//! fixtures/native-motion/android.json): the views that move, the transition of the theme or the
//! resource, the waits that its propagation gives each view, and the order of a set. The
//! platform's popup reveals itself from its anchor while it fades in, and fades out as it goes.
use super::motion::{convert, from, takes};
use super::*;
use crate::played::window_values;

/// The host writes its values to three places.
const NEAR: f64 = 0.001;
/// A transition starts on the frame after the one that lays out the change, and its animators one
/// later; the host draws a frame every 20 ms, so its refresh rate is 50 a second.
const LATE: f64 = 40.0;

/// The views of ContentTransitionTakes: three views, then a group with a background and two views.
fn views() -> V {
    json!([
        {"box": [20, 40, 100, 40]},
        {"box": [200, 300, 80, 80], "id": "@id/second"},
        {"box": [40, 560, 280, 60]},
        {"box": [0, 400, 360, 100], "background": true, "children": [
            {"box": [10, 410, 100, 40]}, {"box": [200, 450, 100, 40]}
        ]}
    ])
}

/// The one target of a transition: a view that it takes or leaves out.
fn target(kind: &str, value: &str) -> V {
    json!([{"type": "targets", "children": [{"type": "target", "arguments": {kind: value}}]}])
}

fn resource(kind: &str, arguments: V, children: V) -> V {
    json!({"type": kind, "arguments": arguments, "children": children})
}

/// The time at which the last of the animations ends.
fn gone(animations: &V) -> f64 {
    let ends = list(animations).iter().map(|a| {
        let timing = &a["timing"];
        timing["delayMs"].as_f64().unwrap_or(0.0) + num(&timing["durationMs"])
    });
    ends.fold(f64::NEG_INFINITY, f64::max)
}

/// The animations of one view for a take: the side that comes in, or the one that goes back.
fn converted(name: &str, node: usize) -> V {
    let take = name.strip_prefix("content-").expect("a content take");
    let (kind, side) = take.rsplit_once('-').expect("a side");
    let set = resource(
        "transitionSet",
        json!({"transitionOrdering": "sequential", "duration": 200}),
        json!([
            resource("fade", json!({}), target("targetId", "@id/second")),
            resource(
                "slide",
                json!({"slideEdge": "left", "startDelay": 50}),
                target("excludeId", "@id/second")
            )
        ]),
    );
    let used = match kind {
        "theme" => None,
        "slide" => Some("@android:transition/slide_bottom"),
        "slide-start" => Some("@transition/start"),
        "explode" | "explode-epicenter" => Some("@android:transition/explode"),
        "set" => Some("@transition/set"),
        other => panic!("{other}"),
    };
    let attribute = match side {
        "enter" => "windowEnterTransition",
        _ => "windowReturnTransition",
    };
    let mut fact = json!({
        "motion": "windowTransition", "theme": "Theme.DeviceDefault.Light",
        "items": used.map_or_else(|| json!({}), |used| json!({"windowEnterTransition": used})),
        "transitions": {
            "@transition/start": {"type": "slide", "arguments": {"slideEdge": "start"}},
            "@transition/set": set
        },
        "window": [360, 640], "density": 2, "refreshRate": 50,
        "views": views(), "node": [node], "attribute": attribute
    });
    if kind == "explode-epicenter" {
        fact["epicenter"] = json!([200, 300, 80, 80]);
    }
    convert(fact, "view")
}

#[test]
fn each_view_of_a_window_moves_as_the_framework_moves_it_for_the_transition_of_a_side() {
    let takes = takes();
    let mut count = 0;
    for (name, take) in takes.as_object().expect("takes") {
        if !name.starts_with("content-") {
            continue;
        }
        count += 1;
        for (node, view) in list(&views()).iter().enumerate() {
            let made = converted(name, node);
            // The second view is the epicenter: Explode sends it in a random direction, which is said.
            if name.starts_with("content-explode-epicenter") && node == 1 {
                says(&made["unresolved"][0]["reason"], &["random direction"]);
                continue;
            }
            check(&made["unresolved"], &json!([]), name);
            let animations = &made["animations"];
            // The first frame is read before the change; a view that has gone is drawn no more, and
            // the framework puts its values back then.
            let gone = gone(animations);
            let rows: Vec<_> = list(&take["frames"])[1..]
                .iter()
                .filter(|row| !name.ends_with("-exit") || num(&row[0]) - LATE < gone)
                .collect();
            let times: Vec<_> = rows.iter().map(|row| num(&row[0]) - LATE).collect();
            let shown = window_values(animations, &times, &view["box"][2], &view["box"][3]);
            for (row, shown) in rows.iter().zip(&shown) {
                for (at, key) in ["x", "y", "alpha"].into_iter().enumerate() {
                    let note = format!("{name} view {node} {key} at {} ms", row[0]);
                    near(num(&shown[key]), num(&row[1 + node * 3 + at]), NEAR, &note);
                }
            }
        }
    }
    assert_eq!(count, 12);
}

const ENTER: &str = "windowEnterTransition";
const RETURN: &str = "windowReturnTransition";
const EXIT: &str = "windowExitTransition";
const REENTER: &str = "windowReenterTransition";

/// The animations of the first view for a side with `more` facts.
fn side(attribute: &str, more: V) -> V {
    let fact = json!({
        "motion": "windowTransition", "theme": "Theme.Material", "window": [360, 640],
        "density": 2, "views": views(), "node": [0], "attribute": attribute
    });
    convert(with(fact, more), "view")
}

/// One side that runs a transition of the application.
fn running(resource: V, more: V) -> V {
    let own = json!({"items": {ENTER: "@t"}, "transitions": {"@t": resource}});
    side(ENTER, with(own, more))
}

fn reason(made: &V) -> &V {
    &made["unresolved"][0]["reason"]
}

fn count(made: &V) -> usize {
    list(&made["animations"]).len()
}

fn delay(made: &V) -> V {
    made["animations"][0]["timing"]["delayMs"].clone()
}

#[test]
fn a_side_without_its_own_transition_takes_that_of_the_other_way_and_null_or_a_window_without_activity_transitions_has_none()
 {
    let values = |made: V| -> V {
        let rows = list(&made["animations"]).iter();
        rows.map(|a| {
            let track = &a["tracks"][0];
            let ends = each(&track["keyframes"], "/value/value");
            json!([a["trigger"]["phase"], track["property"], ends])
        })
        .collect()
    };
    // The theme's fade comes in, and the return side, which has none of its own, fades the same way out.
    same!(
        values(side(ENTER, json!({}))),
        [["enter", "opacity", [0, 1]]]
    );
    same!(
        values(side(RETURN, json!({}))),
        [["exit", "opacity", [1, 0]]]
    );
    // The Material theme names no exit transition, so neither the exit nor the reenter side moves.
    for made in [
        side(EXIT, json!({})),
        side(REENTER, json!({})),
        side(ENTER, json!({"items": {ENTER: "@null"}})),
        side(ENTER, json!({"theme": "Theme"})),
        side(
            ENTER,
            json!({"items": {"windowActivityTransitions": false}}),
        ),
    ] {
        same!(made["animations"], []);
    }
    let slide = json!({"items": {EXIT: "@android:transition/slide_left"}});
    assert_eq!(count(&side(REENTER, slide)), 1);
}

#[test]
fn a_side_that_may_not_overlap_waits_for_the_other_window_whose_transition_gives_the_wait() {
    let items = json!({"windowAllowEnterTransitionOverlap": false});
    says(
        reason(&side(ENTER, json!({"items": items}))),
        &["other window"],
    );
    let exiting = json!({
        "platform": "Android", "theme": "Theme.Material",
        "items": {EXIT: "@android:transition/slide_left"},
        "window": [360, 640], "density": 2, "views": views(), "attribute": EXIT
    });
    let waits = call(
        "adapters/native-map/motion-facts.mts#transitionLength",
        json!([exiting]),
    );
    // The longest wait that the slide's propagation gives one of the views, and the slide itself.
    let ends = (0..list(&views()).len()).map(|node| {
        let own = json!({"motion": "windowTransition", "node": [node]});
        gone(&convert(with(exiting.clone(), own), "view")["animations"])
    });
    same!(waits, ends.fold(f64::NEG_INFINITY, f64::max));
    same!(
        delay(&side(ENTER, json!({"items": items, "waitsMs": waits}))),
        waits
    );
    // The flag of the returning window is the one of returns; the side that goes never waits.
    let fade = json!({EXIT: "@android:transition/fade"});
    let returns = with(
        fade.clone(),
        json!({"windowAllowReturnTransitionOverlap": false}),
    );
    same!(
        delay(&side(REENTER, json!({"items": returns, "waitsMs": 120}))),
        120
    );
    let leaving = side(EXIT, json!({"items": with(fade, items)}));
    assert_eq!(count(&leaving), 1);
    same!(delay(&leaving), null);
}

#[test]
fn the_window_background_fades_in_while_the_window_comes_the_first_time() {
    let items = json!({"windowTransitionBackgroundFadeDuration": 500});
    let made = side(ENTER, json!({"part": "background", "items": items}));
    let background = &made["animations"][0];
    same!(
        [
            &background["timing"]["durationMs"],
            &background["tracks"][0]["property"],
            &background["timing"]["fill"]
        ],
        [500, "opacity", "both"]
    );
    let part = json!({"part": "background"});
    let plain = side(ENTER, part.clone());
    same!(plain["animations"][0]["timing"]["durationMs"], 300);
    same!(side(EXIT, part.clone())["animations"], []);
    same!(side(REENTER, part.clone())["animations"], []);
    says(reason(&side(RETURN, part)), &["translucent"]);
}

#[test]
fn the_views_that_move_are_the_visible_ones_and_the_groups_that_move_as_one_as_the_transition_takes_them()
 {
    let fade = |children: V, views: V, node: V| {
        let fade = resource("fade", json!({}), children);
        count(&running(fade, json!({"views": views, "node": node})))
    };
    let whole = |views: V, node: V| fade(json!([]), views, node);
    // A view in a group with a background moves with the group and has no animation of its own.
    assert_eq!(
        [whole(views(), json!([3])), whole(views(), json!([3, 0]))],
        [1, 0]
    );
    let group = json!({"box": [0, 0, 360, 100], "children": [{"box": [0, 0, 100, 40]}]});
    let plain = json!([group]);
    assert_eq!(
        [
            whole(plain.clone(), json!([0])),
            whole(plain, json!([0, 0]))
        ],
        [0, 1]
    );
    let own = with(group, json!({"transitionGroup": true}));
    assert_eq!(whole(json!([own]), json!([0])), 1);
    let named = json!({"box": [0, 0, 360, 100], "transitionName": "hero", "children": []});
    assert_eq!(whole(json!([named]), json!([0])), 1);
    // Views that are not visible, off the window, or shared do not move.
    let one = |more: V| json!([with(json!({"box": [0, 0, 10, 10]}), more)]);
    for own in [
        json!({"visible": false}),
        json!({"box": [400, 0, 10, 10]}),
        json!({"shared": true}),
    ] {
        assert_eq!(whole(one(own.clone()), json!([0])), 0, "{own}");
    }
    let text = "android.widget.TextView";
    let texts = json!({"classes": [text, "android.view.View"]});
    let button = json!({"classes": ["android.widget.Button", "android.view.View"]});
    for (kind, value, view, moves) in [
        ("targetId", "@+id/a", json!({"id": "@id/a"}), 1),
        ("targetId", "@id/a", json!({"id": "@id/b"}), 0),
        ("excludeId", "@id/a", json!({"id": "@id/a"}), 0),
        ("targetName", "hero", json!({"transitionName": "hero"}), 1),
        ("excludeName", "hero", json!({"transitionName": "hero"}), 0),
        ("targetClass", text, texts, 1),
        ("excludeClass", "android.view.View", button, 0),
    ] {
        let moved = fade(target(kind, value), one(view), json!([0]));
        assert_eq!(moved, moves, "{kind} {value}");
    }
    let by_class = resource("fade", json!({}), target("targetClass", text));
    says(reason(&running(by_class, json!({}))), &["classes"]);
}

#[test]
fn a_visibility_mode_a_transition_of_its_own_class_and_one_that_moves_what_stays() {
    let run = |kind: &str, arguments: V| running(view(kind, arguments), json!({}));
    for made in [
        run("slide", json!({"transitionVisibilityMode": "mode_out"})),
        run("fade", json!({"fadingMode": "fade_out"})),
        run("changeBounds", json!({})),
    ] {
        same!(made["animations"], []);
    }
    let own = json!({"type": "transition", "class": "com.example.Reveal", "arguments": {}});
    says(
        reason(&running(own, json!({}))),
        &["own class", ": com.example.Reveal"],
    );
    // AutoTransition fades in after the rest, which has nothing to do, so at once.
    let auto = run("autoTransition", json!({}));
    same!(auto["animations"][0]["tracks"][0]["property"], "opacity");
    same!(delay(&auto), null);
    // A fragment's transition runs in its container.
    let items = json!({"fragmentEnterTransition": "@android:transition/fade"});
    let outside = side("fragmentEnterTransition", json!({"items": items}));
    says(reason(&outside), &["container"]);
    let inside = json!({"items": items, "root": [0, 0, 360, 640]});
    let made = side("fragmentReturnTransition", inside);
    assert_eq!(made["animations"][0]["trigger"]["phase"], "exit");
}

const HERO: &str = "windowSharedElementEnterTransition";

/// The animations of a shared element for a side with `more` facts.
fn hero(attribute: &str, more: V) -> V {
    let fact = json!({
        "motion": "windowTransition", "theme": "Theme.Material", "attribute": attribute,
        "matched": "other/hero", "view": {"transitionName": "hero"}
    });
    convert(with(fact, more), "hero")
}

fn moving(made: &V) -> &V {
    let mut rows = list(&made["animations"]).iter();
    rows.find(|a| !a["geometry"].is_null()).unwrap_or(&NULL)
}

#[test]
fn a_shared_element_moves_from_the_box_of_the_other_screens_by_the_change_bounds_of_its_side() {
    let enter = hero(HERO, json!({}));
    // The theme's move is the ChangeBounds that the host measured (changeBounds-*): 300 ms, eased
    // both ways, content laid out once.
    let bounds = json!({"motion": "widget", "type": "changeBounds", "arguments": {}});
    let bounds = &convert(bounds, "box")["animations"][0]["timing"];
    let moved = moving(&enter);
    for key in ["durationMs", "easing"] {
        assert!(known(&bounds[key]), "{key}");
        same!(moved["timing"][key], bounds[key]);
    }
    same!(
        moved["geometry"],
        {"changes": "both", "keepsPlace": true, "keepsContent": true, "matched": "other/hero"}
    );
    // In the window's overlay it is painted above the rest, unless the theme says otherwise; a
    // fragment's moves in its place.
    let mut rows = list(&enter["animations"]).iter();
    assert!(rows.any(|a| a["tracks"][0]["property"] == "topLayer"));
    let below = json!({"items": {"windowSharedElementsUseOverlay": false}});
    assert_eq!(count(&hero(HERO, below)), 1);
    let fragment =
        json!({"items": {"fragmentSharedElementEnterTransition": "@android:transition/move"}});
    assert_eq!(
        count(&hero("fragmentSharedElementReturnTransition", fragment)),
        1
    );
    // The return side takes the enter one; the sides that hand the element over keep its box.
    let returned = hero("windowSharedElementReturnTransition", json!({}));
    same!(moving(&returned)["geometry"], moved["geometry"]);
    for made in [
        hero("windowSharedElementExitTransition", json!({})),
        hero("windowSharedElementReenterTransition", json!({})),
        hero(HERO, json!({"items": {"windowActivityTransitions": false}})),
    ] {
        same!(made["animations"], []);
    }
}

#[test]
fn a_shared_elements_own_transition_its_targets_and_what_else_differs_between_the_screens() {
    let own = |resource: &V, more: V| {
        let own = json!({"items": {HERO: "@t"}, "transitions": {"@t": resource}});
        hero(HERO, with(own, more))
    };
    let set = resource(
        "transitionSet",
        json!({"duration": 450, "interpolator": "linear", "startDelay": 30}),
        json!([
            view("changeBounds", json!({})),
            view("changeImageTransform", json!({}))
        ]),
    );
    let made = own(&set, json!({}));
    let timing = &moving(&made)["timing"];
    same!(
        [&timing["durationMs"], &timing["delayMs"], &timing["easing"]],
        [450, 30, null]
    );
    says(
        reason(&own(&set, json!({"differs": ["imageMatrix"]}))),
        &["changeImageTransform: imageMatrix"],
    );
    let bounds = |children: V| resource("changeBounds", json!({}), children);
    let excluding = bounds(target("excludeName", "hero"));
    same!(own(&excluding, json!({}))["animations"], []);
    let curved = bounds(json!([view("arcMotion", json!({}))]));
    says(reason(&own(&curved, json!({}))), &["path motion"]);
    says(
        reason(&hero(HERO, json!({"matched": undef()}))),
        &["transition name"],
    );
}

#[test]
fn a_childs_effect_starts_after_its_wait_and_a_random_order_or_an_unknown_place_is_said() {
    let effect = |arguments: V, more: V| {
        let fact = json!({
            "motion": "effect", "type": "alpha",
            "arguments": {"fromAlpha": 0, "toAlpha": 1, "duration": 300},
            "layoutAnimation": view("layoutAnimation", arguments)
        });
        convert(with(fact, more), "child")
    };
    let third = json!({"place": {"index": 2, "count": 4}});
    same!(delay(&effect(json!({"delay": "50%"}), third.clone())), 300);
    let random = json!({"delay": 0.5, "animationOrder": "random"});
    says(reason(&effect(random, third)), &["Random"]);
    says(
        reason(&effect(json!({"delay": 0.5}), json!({}))),
        &["place of the child"],
    );
    // Without a delay every child starts at once.
    let last = effect(json!({}), json!({"place": {"index": 3, "count": 4}}));
    assert_eq!(count(&last), 1);
    same!(delay(&last).as_f64().unwrap_or(0.0), 0);
}

const POPUP: &str = "popupEnterTransition";
const POPUP_EXIT: &str = "popupExitTransition";

/// The popup of PopupTakes: its background, and the anchor above it relative to the popup.
fn popup(attribute: &str, more: V) -> V {
    let fact = json!({
        "motion": "popupTransition", "attribute": attribute, "theme": "Theme.Material",
        "popupStyle": "listPopupWindowStyle", "size": [200, 300],
        "epicenter": [20, -40, 100, 40], "density": 2, "refreshRate": 50
    });
    convert(with(fact, more), "view")
}

/// The keyframe of a track that is shown at a time: the reveal has one for each frame.
fn frame_at<'a>(track: &'a V, timing: &V, time: f64) -> &'a V {
    let start = timing["delayMs"].as_f64().unwrap_or(0.0);
    let share = ((time - start) / num(&timing["durationMs"])).clamp(0.0, 1.0);
    let mut frames = list(&track["keyframes"]).iter();
    let frame = frames.find(|frame| num(&frame["offset"]) >= share - 1e-9);
    &frame.expect("a keyframe")["value"]
}

/// x, y, the height that the reveal adds, the clip's edges and alpha of the popup at each time.
fn popup_shown(animations: &V, times: &[f64]) -> Vec<[f64; 8]> {
    let reveals = |a: &&V| {
        let mut tracks = list(&a["tracks"]).iter();
        tracks.any(|t| t["property"] == "clipShape")
    };
    let rows = list(animations).iter();
    let (reveal, others): (Vec<_>, Vec<_>) = rows.partition(reveals);
    let shown = window_values(&json!(others), times, &json!(200), &json!(300));
    let rows = times.iter().zip(shown);
    rows.map(|(time, shown)| {
        let alpha = num(&shown["alpha"]);
        let Some(reveal) = reveal.first() else {
            return [0.0, 0.0, 0.0, 0.0, 0.0, 200.0, 300.0, alpha];
        };
        let [moved, clip, raised] =
            [0, 1, 2].map(|i| frame_at(&reveal["tracks"][i], &reveal["timing"], *time));
        let edge = &clip["clips"][0]["shape"]["xywh"];
        let [x, y, width, height] = ["x", "y", "width", "height"].map(|k| num(&edge[k]["value"]));
        let by = &moved["operations"][0]["translate"];
        let [across, down] = ["x", "y"].map(|k| num(&by[k]["value"]));
        let raised = num(&raised["value"]) - 16.0;
        [across, down, raised, x, y, x + width, y + height, alpha]
    })
    .collect()
}

#[test]
fn a_popup_comes_and_goes_as_the_framework_shows_it_for_the_transitions_of_its_style() {
    let takes = takes();
    let enter_only = json!({
        "theme": undef(),
        "items": {POPUP: "@android:transition/popup_window_enter", "popupElevation": 16}
    });
    for (name, attribute, more) in [
        ("popup-enter", POPUP, json!({})),
        ("popup-exit", POPUP_EXIT, json!({})),
        ("popup-exit-of-enter", POPUP_EXIT, enter_only),
    ] {
        let made = popup(attribute, more);
        check(&made["unresolved"], &json!([]), name);
        // The first frame is read once the change is made.
        let rows = &list(&takes[name]["frames"])[1..];
        let times: Vec<_> = rows.iter().map(|row| num(&row[0]) - LATE).collect();
        for (row, shown) in rows.iter().zip(popup_shown(&made["animations"], &times)) {
            // A popup that is not shown is drawn no more: the framework puts its alpha back then.
            if matches!(row[9], V::Bool(false)) || row[9].as_f64() == Some(0.0) {
                assert!(shown[7] <= NEAR, "{name} at {} ms is still shown", row[0]);
                continue;
            }
            let mut expected: Vec<_> = list(row)[1..9].iter().map(num).collect();
            // The framework drops the clip when the reveal ends; the whole background is shown.
            if expected[3] == -1.0 {
                expected[3..7].copy_from_slice(&[0.0, 0.0, 200.0, 300.0]);
            }
            for (at, (value, expected)) in shown.iter().zip(expected).enumerate() {
                let note = format!("{name} column {at} at {} ms", row[0]);
                near(*value, expected, NEAR, &note);
            }
        }
    }
}

#[test]
fn the_style_that_the_theme_names_for_a_kind_of_popup_gives_its_transitions() {
    let made = popup(POPUP, json!({}));
    let rows = list(&made["animations"]).iter();
    let kinds: Vec<_> = rows.map(|a| each(&a["tracks"], "/property")).collect();
    same!(
        kinds,
        [["transform", "clipShape", "elevation"], ["opacity"]]
    );
    // The plain theme's popups have a window animation style and no transition.
    same!(popup(POPUP, json!({"theme": "Theme"}))["animations"], []);
    let none = json!({
        "theme": undef(),
        "items": {POPUP: "@android:transition/popup_window_enter", POPUP_EXIT: "@null"}
    });
    same!(popup(POPUP_EXIT, none)["animations"], []);
    says(
        reason(&popup(POPUP, json!({"popupStyle": undef()}))),
        &["style attribute of the theme"],
    );
}

#[test]
fn a_popup_without_an_anchor_reveals_itself_from_its_middle_and_one_whose_anchor_is_not_known_says_so()
 {
    let made = popup(POPUP, json!({"epicenter": null}));
    let start = |track: usize| &made["animations"][0]["tracks"][track]["keyframes"][0]["value"];
    let by = &start(0)["operations"][0]["translate"];
    same!([&by["x"]["value"], &by["y"]["value"]], [0, 0]);
    same!(
        start(1)["clips"][0]["shape"]["xywh"],
        {"x": dp(100), "y": dp(150), "width": dp(0), "height": dp(0)}
    );
    // Leave the key out: an anchor that is not known is not the null of a popup without one.
    let given = call(
        "scripts/platforms/convert-motion.mts#convertMotion",
        json!([[{
            "from": from(), "platform": "Android", "motion": "popupTransition",
            "attribute": POPUP, "theme": "Theme.Material", "popupStyle": "listPopupWindowStyle",
            "size": [200, 300], "density": 2, "refreshRate": 50
        }], {"target": "view"}]),
    );
    says(reason(&given), &["anchor"]);
}

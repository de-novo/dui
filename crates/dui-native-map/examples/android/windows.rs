//! Windows that a navigation brings or takes away on Android, against what the framework did on
//! the Android host (`window-*` and `curve-*` in fixtures/native-motion/android.json): the theme's
//! window animation style names a resource for the attribute, and the resource runs on the window,
//! or, for a fragment, its animators run on the fragment's view.
use super::motion::takes;
use super::*;
use crate::played::window_values;

/// The host writes its values to three places.
const NEAR: f64 = 0.001;
const PLATFORM: &str = "Animation.Activity";

fn convert(fact: V) -> V {
    super::motion::convert(with(json!({"motion": "navigation"}), fact), "card")
}

/// The window and the screen of a take, with more facts of the navigation.
fn on_screen(take: &V, more: V) -> V {
    let window = &take["given"]["window"];
    with(
        json!({"window": window, "screen": window, "screenCornerRadius": 28}),
        more,
    )
}

fn named<'a>(takes: &'a V, attribute: &str) -> &'a V {
    &takes[format!("window-{PLATFORM}-{attribute}")]
}

fn reason(made: &V) -> &V {
    &made["unresolved"][0]["reason"]
}

fn has(animation: &V, property: &str) -> bool {
    let mut tracks = list(&animation["tracks"]).iter();
    tracks.any(|t| t["property"] == property)
}

#[test]
fn a_window_moves_as_the_framework_moves_it_for_each_attribute_of_the_platforms_styles() {
    let takes = takes();
    let mut count = 0;
    for (name, take) in takes.as_object().expect("takes") {
        if !name.starts_with("window-") {
            continue;
        }
        count += 1;
        let given = &take["given"];
        // An animator starts with the frame after the one it is started in, as on a device.
        let animator = word(&given["resource"]).starts_with("@android:animator/");
        let late = if animator { 20.0 } else { 0.0 };
        let made = convert(on_screen(
            take,
            json!({
                "windowAnimationStyle": given["windowAnimationStyle"],
                "attribute": given["attribute"]
            }),
        ));
        check(&made["unresolved"], &json!([]), name);
        // The first frame is read before the window has drawn with the animation.
        let drawn = |row: &&V| match list(row).last() {
            Some(V::Bool(drawn)) => *drawn,
            last => last.and_then(V::as_f64).is_some_and(|v| v != 0.0),
        };
        let rows: Vec<_> = list(&take["frames"])[1..].iter().filter(drawn).collect();
        let times: Vec<_> = rows.iter().map(|row| num(&row[0]) - late).collect();
        let window = &given["window"];
        let shown = window_values(&made["animations"], &times, &window[0], &window[1]);
        for (row, shown) in rows.iter().zip(&shown) {
            let note = |key: &str| format!("{name} {key} at {} ms", row[0]);
            for (at, key) in ["scaleX", "scaleY", "x", "y", "alpha"].iter().enumerate() {
                near(num(&shown[key]), num(&row[at + 1]), NEAR, &note(key));
            }
            let sides = list(&shown["extension"]);
            assert_eq!(sides.len(), 4);
            for (at, side) in sides.iter().enumerate() {
                near(num(side), -num(&row[at + 6]), NEAR, &note("extension"));
            }
        }
    }
    assert_eq!(count, 40);
}

#[test]
fn a_path_interpolator_reads_the_table_that_the_platform_makes_of_its_curve() {
    let takes = takes();
    let frames = &takes["curve-pathInterpolator-0.5-1.0"]["frames"];
    let table = call(
        "adapters/native-map/motion-facts.mts#approximated",
        json!([[[0.5, 1, 1, 1]], 0.002]),
    );
    let points: Vec<_> = list(&table["points"])
        .iter()
        .map(|p| (num(&p["input"]), num(&p["output"])))
        .collect();
    let at = |share: f64| match points.iter().position(|(input, _)| *input > share) {
        Some(0) => points[0].1,
        None => points[points.len() - 1].1,
        Some(next) => {
            let ((from, low), (to, high)) = (points[next - 1], points[next]);
            low + (share - from) / (to - from) * (high - low)
        }
    };
    assert!(!list(frames).is_empty());
    for row in list(frames) {
        let share = num(&row[0]);
        near(at(share) * 1000.0, num(&row[1]), NEAR, &format!("{share}"));
    }
    // The curve itself is more than a thousandth away from the table at a tenth of the time.
    let mut rows = list(frames).iter();
    let tenth = rows.find(|row| num(&row[0]) == 0.1).expect("a tenth");
    assert!((190.0 - num(&tenth[1])).abs() > 0.5);
}

#[test]
fn the_stacking_and_the_corners_of_a_moving_window_are_those_of_its_set() {
    let takes = takes();
    let take = named(&takes, "taskOpenEnterAnimation");
    let run = |attribute: &str| {
        let own = json!({"windowAnimationStyle": PLATFORM, "attribute": attribute});
        convert(on_screen(take, own))["animations"].take()
    };
    let enter = run("taskOpenEnterAnimation");
    let mut rows = list(&enter).iter();
    let around = rows.find(|a| has(a, "zIndex")).expect("the stacking");
    same!(around["trigger"], {"kind": "presence", "phase": "enter"});
    same!(around["timing"]["durationMs"], 500);
    let mut tracks = list(&around["tracks"]).iter();
    let clip = tracks
        .find(|t| t["property"] == "clipShape")
        .expect("the corners");
    let shape = &clip["keyframes"][0]["value"]["clips"][0]["shape"];
    same!(shape["inset"]["round"]["topLeft"], {"x": dp(28), "y": dp(28)});
    // The window that leaves stays under the one that comes.
    let exit = run("taskOpenExitAnimation");
    assert!(!list(&exit).iter().any(|a| has(a, "zIndex")));
}

#[test]
fn the_style_and_the_resources_of_the_application_take_the_place_of_the_platforms() {
    let takes = takes();
    let take = named(&takes, "activityOpenEnterAnimation");
    let own = |attribute: &str| {
        let arguments = json!({"fromAlpha": 0, "toAlpha": 1, "duration": 120});
        let style = json!({
            "activityOpenEnterAnimation": "@anim/fade", "activityOpenExitAnimation": "@null"
        });
        convert(on_screen(
            take,
            json!({
                "windowAnimationStyle": "AppTheme.Windows", "attribute": attribute,
                "styles": {"AppTheme.Windows": style},
                "resources": {"@anim/fade": view("alpha", arguments)}
            }),
        ))
    };
    let made = own("activityOpenEnterAnimation");
    let shown = &made["animations"][0];
    same!(
        [
            &shown["trigger"]["phase"],
            &shown["timing"]["durationMs"],
            &shown["tracks"][0]["property"]
        ],
        ["enter", 120, "opacity"]
    );
    // @null, and an attribute the style does not name, show the window at once.
    let none = own("activityOpenExitAnimation");
    same!([&none["animations"], &none["unresolved"]], [[], []]);
    same!(own("taskOpenEnterAnimation")["animations"], []);
}

#[test]
fn a_navigation_without_the_facts_around_it_stays_unresolved() {
    let takes = takes();
    let take = named(&takes, "taskOpenEnterAnimation");
    let full = json!({"windowAnimationStyle": PLATFORM, "attribute": "taskOpenEnterAnimation"});
    let dialog = json!({"attribute": "launchTaskBehindSourceAnimation", "window": [200, 300]});
    for (more, said) in [
        (json!({"attribute": undef()}), "names the attribute"),
        (
            json!({"windowAnimationStyle": undef()}),
            "names its window animation style",
        ),
        (
            json!({"windowAnimationStyle": "AppTheme.Windows"}),
            "fact of the application",
        ),
        (
            json!({"screenCornerRadius": undef()}),
            "corners of the screen",
        ),
        (dialog, "share of the screen"),
    ] {
        let made = convert(on_screen(take, with(full.clone(), more)));
        says(reason(&made), &[said]);
    }
}

#[test]
fn the_animators_of_a_fragments_set_run_together_or_one_after_the_other() {
    let takes = takes();
    let take = named(&takes, "fragmentOpenEnterAnimation");
    let animator = |name: &str, start: V, end: V, more: V| {
        let given = json!({
            "propertyName": name, "valueFrom": start, "valueTo": end, "duration": 100
        });
        view("objectAnimator", with(given, more))
    };
    let set = |arguments: V, children: V| json!({"type": "set", "arguments": arguments, "children": children});
    let run = |resource: V| {
        convert(on_screen(
            take,
            json!({
                "windowAnimationStyle": "App.Fragments", "attribute": "fragmentOpenEnterAnimation",
                "styles": {"App.Fragments": {"fragmentOpenEnterAnimation": "@animator/in"}},
                "resources": {"@animator/in": resource}
            }),
        ))
    };
    let starts = |resource: V| -> V {
        let made = run(resource);
        let rows = list(&made["animations"]).iter();
        rows.map(|a| {
            let timing = &a["timing"];
            json!([or(&timing["delayMs"], &json!(0)), timing["durationMs"]])
        })
        .collect()
    };
    let parts = json!([
        animator("alpha", json!(0), json!(1), json!({})),
        animator(
            "translationX",
            json!("48dp"),
            json!(0),
            json!({"startOffset": 20})
        )
    ]);
    let together = set(json!({}), parts.clone());
    let sequentially = json!({"ordering": "sequentially"});
    same!(starts(together.clone()), [[0, 100], [20, 100]]);
    same!(
        starts(set(sequentially.clone(), parts)),
        [[0, 100], [120, 100]]
    );
    let scale = animator("scaleX", json!(1), json!(2), json!({}));
    same!(
        starts(set(sequentially, json!([together, scale]))),
        [[0, 100], [20, 100], [120, 100]]
    );
    let made = run(together);
    let moved = &made["animations"][1];
    let start = &moved["tracks"][0]["keyframes"][0]["value"];
    same!(start["operations"][0]["translate"]["x"], dp(48));
    assert_eq!(moved["trigger"]["phase"], "enter");
    let open = animator("alpha", undef(), json!(1), json!({}));
    says(
        reason(&run(set(json!({}), json!([open])))),
        &["starts from the view's own"],
    );
}

#[test]
fn a_popup_window_moves_by_its_own_animation_style_or_drops_down_by_the_platforms() {
    let enter = |more: V| {
        let own = json!({
            "attribute": "windowEnterAnimation", "window": [200, 300], "screen": [360, 640]
        });
        convert(with(own, more))
    };
    let popup = |more: V| enter(with(json!({"popup": true}), more));
    let down = enter(json!({"windowAnimationStyle": "Animation.DropDownDown"}));
    let down = &down["animations"];
    assert!(!list(down).is_empty());
    let own = |style: &str| json!({"isDropDown": true, "popupAnimationStyle": style});
    same!(popup(json!({"isDropDown": true}))["animations"], down);
    same!(
        popup(own("@android:style/Animation.PopupWindow"))["animations"],
        down
    );
    let above = popup(json!({"isDropDown": true, "aboveAnchor": true}));
    assert!(!equal(&above["animations"], down));
    // A popup that does not drop down, or one whose style is @empty (the Material list popups,
    // which run transitions), has no window animation.
    same!(popup(json!({"isDropDown": false}))["animations"], []);
    same!(popup(own("@empty"))["animations"], []);
    let dialog = popup(json!({"popupAnimationStyle": "@android:style/Animation.Dialog"}));
    assert!(!list(&dialog["animations"]).is_empty());
    says(reason(&popup(json!({}))), &["drops down"]);
}

#[test]
fn an_input_methods_theme_names_the_fades_of_its_fullscreen_area_as_the_extract_view_comes_and_goes()
 {
    let rules = read("rules/input/android-windows.v1.json");
    let themes = &rules["themes"];
    // config_shortAnimTime, decelerating in and accelerating out.
    for (item, phase, easing, ends) in [
        ("imeExtractEnterAnimation", "enter", "flipped", [0, 1]),
        ("imeExtractExitAnimation", "exit", "power", [1, 0]),
    ] {
        let resource = word(&themes["Theme.Material.InputMethod"][item]);
        let trigger = json!({"trigger": {"kind": "presence", "phase": phase}});
        let fact = with(
            json!({"motion": "effect"}),
            rules["resources"][resource].clone(),
        );
        let made = super::motion::convert(with(fact, trigger), "area");
        same!(made["unresolved"], []);
        assert_eq!(list(&made["animations"]).len(), 1);
        let shown = &made["animations"][0];
        let track = &shown["tracks"][0];
        same!(
            [
                &shown["trigger"]["phase"],
                &shown["timing"]["durationMs"],
                &shown["timing"]["easing"]["kind"],
                &track["property"]
            ],
            [phase, 200, easing, "opacity"]
        );
        same!(each(&track["keyframes"], "/value/value"), ends);
    }
    assert_eq!(
        themes["Theme.DeviceDefault.InputMethod"]["imeExtractEnterAnimation"],
        "@android:anim/input_method_extract_enter"
    );
}

#[test]
fn the_screen_has_the_backdrop_that_a_window_animation_shows_of_the_first_color_that_the_navigation_gives()
 {
    let alpha = |from: i32, to: i32, duration: i32| {
        view(
            "alpha",
            json!({"fromAlpha": from, "toAlpha": to, "duration": duration}),
        )
    };
    let set = |arguments: V| json!({"type": "set", "arguments": arguments, "children": [alpha(0, 1, 200)]});
    let resources = json!({
        "@anim/open": set(json!({"showBackdrop": true, "backdropColor": "#ff102030"})),
        "@anim/plain": set(json!({"showBackdrop": true})),
        "@anim/close": alpha(1, 0, 450)
    });
    let styles = json!({
        "Animation.Mine": {
            "activityOpenEnterAnimation": "@anim/open", "activityOpenExitAnimation": "@anim/close",
            "taskOpenEnterAnimation": "@anim/open"
        },
        "Animation.Plain": {
            "activityOpenEnterAnimation": "@anim/plain", "activityOpenExitAnimation": "@anim/close"
        }
    });
    let backdrop = |more: V| {
        let fact = json!({
            "motion": "navigationBackdrop", "windowAnimationStyle": "Animation.Mine",
            "styles": styles, "resources": resources,
            "windows": [
                {"attribute": "activityOpenEnterAnimation"},
                {"attribute": "activityOpenExitAnimation"}
            ]
        });
        super::motion::convert(with(fact, more), "screen")
    };
    let shown = |more: V| -> V {
        let made = backdrop(more);
        same!(made["unresolved"], []);
        let rows = list(&made["animations"]).iter();
        rows.map(|a| {
            let track = &a["tracks"][0];
            let color = &track["keyframes"][0]["value"]["value"];
            json!([a["timing"]["durationMs"], track["property"], color])
        })
        .collect()
    };
    // The backdrop stays until the window that goes has finished too.
    same!(shown(json!({})), [[450, "background", "#102030"]]);
    same!(
        shown(json!({"optionsColor": "#80aabbcc"})),
        [[450, "background", "#aabbcc"]]
    );
    // Without its own color the backdrop takes the theme's, where it is opaque.
    let plain = |color: &str| {
        shown(json!({"windowAnimationStyle": "Animation.Plain", "colorBackground": color}))
    };
    same!(plain("#fffafafa"), [[450, "background", "#fafafa"]]);
    same!(plain("#80fafafa"), []);
    same!(shown(json!({"windowAnimationStyle": PLATFORM})), []);
    let open = backdrop(json!({"windowAnimationStyle": "Animation.Plain"}));
    says(reason(&open), &["colorBackground"]);
    let task = json!({"windows": [{"attribute": "taskOpenEnterAnimation"}]});
    says(reason(&backdrop(task.clone())), &["overview background"]);
    same!(
        shown(with(task, json!({"translucent": true}))),
        [[200, "background", "#102030"]]
    );
}

#[test]
fn a_shown_window_whose_frame_moves_slides_from_its_old_place_unless_its_theme_or_a_pinned_window_says_not()
 {
    let moved = |more: V| {
        let fact = json!({
            "motion": "windowMove", "theme": "Theme.Material",
            "before": [20, 300], "after": [20, 120]
        });
        super::motion::convert(with(fact, more), "dialog")
    };
    let made = moved(json!({}));
    same!(made["unresolved"], []);
    let shown = &made["animations"][0];
    // window_move_from_decor: config_mediumAnimTime, decelerate_quint.
    same!(shown["timing"]["durationMs"], 400);
    same!(
        shown["timing"]["easing"],
        {"kind": "flipped", "easing": {"kind": "power", "exponent": 5}}
    );
    same!(
        each(
            &shown["tracks"][0]["keyframes"],
            "/value/operations/0/translate/y/value"
        ),
        [180, 0]
    );
    for still in [
        json!({"windowNoMoveAnimation": true}),
        json!({"pinned": true}),
        json!({"after": [20, 300]}),
    ] {
        same!(moved(still)["animations"], []);
    }
    says(
        reason(&moved(json!({"theme": undef()}))),
        &["windowNoMoveAnimation"],
    );
}

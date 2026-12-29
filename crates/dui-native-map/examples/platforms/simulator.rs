//! What UIKit shows on an iOS simulator and not under Mac Catalyst: scripts/platforms/uikit-simulator.mjs
//! records it in fixtures/native-motion/uikit-simulator.json.
use super::*;

fn snaps() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["snaps"]
}
fn pages() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["pages"]
}
fn flash() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["flash"]
}
fn zooms() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["zooms"]
}
fn keyboard() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["keyboard"]
}
fn tilts() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["tilts"]
}
fn bounces() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["bounces"]
}
fn sections() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["sections"]
}
fn alongside() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["alongside"]
}
fn pinches() -> &'static V {
    &read("fixtures/native-motion/uikit-simulator.json")["pinches"]
}
fn bars() -> &'static V {
    &read("fixtures/native-motion/uikit-status-bar.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn animations_of(fact: impl Js, options: impl Js) -> V {
    let fact = json!(fact);
    let options = json!(options);
    let made3 = convert_motion(
        json!([with(
            json!({"from": from(), "platform": "iOS"}),
            fact.clone()
        )]),
        with(json!({"target": "card"}), options.clone()),
    );
    same!(made3["unresolved"], []);
    made3["animations"].clone()
}
/// The shapes of the items by UIKit's number: a box, an oval and a triangle.
fn shape(kind: &V, x: f64, y: f64) -> V {
    match kind.as_u64() {
        Some(0) => json!({}),
        Some(1) => json!({"shape": "ellipse"}),
        Some(2) => json!({"path": [
            {"kind": "move", "x": -x, "y": -y},
            {"kind": "line", "x": x, "y": y},
            {"kind": "line", "x": -x, "y": y},
            {"kind": "close"},
        ]}),
        other => unreachable!("a shape of kind {other:?}"),
    }
}
#[test]
fn an_item_snaps_to_its_point_by_four_springs() {
    for row4 in list(&snaps()) {
        let snap = with(
            json!({"snapPoint": {"x": row4["move"][0], "y": row4["move"][1]}}),
            (if !known(&row4["damping"]) {
                json!({})
            } else {
                json!({"damping": row4["damping"]})
            }),
        );
        let behaviors = json!([{"type": "UISnapBehavior", "arguments": snap}, {"type": "UIDynamicItemBehavior", "arguments": {"allowsRotation": row4["turns"], "density": row4["density"]}}]);
        let found = body_places(
            json!({"platform": "iOS", "items": [with(json!({"center": {"x": 0, "y": 0}, "size": {"width": row4["size"][0], "height": row4["size"][1]}}), shape(&row4["kind"], num(&row4["size"][0]) / 2., num(&row4["size"][1]) / 2.))], "behaviors": behaviors}),
            &from_end(&row4["places"], 1)[0],
        );
        for row5 in list(&row4["places"]) {
            let expected = slice(&row5, 1, None);
            let made6 = found[(num(&row5[0]) - 1.) as usize].clone();
            for (axis, value) in list(&json!([
                made6[0][0],
                made6[0][1],
                (num(&made6[0][2]) * 180.) / PI
            ]))
            .iter()
            .enumerate()
            {
                let gap = num(value) - num(&expected[axis]);
                assert!(
                    gap.abs() < 0.03,
                    "{snap}, step {}: {value}, not {}",
                    row5[0],
                    expected[axis]
                );
            }
        }
    }
}

#[test]
fn a_page_scrolls_away_for_the_next_one_also_in_right_to_left_text() {
    let area = json!({"width": 300, "height": 400});
    for row7 in list(&pages()) {
        let made8 = split(&row7["way"], " ");
        let space = (if row7["way"] == "vertical reverse" {
            json!(0)
        } else {
            json!(20)
        });
        let transition = json!({"type": "UIPageViewController.TransitionStyle.scroll", "arguments": {"navigationOrientation": made8[0], "direction": made8[1], "interPageSpacing": space}});
        let animations = animations_of(
            json!({"motion": "transition", "transition": transition, "size": area}),
            json!({"direction": (if truthy(&row7["rightToLeft"]) { "rtl" } else { "ltr" })}),
        );
        let steps = list(&row7["steps"]);
        // A busy Mac draws a frame later than its time.
        let best = nearest(34, 1., |lates| {
            let times = || {
                let late = lates.iter();
                late.flat_map(|late| {
                    let steps = steps.iter();
                    steps.map(move |step| (num(&step[0]) * 1000. - late).max(0.))
                })
            };
            let mut farthest = vec![0_f64; lates.len()];
            for (index, phase) in ["exit", "enter"].into_iter().enumerate() {
                let own = keep(&animations, |row10| row10["trigger"]["phase"] == phase);
                let shown = looks(&own, &area, times());
                for (far, shown) in farthest.iter_mut().zip(shown.chunks(steps.len())) {
                    for (step, look) in steps.iter().zip(shown) {
                        let [x, y] = [0, 1].map(|at| num(&look["corners"][0][at]));
                        let place = &step[index + 1];
                        *far = far
                            .max((x + 150. - num(&place[0])).abs())
                            .max((y + 200. - num(&place[1])).abs());
                    }
                }
            }
            farthest
        });
        assert!(best < 1., "{}: {best}", say(&row7["way"]));
    }
}

#[test]
fn the_bars_of_a_scroll_view_flash() {
    let made12 = animations_of(
        json!({"motion": "widget", "type": "scrollIndicatorsFlash", "arguments": {"thumbColor": "#000000"}}),
        undef(),
    );
    same!(made12[0]["timing"]["durationMs"], 1500);
    same!(
        each_of(&made12[0]["tracks"][0]["keyframes"], |row13| {
            row13["offset"].clone()
        }),
        [0, 0.333333, 0.666667, 1]
    );
    let ramp =
        json!({"easing": {"kind": "cubicBezier", "points": [0.42, 0, 0.58, 1]}, "durationMs": 500});
    let far = nearest(17, 0.05, |lates| {
        misses(flash(), lates, |times| {
            let rises = times.iter();
            let rises = rises.map(|time| if *time < 1000. { *time } else { time - 1000. });
            let shares = played("play-motion.progressAt", &json!({"timing": ramp}), rises);
            let shares = times.iter().zip(&shares);
            shares
                .map(|(time, share)| {
                    if *time < 1000. {
                        num(share)
                    } else {
                        1. - num(share)
                    }
                })
                .collect()
        })
    });
    assert!(far < 0.05, "{far}");
}

#[test]
fn a_zoom_takes_longer_the_more_it_changes() {
    for row15 in list(&zooms()) {
        let made16 = animations_of(
            json!({"motion": "change", "box": "both", "spec": {"type": "UIScrollView.setZoomScale", "arguments": {"zoomScale": row15["from"], "to": row15["to"]}}}),
            undef(),
        );
        for row17 in list(&row15["animations"]) {
            assert!(
                (num(&made16[0]["timing"]["durationMs"]) - (num(&row17["duration"]) * 1000.)).abs()
                    < 0.01,
                "{} to {}: {}",
                say(&row15["from"]),
                say(&row15["to"]),
                say(&made16[0]["timing"]["durationMs"])
            );
            same!(made16[0]["timing"]["easing"]["points"], row17["bezier"]);
        }
    }
}

#[test]
fn a_view_moves_with_the_keyboard_on_its_spring() {
    for row18 in list(&keyboard()) {
        let message = format!(
            "UIResponder.Keyboard{}{}Message",
            word(&row18["name"])[..1].to_uppercase(),
            &word(&row18["name"])[1..]
        );
        let spec = json!({"type": "UIView.animate", "arguments": {"withDuration": format!("{message}.animationDuration"), "options": [format!("{message}.animationCurve")]}});
        let made19 = animations_of(
            json!({"motion": "change", "box": "position", "spec": spec}),
            undef(),
        );
        // Core Animation damps no more than to the critical amount.
        same!(made19[0]["timing"]["easing"], {"kind": "spring", "mass": row18["animations"][0]["spring"]["mass"], "stiffness": row18["animations"][0]["spring"]["stiffness"], "damping": num(&row18["animations"][0]["spring"]["damping"]).min(2. * (num(&row18["animations"][0]["spring"]["mass"]) * num(&row18["animations"][0]["spring"]["stiffness"])).sqrt())});
        assert!(
            (num(&made19[0]["timing"]["durationMs"])
                - (num(&row18["animations"][0]["duration"]) * 1000.))
                .abs()
                < 0.01
        );
        let made20 = animations_of(
            json!({"motion": "change", "box": "position", "spec": {"type": "UIView.animate", "arguments": {"withDuration": format!("{message}.animationDuration")}}}),
            undef(),
        );
        assert!(
            (num(&made20[0]["timing"]["durationMs"]) - (num(&row18["duration"]) * 1000.)).abs()
                < 0.01
        );
    }
}

#[test]
fn a_view_with_a_motion_effect_is_where_the_tilt_of_the_device_puts() {
    for row21 in list(&tilts()) {
        for row22 in list(
            &json!([["Horizontal", "center.x", {"from": -10, "to": 30}, row21["across"]], ["Vertical", "center.y", {"from": 4, "to": 8}, row21["down"]]]),
        ) {
            let spec = json!({"type": "UIInterpolatingMotionEffect", "arguments": {"type": format!(".tiltAlong{}Axis", say(&row22[0])), "viewerOffset": {"horizontal": row21["horizontal"], "vertical": row21["vertical"]}}});
            let animations = animations_of(
                json!({"motion": "animate", "input": row22[1], "values": row22[2], "spec": spec}),
                undef(),
            );
            same!(animations[0]["timing"]["paused"], true);
            let share = progress_at(&animations[0], 0);
            assert!(
                ((num(&row22[2]["from"])
                    + ((num(&row22[2]["to"]) - num(&row22[2]["from"])) * share))
                    - number(&row22[3][word(&row22[1])]))
                .abs()
                    < 0.001
            );
        }
    }
}

#[test]
fn the_status_bar_fades_as_long_as_the_animation_around_the_change() {
    for row23 in list(&bars()) {
        let values = json!({"preferredStatusBarUpdateAnimation": format!("UIStatusBarAnimation.{}", say(&row23["animation"])), "duration": row23["duration"]});
        let all = animations_of(
            json!({"motion": "transition", "transition": {"type": "UIViewController.setNeedsStatusBarAppearanceUpdate", "arguments": values}}),
            undef(),
        );
        let animations = keep(&all, |row24| {
            row24["trigger"]["phase"]
                == (if truthy(&row23["hides"]) {
                    "exit"
                } else {
                    "enter"
                })
        });
        let moves = size(&animations) > 0. && truthy(&row23["duration"]);
        let far = nearest(125, 0.03, |lates| {
            misses(&row23["steps"], lates, |times| {
                if !moves {
                    let still = if truthy(&row23["hides"]) { 0. } else { 1. };
                    return vec![still; times.len()];
                }
                let shown = looks(&animations, &json!({"width": 1, "height": 1}), times);
                shown.iter().map(|look| num(&look["opacity"])).collect()
            })
        });
        assert!(
            far < 0.03,
            "{}, {}: {far}",
            say(&row23["animation"]),
            say(&row23["duration"])
        );
    }
}

/// The only way that the content has moved, in points at each time.
fn moved_at(animations: &V, axis: &str, times: Vec<f64>) -> Vec<f64> {
    let only = &animations[0];
    let calls = times
        .into_iter()
        .map(|time| json!([{"$ref": "held0"}, {"$ref": "held1"}, time]));
    let held = [&only["tracks"][0], &only["timing"]];
    let shown = replayed("play-motion.between", &held, calls);
    let moved = |frame: &V| num(&frame["value"]["operations"][0]["translate"][axis]["value"]);
    shown
        .iter()
        .map(|at| moved(&at[0]) + (moved(&at[1]) - moved(&at[0])) * num(&at[2]))
        .collect()
}
/// UIKit puts the content at half points.
const HALF: f64 = 0.5;
#[test]
fn content_past_its_edge_follows_the_finger_and_comes_back() {
    fn scroll(impact: impl Js, given: impl Js) -> V {
        let given = preset(given, json!({}));
        animations_of(
            json!({"motion": "widget", "type": "UIScrollView", "arguments": given, "impact": impact}),
            undef(),
        )
    }
    for row30 in list(&bounces()) {
        let axis = (if row30["side"] == "top" { "y" } else { "x" });
        for row31 in list(&row30["held"]) {
            let past = moved_at(
                &scroll(
                    json!({"side": row30["side"], "length": row30["length"], "pulled": num(&row31[0]) / num(&row30["length"]), "isHeld": true}),
                    undef(),
                ),
                axis,
                vec![0.],
            )[0] - num(&row31[1]);
            assert!(past.abs() <= HALF / 2. + 0.01, "{past}");
        }
        // A fling is at the edge when UIKit takes over.
        let pulled = (if num(&row30["back"][0][1]) > 0. {
            json!(
                (num(&row30["back"][0][1])
                    / (0.55 * (1. - (num(&row30["back"][0][1]) / num(&row30["length"])))))
                    / num(&row30["length"])
            )
        } else {
            json!(0)
        });
        let way = scroll(
            json!({"side": row30["side"], "length": row30["length"], "pulled": pulled, "velocity": row30["speed"]}),
            undef(),
        );
        let back = slice(&row30["back"], 1, None);
        let off = nearest(40, HALF, |lates| {
            misses(&back, lates, |times| moved_at(&way, axis, times))
        });
        assert!(
            off <= HALF,
            "{}, {} points a second: {}",
            say(&row30["side"]),
            say(&row30["speed"]),
            off
        );
    }
    let drag = json!({"side": "top", "length": 400, "pulled": 0.2});
    for off in list(&json!(["bounces", "bouncesVertically"])) {
        same!(scroll(&drag, json!({(word(&off)): false})), []);
    }
    same!(
        size(&scroll(&drag, json!({"bouncesHorizontally": false}))),
        1
    );
    for row33 in list(&sections()) {
        let switches = without(&row33, &["bounce"]);
        let across = with(drag.clone(), json!({"side": "left"}));
        for fits in list(&json!([false, true])) {
            check(
                &json!(size(&scroll(
                    with(across.clone(), json!({"fits": fits})),
                    json!({"bounce": row33["bounce"]})
                ))),
                &json!(size(&scroll(
                    with(across.clone(), json!({"fits": fits})),
                    &switches
                ))),
                word(&row33["bounce"]),
            );
        }
    }
    let made34 = scroll(with(drag.clone(), json!({"side": "bottom"})), undef());
    assert!(
        moved_at(&made34, "y", vec![0.])[0] < 0.,
        "content past its end moves up"
    );
}

/// The transitions of the system by the names in the fixture.
fn transitions() -> V {
    json!({"cover": "UIModalTransitionStyle.coverVertical", "page sheet": "UIModalTransitionStyle.coverVertical", "form sheet": "UIModalTransitionStyle.coverVertical", "dissolve": "UIModalTransitionStyle.crossDissolve", "flip": "UIModalTransitionStyle.flipHorizontal", "push": "UINavigationController.pushViewController", "pop": "UINavigationController.popViewController", "own": {"type": "UIView.animate", "arguments": {"withDuration": 0.8, "options": ["curveLinear"]}}})
}
#[test]
fn a_view_of_the_application_moves_beside_a_transition_as_the_system() {
    for row35 in list(&alongside()) {
        let name = word(&row35["name"]);
        let transition = transitions()[name
            .strip_suffix(" comes")
            .or(name.strip_suffix(" goes"))
            .unwrap_or(name)]
        .clone();
        let made36 = animations_of(
            json!({"motion": "change", "box": "position", "spec": {"type": "UIViewControllerTransitionCoordinator.animate", "arguments": {"transition": transition}}}),
            undef(),
        );
        // Its box went 100 points from 30 to 130; the end of a spring is a jump of what no one sees.
        // The times are right to about a millisecond, in which the fastest goes half a point.
        let steps = slice(&row35["steps"], 0, Some(-2));
        let far = nearest(90, 0.6, |lates| {
            misses(&steps, lates, |times| {
                let shares = played("play-motion.progressAt", &made36[0], times);
                shares.iter().map(|share| 30. + 100. * num(share)).collect()
            })
        });
        assert!(far < 0.6, "{name}: {far}");
    }
}

#[test]
fn a_pinch_past_the_limits_shows_less_and_less_of_it_and_goes_back() {
    let made38 = json!([0.8, 1.5]);
    for row39 in list(&pinches()) {
        let zoomed = |pinch: V, given: V| {
            let given = preset(given, json!({}));
            animations_of(
                json!({"motion": "widget", "type": "UIScrollView", "arguments": with(json!({"minimumZoomScale": made38[0], "maximumZoomScale": made38[1]}), given.clone()), "pinch": pinch}),
                undef(),
            )
        };
        fn scales(given40: impl Js) -> V {
            let given40 = json!(given40);

            each_of(&given40[0]["tracks"][0]["keyframes"], |row41| {
                row41["value"]["operations"][0]["scale"]["x"].clone()
            })
        }
        for row42 in list(&row39["held"]) {
            assert!(
                (num(&scales(zoomed(json!({"scale": row42[0], "isHeld": true}), undef()))[0])
                    - num(&row42[1]))
                .abs()
                    < 0.0002,
                "{}: {}",
                say(&row42[0]),
                say(&row42[1])
            );
        }
        let made43 = from_end(&row39["held"], 1);
        assert!(
            (num(&scales(zoomed(json!({"scale": made43[0]}), undef()))[1]) - num(&row39["to"]))
                .abs()
                < 1e-9
        );
        // The way back is as long as from the zoom that shows as the fingers go.
        let made44 = zoomed(
            json!({"scale": (if equal(&row39["to"], &made38[1]) { num(&made38[1]) / (2. - (num(&row39["shown"]) / num(&made38[1]))) } else { num(&made38[0]) * (2. - (num(&made38[0]) / num(&row39["shown"]))) })}),
            undef(),
        );
        assert!(
            (num(&made44[0]["timing"]["durationMs"]) - (num(&row39["duration"]) * 1000.)).abs()
                < 2.,
            "{} to {}: {}, not {}",
            say(&row39["shown"]),
            say(&row39["to"]),
            say(&made44[0]["timing"]["durationMs"]),
            num(&row39["duration"]) * 1000.
        );
        same!(made44[0]["timing"]["easing"]["points"], row39["bezier"]);
        same!(
            scales(zoomed(
                json!({"scale": made43[0], "isHeld": true}),
                json!({"bouncesZoom": false})
            ))[0],
            row39["to"]
        );
    }
}

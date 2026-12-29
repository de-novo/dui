//! Names, arguments and curves of the source before a motion is made of them.
use super::table::{arguments_from, arguments_of, rule_of};
use super::timing::{curve_of, milliseconds, timing_of};
use super::*;
use serde_json::json as facts;

fn curve(platform: &str, value: &F) -> Read<F> {
    curve_of(platform, Some(value))
}

#[test]
fn renamed_arguments_keep_their_values_and_an_override_that_is_unset() {
    let own = handle(4.);
    let rule = json(
        r#"{"rename":{"incoming":"child"},"defaults":{"child":"fallback","flag":true},"switches":{"flag":{"child":"on","another":2}}}"#,
    );
    let read = |given: F| arguments_of(&rule, Some(&given));
    let values = read(rec! {"incoming" => &own}).expect("arguments");
    assert_eq!(values.at("child"), &own);
    let names: Vec<&str> = values
        .pairs()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["child", "flag", "another"]);
    let unset = rec! {"type" => "Call", "arguments" => rec!{}, "unset" => ["incoming"]};
    let values = arguments_from(&rule, &unset).expect("arguments");
    assert_eq!(values.field("child"), None);
    assert_eq!(values.at("another").number(), Some(2.));
    let extra = json(r#"{"__proto__":0,"起点":1}"#);
    refused(read(extra), "argument: __proto__, 起点");
    refused(arguments_of(&rule, Some(&text("ab"))), "argument: 0, 1");
    refused(arguments_of(&rule, Some(&json("[1,2]"))), "argument: 0, 1");
    assert_eq!(rule_of("iOS", "curves", "constructor"), Ok(None));
}

#[test]
fn an_unknown_motion_between_two_keeps_its_source_and_takes_no_target() {
    let change = |easing: &str, line: i32| {
        fact(facts!({
            "platform": "Compose", "motion": "animate", "input": "alpha",
            "values": {"from": 0, "to": 1},
            "spec": {"type": "tween", "arguments": {"easing": easing}},
            "from": {"syntax": "modifier", "text": "α", "location": {
                "file": "動き.kt", "line": line, "column": 2, "start": 1, "end": 3,
            }},
        }))
    };
    let missing = change("不明", 7);
    let given = [
        change("LinearEasing", 4),
        missing.clone(),
        change("FastOutSlowInEasing", 8),
    ];
    let result = converted("card", &given);
    let seen: Vec<_> = result
        .at("animations")
        .items()
        .iter()
        .map(|run| (run.string("id"), run.at("location").at("line").number()))
        .collect();
    assert_eq!(
        seen,
        [
            (Some("card/motion-1"), Some(4.)),
            (Some("card/motion-2"), Some(8.))
        ]
    );
    let reason = rec! {"reason" => "The curve is not known: 不明"};
    assert_eq!(
        result.at("unresolved"),
        &F::List(vec![with(missing.at("from"), reason)])
    );
}

#[test]
fn a_delay_inside_an_alternating_repeat_has_its_own_reason() {
    let repeat = |mode: &str| {
        let spec = facts!({"type": "repeatable", "arguments": {
            "iterations": 2, "repeatMode": mode,
            "animation": {"type": "tween", "arguments": {
                "durationMillis": 250, "delayMillis": 50, "easing": "LinearEasing",
            }},
        }});
        with_cx(|c| timing_of(c, "Compose", Some(&fact(spec))))
    };
    let run = repeat("RepeatMode.Restart").expect("restart");
    let start = run.at("timing").at("easing").at("start").number();
    assert_eq!(start, Some(1. / 6.));
    assert!(repeat("RepeatMode.Reverse").is_err());
}

#[test]
fn malformed_path_data_is_a_reason() {
    let path = |data: &str| {
        let call = facts!({"type": "pathInterpolator", "arguments": {"pathData": data}});
        curve("Android", &fact(call))
    };
    assert!(path("📘").is_err());
    refused(path("M0 0L1 1M0 0"), "one contour");
    assert!(curve("Compose", &text("\u{fffd}")).is_err());
    let points = r#"{"kind":"points","points":[{"input":0,"output":0},{"input":1,"output":1}]}"#;
    assert!(agrees(
        &path("M0 0L1 1").expect("a line"),
        &json(points),
        0.
    ));
}

#[test]
fn unset_arguments_do_not_bring_defaults_back_even_in_nested_curves() {
    let period = curve("Flutter", &text("ElasticOutCurve")).expect("default");
    assert_eq!(period.at("period").number(), Some(0.4));
    let calls = |kind: &str, name: &str| {
        let call = |given: F| rec! {"type" => kind, "arguments" => rec!{name => given}};
        [
            rec! {"type" => kind, "arguments" => rec!{}, "unset" => [name]},
            call(handle(5.)),
            call(F::numeric(f64::NAN)),
        ]
    };
    for elastic in calls("ElasticOutCurve", "period") {
        let nested = rec! {"type" => "FlippedCurve", "arguments" => rec!{"curve" => elastic}};
        refused(
            curve("Flutter", &nested),
            "A motion value is not known: period",
        );
    }
    for duration in calls("Duration", "seconds") {
        let read = milliseconds("Flutter", Some(&duration), None, "ms");
        refused(read, "The duration is not known: seconds");
    }
}

#[test]
fn an_unknown_easing_mode_keeps_the_spelling_of_the_source() {
    for (mode, label) in [
        ("0", "0"),
        ("true", "true"),
        ("null", "null"),
        ("{}", "[object Object]"),
    ] {
        let given = rec! {"EasingMode" => json(mode)};
        let spec = rec! {"type" => "PowerEase", "arguments" => given};
        let reason = format!("The easing mode is not known: {label}");
        assert_eq!(curve("WinUI", &spec), Err(reason));
    }
    let spec = rec! {"type" => "PowerEase", "arguments" => rec!{}, "unset" => ["EasingMode"]};
    let reason = "The easing mode is not known: undefined".to_owned();
    assert_eq!(curve("WinUI", &spec), Err(reason));
}

#[test]
fn malformed_facts_leave_a_reason_and_no_guess() {
    let reason = |given: serde_json::Value| {
        let result = converted("card", &[fact(given)]);
        assert_eq!(result.at("animations"), &F::List(vec![]));
        result.at("unresolved").items()[0]
            .string("reason")
            .map(str::to_owned)
    };
    let no_style = "The input writes no style value";
    let change = |inputs: serde_json::Value| {
        facts!({"platform": "iOS", "motion": "change", "inputs": inputs, "spec": {
            "type": "UIViewPropertyAnimator",
            "arguments": {"duration": 1, "curve": "UIView.AnimationCurve.linear"},
        }})
    };
    assert_eq!(reason(change(facts!([null]))).as_deref(), Some(no_style));
    assert_eq!(reason(change(facts!([false]))).as_deref(), Some(no_style));
    let named = format!("{no_style}: enter");
    assert_eq!(reason(change("enter".into())), Some(named));
    let symbol = facts!({
        "platform": "iOS", "motion": "symbol", "effect": "variableColor.iterative", "layers": 0,
    });
    assert!(reason(symbol).is_some_and(|text| text.contains("does not name their nodes")));
    let press = facts!({
        "platform": "Flutter", "motion": "widget", "type": "InkRipple",
        "arguments": {"color": "#0000ff", "containedInkWell": true, "radius": 40},
        "press": {"at": [-30], "held": true},
    });
    let place = "The place of the press is known only in playback";
    assert_eq!(reason(press).as_deref(), Some(place));
    let scroll = facts!({
        "platform": "iOS", "motion": "scroll", "input": "opacity",
        "configuration": "interactive", "size": 100, "viewport": 400,
    });
    assert_eq!(
        reason(scroll).as_deref(),
        Some("A motion value is not known: values")
    );
    let bodies = facts!({
        "platform": "iOS", "motion": "bodies", "behaviors": "enter",
        "items": [{"center": {"x": 200, "y": 100}, "size": {"width": 100, "height": 100}}],
    });
    assert_eq!(
        reason(bodies).as_deref(),
        Some("The list is not known: behaviors")
    );
    // A frame without its value is not one that stays where it was.
    let frames = facts!({
        "platform": "iOS", "motion": "animate", "input": "transform.translation.x",
        "spec": {"type": "CAKeyframeAnimation", "arguments": {
            "duration": 1, "values": [0, null, 0, 300], "keyTimes": [0, 0.2, 0.7, 1],
            "calculationMode": "paced",
        }},
    });
    assert_eq!(
        reason(frames).as_deref(),
        Some("A motion value is not known: distance")
    );
    // Part of a transition needs both of its ends.
    let push = facts!({
        "platform": "iOS", "motion": "transition", "size": {"width": 100, "height": 40},
        "transition": {
            "type": "CATransition.push", "unset": ["endProgress"],
            "arguments": {"subtype": "fromLeft", "startProgress": 0.25},
        },
        "spec": {"type": "CAMediaTiming", "arguments": {"duration": 1}},
    });
    assert_eq!(
        reason(push).as_deref(),
        Some("A motion value is not known: endProgress")
    );
}

#[test]
fn a_function_in_place_of_all_arguments_names_none() {
    let rule = json(r#"{"defaults":{"child":"fallback"}}"#);
    let values = arguments_of(&rule, Some(&handle(3.))).expect("defaults");
    assert_eq!(values.pairs().len(), 1);
}

/// `v` with `to` wherever it has `from`, for numbers that JSON has no form for.
fn replaced(v: &F, from: &F, to: &F) -> F {
    match v {
        F::List(items) => F::List(items.iter().map(|v| replaced(v, from, to)).collect()),
        F::Record(fields) => F::Record(
            fields
                .iter()
                .map(|(key, v)| (key.clone(), replaced(v, from, to)))
                .collect(),
        ),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => {
            if v.number().is_some() && v.number() == from.number() {
                to.clone()
            } else {
                v.clone()
            }
        }
    }
}
fn first_reason(result: &F) -> &str {
    result.at("unresolved").items()[0]
        .string("reason")
        .unwrap_or_default()
}

#[test]
fn a_duration_without_an_end_is_not_known() {
    let repeated = "The reference does not say how long one repetition of a spring lasts";
    let ways = [
        (rec! {}, "The duration is not known"),
        (rec! {"repeatCount" => 2.}, repeated),
    ];
    for (arguments, reason) in ways {
        let arguments = with(&rec! {"duration" => f64::INFINITY}, arguments);
        for more in [rec! {}, rec! {"removedAfter" => 0.4}] {
            let given = rec! {
                "platform" => "iOS", "motion" => "animate", "input" => "opacity",
                "values" => rec!{"from" => 1., "to" => 0.},
                "spec" => rec!{"type" => "CABasicAnimation", "arguments" => &arguments},
            };
            let result = converted("card", &[with(&given, more)]);
            assert_eq!(result.at("animations"), &F::List(vec![]));
            assert_eq!(first_reason(&result), reason);
        }
    }
    let pictures = rec! {
        "platform" => "iOS", "motion" => "pictures",
        "pictures" => ["#111111", "#222222"],
        "spec" => rec!{
            "type" => "UIImage.animatedImage",
            "arguments" => rec!{"duration" => f64::INFINITY},
        },
    };
    let result = converted("card", &[pictures]);
    assert_eq!(first_reason(&result), repeated);
}

#[test]
fn an_undefined_entry_of_a_list_is_not_zero() {
    let unset = || handle(0.);
    for at in [
        [F::numeric(-30.), unset()],
        [unset(), F::numeric(-6.)],
        [F::numeric(-1.), F::Bool(true)],
    ] {
        for kind in ["InkSplash", "InkSparkle", "InkRipple"] {
            let press = rec! {
                "platform" => "Flutter", "motion" => "widget", "type" => kind,
                "arguments" => rec!{
                    "color" => "#0000ff", "containedInkWell" => true, "radius" => 40.,
                },
                "press" => rec!{"at" => at.clone(), "held" => true},
            };
            let result = converted("card", &[press]);
            assert_eq!(result.at("animations"), &F::List(vec![]), "{kind}");
            let place = "The place of the press is known only in playback";
            assert_eq!(first_reason(&result), place, "{kind}");
        }
    }
    let lists = [
        (
            "macOS",
            "NSImageView.animates",
            rec! {"loopCount" => 2.},
            0.2,
        ),
        ("Android", "animation-list", rec! {}, 100.),
    ];
    for (platform, kind, more, time) in lists {
        let durations = rec! {"durations" => [unset(), F::numeric(time)]};
        let given = rec! {
            "platform" => platform, "motion" => "pictures",
            "pictures" => ["#111111", "#222222"],
            "spec" => rec!{"type" => kind, "arguments" => with(&durations, more)},
        };
        let result = converted("card", &[given]);
        assert_eq!(result.at("animations"), &F::List(vec![]));
        assert_eq!(
            first_reason(&result),
            "The time of each picture is not known"
        );
    }
}

#[test]
fn a_function_has_no_fields_and_text_in_place_of_arguments_is_refused() {
    let behavior = |arguments: F| {
        let call = rec! {"type" => "UIGravityBehavior", "arguments" => arguments};
        let item = json(r#"{"center":{"x":20,"y":10},"size":{"width":10,"height":10}}"#);
        rec! {
            "platform" => "iOS", "motion" => "bodies", "items" => [item], "behaviors" => [call], "seconds" => 1.,
        }
    };
    let group = |arguments: F| {
        let child = json(
            r#"{"input":"opacity","values":{"from":0,"to":1},"spec":{"type":"CABasicAnimation"}}"#,
        );
        let spec = with(child.at("spec"), rec! {"arguments" => arguments});
        rec! {
            "platform" => "iOS", "motion" => "group",
            "spec" => json(r#"{"type":"CAAnimationGroup","arguments":{"duration":1}}"#),
            "animations" => [with(&child, rec!{"spec" => spec})],
        }
    };
    for make in [&behavior as &dyn Fn(F) -> F, &group] {
        let usual = converted("card", &[make(rec! {})]);
        assert_eq!(usual.at("unresolved"), &F::List(vec![]));
        assert_eq!(converted("card", &[make(handle(3.))]), usual);
        let result = converted("card", &[make(text("x"))]);
        assert_eq!(result.at("animations"), &F::List(vec![]));
        assert!(first_reason(&result).ends_with(": 0"), "{result:?}");
    }
    let window = rec! {
        "platform" => "Android", "motion" => "navigation", "windowAnimationStyle" => "App",
        "attribute" => "activityOpenEnterAnimation",
        "styles" => rec!{"App" => handle(3.)}, "window" => [360., 640.],
    };
    let result = converted("card", &[window]);
    assert_eq!(
        first_reason(&result),
        "The window animation style is a fact of the application: App"
    );
}

#[test]
fn bodies_without_a_behavior_stay_where_they_are() {
    let given = fact(facts!({
        "platform": "iOS", "motion": "bodies",
        "items": [{"center": {"x": 20, "y": 10}, "size": {"width": 10, "height": 10}}],
    }));
    let result = converted("card", &[given]);
    assert_eq!(result.at("unresolved"), &F::List(vec![]));
}

#[test]
fn text_is_no_set_of_symbol_options() {
    let symbol = |options: Option<F>| {
        converted(
            "card",
            &[rec! {
                "platform" => "iOS", "motion" => "symbol", "effect" => "bounce.down",
                "options" => options,
            }],
        )
    };
    assert_eq!(symbol(Some(text("0x10"))), symbol(None));
    let run = &symbol(None).at("animations").items()[0].clone();
    assert!(!run.at("timing").has("iterations"));
}

#[test]
fn an_undefined_picture_stays_undefined() {
    let given = rec! {
        "platform" => "macOS", "motion" => "pictures",
        "pictures" => [handle(0.), text("#222222")],
        "spec" => rec!{"type" => "NSImageView.animates", "arguments" => rec!{
            "durations" => [0.1, 0.2], "loopCount" => 2.,
        }},
    };
    let result = converted("card", &[given]);
    let frames = result.at("animations").items()[0].at("tracks").items()[0].at("keyframes");
    assert_eq!(frames.items()[0].at("value"), &handle(0.));
}

#[test]
fn a_part_of_a_bar_without_its_whole_box_has_no_flight() {
    let bar = |sides: serde_json::Value| {
        converted(
            "card",
            &[fact(facts!({
                "platform": "Flutter", "motion": "widget",
                "type": "CupertinoNavigationBar.transitionBetweenRoutes",
                "side": "above", "role": "backChevron", "bars": {
                    "below": {"width": 390, "large": false, "parts": {"background": {"box": [0, 0, 390, 44]}}},
                    "above": {"width": 390, "large": false, "parts": {
                        "background": {"box": [0, 0, 390, 44]}, "backChevron": {"box": sides},
                    }},
                },
            }))],
        )
    };
    let whole = bar(facts!([0, 13, 27, 17]));
    assert_eq!(whole.at("unresolved"), &F::List(vec![]), "{whole:?}");
    assert!(!whole.at("animations").items().is_empty());
    let part = bar(facts!([0, 13, 27]));
    assert_eq!(part.at("animations"), &F::List(vec![]));
    let reason = "The place of a part of the bar is not known: backChevron";
    assert_eq!(first_reason(&part), reason);
}

#[test]
fn the_arguments_of_a_scroll_come_before_its_missing_phase() {
    let given = fact(facts!({
        "platform": "iOS", "motion": "scroll", "input": "opacity",
        "configuration": {"type": "interactive", "arguments": "abc"},
        "size": 100, "viewport": 1, "values": {"topLeading": 0, "identity": 1, "bottomTrailing": 0},
    }));
    let result = converted("card", &[given]);
    assert!(
        first_reason(&result).starts_with("The motion rule does not read an argument: 0"),
        "{result:?}"
    );
}

#[test]
fn a_number_with_a_prefix_has_no_sign_after_it() {
    let read = |value: &str| value::coerced(Some(&text(value)));
    assert_eq!(read("0x10"), 16.);
    let list = |item: F| value::coerced(Some(&F::List(vec![item])));
    assert_eq!(list(handle(0.)), 0.);
    assert!(list(F::Bool(false)).is_nan());
    for bad in ["0x+1", "0b+1", "0o+7", "0x"] {
        assert!(read(bad).is_nan(), "{bad}");
    }
}

#[test]
fn an_unknown_part_of_a_fact_is_not_replaced_by_a_guess() {
    let reason = |given: F| {
        let result = converted("card", &[given]);
        assert_eq!(result.at("animations"), &F::List(vec![]), "{result:?}");
        first_reason(&result).to_owned()
    };
    let frames = |values: [F; 4]| {
        rec! {
            "platform" => "macOS", "motion" => "animate", "input" => "transform.translation.x",
            "spec" => rec!{"type" => "CAKeyframeAnimation", "arguments" => rec!{
                "duration" => 1., "values" => values, "calculationMode" => "paced",
            }},
        }
    };
    let number = F::numeric;
    let known = converted("card", &[frames([0., 1., 0., 3.].map(number))]);
    assert_eq!(known.at("unresolved"), &F::List(vec![]));
    let unknown = frames([number(0.), handle(0.), number(0.), number(3.)]);
    let distance = "The distance between keyframes is known for numbers and points only";
    assert_eq!(reason(unknown), distance);
    let endless = fact(facts!({
        "platform": "iOS", "motion": "animate", "input": "transform.translation.x",
        "spec": {"type": "KeyframeTrack", "arguments": {"initialValue": 0, "keyframes": [
            {"type": "LinearKeyframe", "arguments": {"to": 100, "duration": 1}},
            {"type": "CubicKeyframe", "arguments": {"to": 300, "duration": 0.5}},
        ]}},
    }));
    let endless = replaced(&endless, &F::numeric(1.), &F::numeric(f64::INFINITY));
    let time = "No duration is given and the platform's automatic one is not documented";
    assert_eq!(reason(endless), time);
    let mut timed = frames([0., 1., 0., 3.].map(number));
    let spec = timed.at("spec");
    let arguments = with(spec.at("arguments"), rec! {"keyTimes" => "both"});
    let spec = with(spec, rec! {"arguments" => arguments});
    timed.put("spec", spec);
    assert_eq!(reason(timed), "The keyframes are not known");
    let scroll = rec! {
        "platform" => "iOS", "motion" => "scroll", "input" => "opacity",
        "configuration" => rec!{
            "type" => "interactive", "arguments" => rec!{"threshold" => handle(3.)},
        },
        "size" => 100., "viewport" => 400.,
        "values" => json(r#"{"topLeading":0.25,"identity":1,"bottomTrailing":0.5}"#),
    };
    assert!(reason(scroll).starts_with("The threshold is not known"));
    let scale = |origin: serde_json::Value| {
        fact(facts!({
            "platform": "Compose", "motion": "transition",
            "transition": {"type": "scaleIn", "arguments": {
                "transformOrigin": origin,
                "animationSpec": {"type": "tween", "arguments": {
                    "durationMillis": 100, "easing": "LinearEasing",
                }},
            }},
        }))
    };
    for origin in [facts!([0, false]), facts!([]), facts!([0.5])] {
        assert_eq!(reason(scale(origin)), "The point is not known");
    }
    let shown = converted("card", &[scale(facts!([0, 1]))]);
    assert_eq!(shown.at("unresolved"), &F::List(vec![]));
    let arc = |mode: serde_json::Value| {
        fact(facts!({
            "platform": "Compose", "motion": "change", "box": "both",
            "spec": {"type": "ArcAnimationSpec", "arguments": {"mode": mode}},
        }))
    };
    assert_eq!(
        reason(arc(false.into())),
        "The way the box takes is not known"
    );
    let straight = converted("card", &[arc(serde_json::Value::Null)]);
    assert_eq!(straight.at("unresolved"), &F::List(vec![]));
    let zoom = fact(facts!({
        "platform": "iOS", "motion": "transition",
        "transition": {"type": "UIViewController.Transition.zoom", "arguments": {
            "alignmentRectProvider": false,
        }},
        "size": {"width": 400, "height": 800}, "background": "#0000ff",
        "source": {
            "node": "element", "background": "#00ff00", "x": 40, "y": 60, "width": 80, "height": 50,
        },
    }));
    let rectangle = "The rectangle that the element is aligned with is not known";
    assert_eq!(reason(zoom), rectangle);
    // A child of a set that does not say its kind is not one more set.
    let set = fact(facts!({
        "platform": "Android", "motion": "effect", "type": "set", "arguments": {"duration": 90},
        "children": [{"arguments": {"pivotX": "7dp"}}],
    }));
    assert_eq!(reason(set), "The effect is not known");
}

#[test]
fn a_child_of_a_set_has_what_it_does_not_say_from_the_set() {
    let set = fact(facts!({
        "platform": "Android", "motion": "effect", "type": "set", "trigger": {"kind": "load"},
        "size": {"width": 40, "height": 60}, "arguments": {"duration": 90},
        "children": [{"type": "alpha", "arguments": {"fromAlpha": 0, "toAlpha": 1}}],
    }));
    let result = converted("card", &[set]);
    assert_eq!(result.at("unresolved"), &F::List(vec![]));
    let run = &result.at("animations").items()[0];
    assert_eq!(run.at("trigger").string("kind"), Some("load"));
    assert_eq!(run.at("timing").at("durationMs").number(), Some(90.));
}

#[test]
fn a_scroll_to_a_place_without_a_timing_jumps() {
    let scroll = |more: F| {
        let given = fact(facts!({
            "platform": "iOS", "motion": "scrollTo", "type": "ScrollView", "axis": "vertical",
            "offset": 0, "viewport": 200, "content": 1000, "target": {"start": 500, "size": 50},
            "arguments": {},
        }));
        converted("card", &[with(&given, more)])
    };
    let jump = scroll(rec! {"spec" => F::Null});
    assert_eq!(jump, scroll(rec! {}));
    let timing = jump.at("animations").items()[0].at("timing");
    assert_eq!(timing.at("durationMs").number(), Some(0.));
}

/// `v` with `value` in place of what `path` leads to, or without it.
fn changed(v: &F, path: &[&str], value: Option<&F>) -> F {
    let [name, rest @ ..] = path else {
        return value.cloned().unwrap_or(F::Null);
    };
    let next = |inner: &F| changed(inner, rest, value);
    if let F::List(items) = v {
        let index: usize = name.parse().expect("a place in the list");
        let mut items = items.clone();
        items[index] = next(&items[index]);
        return F::List(items);
    }
    let mut v = v.clone();
    let inner = next(v.at(name));
    let kept = !rest.is_empty() || value.is_some();
    v.assign(name, kept.then_some(&inner));
    v
}

#[test]
fn a_value_of_the_wrong_type_never_ends_without_a_reason() {
    let view = || facts!({"box": [0, 0, 40, 60]});
    let window = |attribute: &str| {
        fact(facts!({
            "platform": "Android", "motion": "windowTransition", "attribute": attribute,
            "theme": "Theme.Material", "items": {(attribute): "side"}, "density": 2,
            "root": [0, 0, 40, 60], "window": [40, 60], "node": [0], "views": [view(), view()],
            "transitions": {"side": {"type": "slide", "arguments": {"slideEdge": "start"}}},
        }))
    };
    let scene = fact(facts!({
        "platform": "Android", "motion": "sceneTransition", "node": [0], "refreshRate": 60, "matched": "a",
        "root": [0, 0, 40, 60], "before": [{"id": "a", "box": [0, 0, 40, 60]}],
        "after": [{"id": "a", "box": [2, 0, 40, 60]}],
    }));
    let set = fact(facts!({
        "platform": "Android", "motion": "effect", "type": "set", "arguments": {"duration": 90},
        "children": [{"type": "alpha", "arguments": {"fromAlpha": 0, "toAlpha": 1}}],
    }));
    let widget = fact(facts!({
        "platform": "Flutter", "motion": "widget", "type": "AnimatedOpacity",
        "arguments": {"duration": 100}, "inputs": ["opacity"],
    }));
    let animator = facts!({
        "type": "set", "arguments": {}, "children": [{
            "type": "objectAnimator", "arguments": {
                "propertyName": "alpha", "valueFrom": 0, "valueTo": 1, "duration": 10,
            },
        }],
    });
    let vector = facts!({
        "platform": "Android", "motion": "animatedVector",
        "targets": [{"name": "v", "animation": animator}],
        "nodes": {"v": {"id": "v", "type": "vector"}},
    });
    let selector = fact(facts!({
        "platform": "Android", "motion": "animatedSelector", "fromId": "a", "toId": "b",
        "shown": {"from": "x", "to": "y", "transition": "z"},
        "transitions": [{"fromId": "a", "toId": "b", "drawable": vector}],
    }));
    let bodies = fact(facts!({
        "platform": "iOS", "motion": "bodies", "seconds": 0.1,
        "bounds": {"width": 400, "height": 800},
        "items": [
            {"center": {"x": 20, "y": 10}, "size": {"width": 10, "height": 10}},
            {"center": {"x": 90, "y": 10}, "size": {"width": 10, "height": 10}},
            {"members": [0, 1]},
        ],
        "behaviors": [{"type": "UICollisionBehavior", "items": [2], "arguments": {
            "boundaries": [{"from": {"x": 0, "y": 90}, "to": {"x": 100, "y": 90}}],
        }}],
        "changes": [{"at": 0.05, "removes": [0]}],
    }));
    let sequence = fact(facts!({
        "platform": "Flutter", "motion": "animate", "input": "opacity",
        "spec": {"type": "TweenSequence", "arguments": {"duration": 1000, "items": [
            {"tween": {"begin": 0.5, "end": 1}, "weight": 40}, {"tween": {"begin": 1}, "weight": 20},
        ]}},
    }));
    let piece = |node: &str, x: i32| facts!({"node": node, "x": x, "y": 0, "width": 100, "height": 60, "cornerRadius": 20});
    let glass = fact(facts!({
        "platform": "iOS", "motion": "transition",
        "transition": "GlassEffectTransition.matchedGeometry",
        "spec": {"type": "linear", "arguments": {"duration": 1}},
        "glass": {
            "node": "a", "before": [piece("a", 0)], "after": [piece("b", 200)], "spacing": 40,
            "content": [piece("c", 10)],
        },
    }));
    let wrong = [
        F::Bool(true),
        text("x"),
        F::numeric(1.),
        rec! {},
        handle(3.),
    ];
    let nothing = [F::Null, handle(0.)];
    let enter = window("windowEnterTransition");
    let reenter = window("windowReenterTransition");
    // Each place with whether a null there says that there is none.
    let lists: [(&F, &[&str], bool); 17] = [
        (&enter, &["views"], true),
        (&reenter, &["views"], true),
        (&enter, &["views", "1", "children"], true),
        (&scene, &["before"], true),
        (&scene, &["after"], true),
        (&scene, &["after", "0", "children"], true),
        (&set, &["children"], false),
        (&widget, &["inputs"], false),
        (&selector, &["transitions"], false),
        (
            &selector,
            &[
                "transitions",
                "0",
                "drawable",
                "targets",
                "0",
                "animation",
                "children",
            ],
            true,
        ),
        (&bodies, &["items", "2", "members"], true),
        (&bodies, &["behaviors", "0", "items"], true),
        (
            &bodies,
            &["behaviors", "0", "arguments", "boundaries"],
            false,
        ),
        (&bodies, &["changes"], true),
        (&bodies, &["changes", "0", "removes"], true),
        (&glass, &["glass", "before"], false),
        (&glass, &["glass", "content"], false),
    ];
    let refused = |given: &F, path: &[&str], value: &F| {
        let result = converted("card", &[changed(given, path, Some(value))]);
        assert!(
            !result.at("unresolved").items().is_empty(),
            "{path:?} {value:?}: {result:?}"
        );
        assert_eq!(
            result.at("animations"),
            &F::List(vec![]),
            "{path:?} {value:?}"
        );
    };
    for given in [
        &enter, &reenter, &scene, &set, &selector, &bodies, &sequence, &glass,
    ] {
        // The styles that the widget writes are those of the caller.
        let usual = converted("card", std::slice::from_ref(given));
        assert_eq!(usual.at("unresolved"), &F::List(vec![]), "{given:?}");
    }
    for (given, path, may_be_null) in lists {
        for value in wrong.iter().chain(nothing.iter().filter(|_| !may_be_null)) {
            refused(given, path, value);
        }
    }
    let items: [(&F, &[&str]); 9] = [
        (&enter, &["views", "1"]),
        (&reenter, &["views", "0"]),
        (&scene, &["before", "0"]),
        (&scene, &["after", "0"]),
        (&set, &["children", "0"]),
        (&selector, &["transitions", "0"]),
        (&glass, &["glass", "before", "0"]),
        (&glass, &["glass", "after", "0"]),
        (&glass, &["glass", "content", "0"]),
    ];
    for (given, path) in items {
        for value in &nothing {
            refused(given, path, value);
        }
    }
    let tween: &[&str] = &["spec", "arguments", "items", "1", "tween"];
    for value in wrong[..3].iter().chain(&wrong[4..]).chain(&nothing) {
        refused(&sequence, tween, value);
    }
    let without = converted("card", &[changed(&sequence, tween, None)]);
    assert_eq!(first_reason(&without), "A motion value is not known: tween");
}

#[test]
fn a_null_in_place_of_a_whole_call_says_that_it_gives_nothing() {
    let cases = [
        (
            facts!({
                "platform": "Compose", "motion": "shared", "type": "sharedElement", "matched": "other",
            }),
            "arguments",
        ),
        (
            facts!({"platform": "iOS", "motion": "symbol", "effect": "bounce.down"}),
            "options",
        ),
        (
            facts!({
                "platform": "iOS", "motion": "animate", "input": "opacity",
                "spec": {"type": "CABasicAnimation", "arguments": {"duration": 1}},
            }),
            "values",
        ),
        (
            facts!({
                "platform": "iOS", "motion": "change", "box": "both",
                "spec": {"type": "UIView.animate", "arguments": {"withDuration": 1}},
            }),
            "inputs",
        ),
    ];
    for (given, name) in cases {
        let given = fact(given);
        let usual = converted("card", std::slice::from_ref(&given));
        let nothing = changed(&given, &[name], Some(&F::Null));
        assert_eq!(converted("card", &[nothing]), usual, "{name}");
    }
}

#[test]
fn an_element_too_small_for_the_corners_of_the_screen_says_so() {
    let sheet = |height: f64| {
        let given = fact(facts!({
            "platform": "Flutter", "motion": "widget",
            "type": "CupertinoSheetRoute.delegatedTransition",
            "arguments": {"topViewPadding": 0, "brightness": "Brightness.light"},
        }));
        let size = rec! {"size" => rec!{"width" => 390., "height" => height}};
        converted("card", &[with(&given, size)])
    };
    assert_eq!(sheet(844.).at("unresolved"), &F::List(vec![]));
    let small = "The element is too small for the corners of the screen";
    assert_eq!(first_reason(&sheet(1.)), small);
}

#[test]
fn an_empty_name_or_a_false_animation_is_not_an_empty_result() {
    let glyph = facts!({
        "text": "A", "x": 0, "y": 0, "width": 40, "height": 47,
        "ink": {"x": 0, "y": 3, "width": 40, "height": 40},
    });
    let cases = [
        (
            facts!({
                "platform": "iOS", "motion": "change", "inputs": "",
                "spec": {"type": "UIView.animate", "arguments": {"withDuration": 1}},
            }),
            "The input writes no style value",
        ),
        (
            facts!({
                "platform": "iOS", "motion": "transition", "spec": false,
                "transition": {"type": "ContentTransition.interpolate"},
                "glyphs": {"before": [glyph.clone()], "after": [glyph]},
            }),
            "The animation is not known",
        ),
    ];
    for (given, why) in cases {
        let result = converted("card", &[fact(given)]);
        assert_eq!(result.at("animations"), &F::List(vec![]));
        let reason = result.at("unresolved").items()[0].string("reason");
        assert_eq!(reason, Some(why));
    }
}

/// The one reason for `given`, which must have no animation.
fn only_reason(given: &F) -> String {
    let result = converted("card", std::slice::from_ref(given));
    assert_eq!(result.at("animations"), &F::List(vec![]), "{given:?}");
    let reason = result.at("unresolved").items()[0].string("reason");
    reason.unwrap_or_default().to_owned()
}

#[test]
fn a_time_that_is_no_number_is_not_added_to_another() {
    let wrong = [
        json("[]"),
        json("[1]"),
        json("[null]"),
        json("{}"),
        json(r#""5""#),
        json(r#""x""#),
        handle(4.),
    ];
    let set = |outer: &F, inner: &F| {
        let leaf = json(r#"{"type":"alpha","arguments":{"fromAlpha":0,"toAlpha":1}}"#);
        let within = rec! {
            "type" => "set",
            "arguments" => rec!{"startOffset" => inner},
            "children" => [leaf],
        };
        let whole = facts!({"platform": "Android", "motion": "effect", "type": "set"});
        let more = rec! {
            "arguments" => rec!{"duration" => 90., "startOffset" => outer},
            "children" => [within],
        };
        with(&fact(whole), more)
    };
    let window = |waits: &F| {
        let given = fact(facts!({
            "platform": "Android", "motion": "windowTransition", "theme": "Theme.Material",
            "attribute": "windowEnterTransition",
            "items": {"windowEnterTransition": "side", "windowAllowEnterTransitionOverlap": false},
            "density": 2, "root": [0, 0, 40, 60], "window": [40, 60], "node": [0],
            "views": [{"box": [0, 0, 40, 60]}, {"box": [0, 0, 40, 60]}],
            "transitions": {"side": {"type": "slide", "arguments": {"slideEdge": "start"}}},
        }));
        with(&given, rec! {"waitsMs" => waits})
    };
    let started = |after: &F| {
        let given = fact(facts!({
            "platform": "Compose", "motion": "started", "input": "translationX", "unit": "px",
            "call": "DrawerState.snapTo", "values": {"from": -400, "to": 0},
        }));
        with(&given, rec! {"startsAfterMs" => after})
    };
    let pictures = |time: &F| {
        let given = fact(facts!({
            "platform": "Android", "motion": "pictures", "pictures": ["#111111", "#222222"],
        }));
        let arguments = rec! {"durations" => [time.clone(), F::numeric(100.)]};
        with(
            &given,
            rec! {"spec" => rec!{"type" => "animation-list", "arguments" => arguments}},
        )
    };
    let sparkle = |seed: &F| {
        let given = fact(facts!({
            "platform": "Flutter", "motion": "widget", "type": "InkSparkle",
            "press": {"at": [-18, -6]},
        }));
        let arguments = rec! {
            "color" => "#3366cc99", "containedInkWell" => true, "turbulenceSeed" => seed,
        };
        with(&given, rec! {"arguments" => arguments})
    };
    let ripple = |radius: &F| {
        let given = fact(facts!({
            "platform": "Flutter", "motion": "widget", "type": "InkRipple",
            "press": {"at": [-30, 0], "held": true},
        }));
        let arguments = rec! {
            "color" => "#0000ff", "containedInkWell" => true, "radius" => radius,
        };
        with(&given, rec! {"arguments" => arguments})
    };
    let push = |side: &F| {
        let given = fact(facts!({
            "platform": "iOS", "motion": "bodies", "seconds": 1,
            "items": [{"center": {"x": 20, "y": 10}, "size": {"width": 10, "height": 10}}],
        }));
        let arguments = rec! {
            "mode" => "continuous",
            "pushDirection" => json(r#"{"dx":1,"dy":0}"#),
            "targetOffsetFromCenter" => rec!{"vertical" => side},
        };
        let behavior = rec! {"type" => "UIPushBehavior", "arguments" => arguments};
        with(&given, rec! {"behaviors" => [behavior]})
    };
    let [ten, none] = [10., 0.].map(F::numeric);
    for usual in [
        set(&ten, &ten),
        window(&ten),
        started(&ten),
        pictures(&ten),
        sparkle(&ten),
        ripple(&ten),
        push(&ten),
    ] {
        let result = converted("card", std::slice::from_ref(&usual));
        assert_eq!(result.at("unresolved"), &F::List(vec![]), "{usual:?}");
    }
    for value in &wrong {
        let not_known = |name: &str| format!("A motion value is not known: {name}");
        let offset = not_known("startOffset");
        for given in [
            set(value, &none),
            set(value, &ten),
            set(&ten, value),
            window(value),
        ] {
            assert_eq!(only_reason(&given), offset, "{given:?}");
        }
        assert_eq!(only_reason(&started(value)), not_known("startsAfterMs"));
        assert_eq!(
            only_reason(&pictures(value)),
            "The time of each picture is not known"
        );
        assert_eq!(only_reason(&sparkle(value)), not_known("turbulenceSeed"));
        assert_eq!(only_reason(&ripple(value)), not_known("radius"));
        assert_eq!(only_reason(&push(value)), not_known("vertical"));
    }
}

#[test]
fn an_order_or_an_offset_that_is_not_known_says_so() {
    let order = fact(facts!({
        "platform": "Compose", "motion": "widget", "type": "renderInSharedTransitionScopeOverlay",
    }));
    let order = with(
        &order,
        rec! {"arguments" => rec!{"zIndexInOverlay" => handle(4.)}},
    );
    assert_eq!(
        only_reason(&order),
        "A motion value is not known: zIndexInOverlay"
    );
    let symbol = fact(facts!({
        "platform": "iOS", "motion": "symbol", "effect": "bounce.down", "options": {"delay": "x"},
    }));
    assert!(only_reason(&symbol).ends_with(": delay"));
    let push = |arguments: serde_json::Value| {
        fact(facts!({
            "platform": "iOS", "motion": "bodies", "seconds": 1,
            "items": [{"center": {"x": 20, "y": 10}, "size": {"width": 10, "height": 10}}],
            "behaviors": [{"type": "UIPushBehavior", "arguments": arguments}],
        }))
    };
    let usual = push(facts!({"mode": "continuous", "pushDirection": {"dx": 1, "dy": 0}}));
    let result = converted("card", &[usual]);
    assert_eq!(result.at("unresolved"), &F::List(vec![]));
    let unknown = push(facts!({
        "mode": "continuous", "pushDirection": {"dx": 1, "dy": 0}, "targetOffsetFromCenter": null,
    }));
    assert_eq!(
        only_reason(&unknown),
        "A motion value is not known: targetOffsetFromCenter"
    );
}

#[test]
fn a_function_is_no_end_of_a_change() {
    let change = |from: F| {
        let given = fact(facts!({
            "platform": "iOS", "motion": "animate", "input": "opacity",
            "spec": {"type": "CABasicAnimation", "arguments": {"duration": 1}},
        }));
        let values = rec! {"from" => from, "to" => 1.};
        with(&given, rec! {"values" => values})
    };
    let usual = converted("card", &[change(F::numeric(0.))]);
    assert_eq!(usual.at("unresolved"), &F::List(vec![]));
    let reason = only_reason(&change(handle(4.)));
    assert_eq!(reason, "A motion value is not known: opacity");
}

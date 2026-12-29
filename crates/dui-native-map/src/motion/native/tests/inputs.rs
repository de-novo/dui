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

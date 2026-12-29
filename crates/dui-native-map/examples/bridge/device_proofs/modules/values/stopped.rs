//! The values of Flutter's animation objects at the moment on show.
use super::*;

fn made(kind: &str, args: V) -> V {
    json!({"type":format!("animation.{kind}"),"arguments":args})
}
fn at(value: impl Into<V>) -> V {
    made("AlwaysStoppedAnimation", arg(value.into()))
}
fn rules() -> V {
    call_as("rules", "content.changeRules", json!(["flutter"]))
}
fn value_of(animation: V) -> V {
    call(
        "stopped-animations.stoppedValue",
        json!([reference("rules.animations"), animation]),
    )
}
/// Read every animation in one process.
fn values(animations: Vec<V>) -> Vec<V> {
    let mut steps = vec![rules()];
    steps.extend(animations.into_iter().map(value_of));
    run(steps).split_off(1)
}
fn check(cases: Vec<(V, f64)>) {
    let rows = values(
        cases
            .iter()
            .map(|(animation, _)| animation.clone())
            .collect(),
    );
    for ((animation, expected), row) in cases.iter().zip(&rows) {
        assert_eq!(value(row).as_f64(), Some(*expected), "{animation}");
    }
}

#[test]
fn an_animation_is_the_value_that_it_has_at_the_moment_on_show() {
    let mut cases: Vec<_> = [
        "Animation",
        "AnimationController",
        "AlwaysStoppedAnimation",
        "ProxyAnimation",
        "CurvedAnimation",
    ]
    .iter()
    .map(|name| (made(name, json!({"value":0.4})), 0.4))
    .collect();
    cases.extend([
        (json!("animation.kAlwaysCompleteAnimation"), 1.),
        (json!("kAlwaysDismissedAnimation"), 0.),
        (made("ReverseAnimation", json!({"parent":at(0.3)})), 0.7),
        (made("ProxyAnimation", json!({"parent":at(0.3)})), 0.3),
    ]);
    check(cases);
}

#[test]
fn an_animation_of_two_others_takes_what_its_class_says() {
    let (first, next) = (at(0.2), at(0.6));
    check(vec![
        (
            made("AnimationMean", json!({"left":first,"right":next})),
            0.4,
        ),
        (
            made("AnimationMax", json!({"first":first,"next":next})),
            0.6,
        ),
        (
            made("AnimationMin", json!({"first":first,"next":next})),
            0.2,
        ),
        (
            made(
                "TrainHoppingAnimation",
                json!({"currentTrain":first,"nextTrain":next}),
            ),
            0.2,
        ),
        (
            made("TrainHoppingAnimation", json!({"currentTrain":next})),
            0.6,
        ),
    ]);
}

#[test]
fn a_curve_bends_the_value_of_its_parent_and_another_one_on_the_way_back() {
    let bent = |share: V, more: V| {
        let given = json!({"parent":at(share),"curve":"Curves.easeIn"});
        made("CurvedAnimation", merged(given, more))
    };
    let half = || json!(0.5);
    let back = json!({"reverseCurve":"Curves.linear"});
    let interval = made("Interval", json!({"begin":0.5,"end":1}));
    let rows = values(vec![
        bent(half(), json!({})),
        bent(json!(0), json!({})),
        bent(json!(1), json!({})),
        bent(half(), back.clone()),
        bent(
            half(),
            merged(back, json!({"status":"AnimationStatus.reverse"})),
        ),
        made(
            "CurvedAnimation",
            json!({"parent":at(0.75),"curve":interval}),
        ),
        bent(half(), json!({"curve":"Curves.none"})),
    ]);
    let middle = value(&rows[0]).as_f64().expect("a number");
    assert!((middle - 0.315357).abs() < 1e-5, "{middle}");
    assert_eq!(value(&rows[1]), &json!(0));
    assert_eq!(value(&rows[2]), &json!(1));
    assert_eq!(value(&rows[3]), value(&rows[0]));
    assert_eq!(value(&rows[4]), &json!(0.5));
    assert_eq!(value(&rows[5]), &json!(0.5));
    assert!(message(&rows[6]).to_lowercase().contains("curve"));
}

#[test]
fn a_tween_with_an_animation_lies_between_its_ends_and_one_alone_is_no_value() {
    let rows = run(vec![
        rules(),
        value_of(made(
            "Tween",
            json!({"begin":10,"end":20,"parent":at(0.25)}),
        )),
        call(
            "stopped-animations.isAnimation",
            json!([
                reference("rules.animations"),
                made("Tween", json!({"begin":10,"end":20}))
            ]),
        ),
    ]);
    assert_eq!(value(&rows[1]), &json!(12.5));
    assert_eq!(value(&rows[2]), &json!(false));
}

#[test]
fn a_widget_and_a_style_read_the_value_and_say_when_it_is_not_known() {
    let icon = |progress: V| {
        let given = json!({"icon":"AnimatedIcons.menu_close","progress":progress});
        call(
            "proof-host.convertWidget",
            json!(["flutter",{"type":"material.AnimatedIcon","arguments":given}]),
        )
    };
    let faded = |args: V| {
        let parent = json!({"api":"animation.AnimationController","args":args});
        let animation = json!({"api":"animation.ReverseAnimation","args":{"parent":parent}});
        call(
            "context-proof.convertCase",
            json!([{"platform":"Flutter","around":[],
                "facts":[["widgets.FadeTransition.opacity",animation]]}]),
        )
    };
    let rows = run(vec![
        icon(at(1)),
        icon(json!(1)),
        icon(made("AnimationController", json!({}))),
        faded(json!({"value":0.4})),
        faded(json!({})),
    ]);
    assert_eq!(value(&rows[0]), value(&rows[1]));
    assert!(absent(value(&rows[0]), "open"));
    let open = value(&rows[2]);
    assert!(!absent(open, "open") && !open["open"].is_null(), "{open}");
    assert_ne!(open["open"], json!(""));
    let style = list(&value(&rows[3])[0]["style"]);
    let opacity = style
        .iter()
        .rfind(|pair| pair[0] == "opacity")
        .expect("an opacity");
    assert_eq!(opacity[1]["value"], 0.6);
    let reason = said(&value(&rows[4])[0]["open"][0]);
    assert!(
        reason.contains("AnimationController has at the moment on show"),
        "{reason}"
    );
}

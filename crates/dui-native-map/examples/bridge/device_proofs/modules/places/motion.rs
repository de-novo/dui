//! Scroll motions, view timelines and overscroll through the motion converter.
use super::*;

fn from() -> V {
    json!({"syntax":"call","text":"sample",
        "location":{"file":"List.swift","line":1,"column":1,"start":0,"end":6}})
}
fn convert(facts: Vec<V>) -> V {
    let facts: Vec<_> = facts
        .into_iter()
        .map(|fact| with(&json!({"platform":"iOS","from":from()}), fact))
        .collect();
    call(
        "platforms/convert-motion.convertMotion",
        json!([facts,{"target":"card"}]),
    )
}
fn moved(more: V) -> V {
    with(
        &json!({"motion":"scrollTo","axis":"horizontal","offset":40,"viewport":80,"content":240,
            "target":{"start":120,"size":20}}),
        more,
    )
}

#[test]
fn the_scroll_caller_keeps_track_ownership_and_reports_missing_facts_independently() {
    let solve = |args: V| call_as("runs", "motion-solvers.scrollToMotion", args);
    let rows = run(vec![
        convert(vec![
            moved(json!({})),
            moved(json!({"content":undefined()})),
            moved(json!({"arguments":{"scrollTargetAnchor":{"arguments":{"x":0.25}}}})),
            moved(json!({"target":{"size":10}})),
            moved(json!({"target":undefined()})),
        ]),
        hold("trigger", json!({"kind":"gesture"})),
        hold("timing", json!({"durationMs":120})),
        solve(json!([
            moved(json!({"trigger":reference("trigger")})),
            reference("timing")
        ])),
        same(reference("runs.0.trigger"), reference("trigger")),
        same(reference("runs.0.timing"), reference("timing")),
        solve(json!([moved(json!({"axis":"wrong"}))])),
        solve(json!([moved(
            json!({"arguments":{"scrollTargetAnchor":{"y":1}}})
        )])),
    ]);
    let result = value(&rows[0]);
    let shifts: Vec<_> = list(&result["animations"])
        .iter()
        .map(|run| {
            &run["tracks"][0]["keyframes"][1]["value"]["operations"][0]["translate"]["x"]["value"]
        })
        .collect();
    assert_eq!(shifts, [-20, -65, 0]);
    let gap = with(
        &from(),
        json!({"reason":"The place and size of what scrolls are not known"}),
    );
    assert_eq!(result["unresolved"], json!([gap, gap]));
    assert_eq!(rows[4..6], [json!(true), json!(true)]);
    assert!(message(&rows[6]).contains("not known: axis"));
    assert!(message(&rows[7]).contains("point is not known"));
}

#[test]
fn the_view_timeline_preserves_repeated_phase_identity_and_explicit_omissions() {
    let transition = |name: &str, args: V| {
        call_as(
            name,
            "motion-solvers.scrolled",
            json!([{"platform":"iOS","values":reference("values"),
                "configuration":{"type":"interactive","arguments":args},"size":100,"viewport":300}]),
        )
    };
    let rows = run(vec![
        hold(
            "child",
            json!({"type":"document","read":returns("read",json!(42))}),
        ),
        hold(
            "values",
            json!({"identity":reference("child"),"topLeading":{"$symbol":"top"},
                "bottomTrailing":{"$symbol":"bottom"}}),
        ),
        transition(
            "entry",
            json!({"threshold":{"type":"inset","arguments":{"self":"hidden","by":30}},
                "timingCurve":"linear"}),
        ),
        same(reference("entry.frames.1.value"), reference("child")),
        same(reference("entry.frames.2.value"), reference("child")),
        transition("plain", json!({})),
        transition("hidden", json!({"threshold":"hidden","timingCurve":"bad"})),
        same(
            reference("hidden.frames.0.value"),
            reference("values.bottomTrailing"),
        ),
        same(
            reference("hidden.frames.1.value"),
            reference("values.bottomTrailing"),
        ),
        transition("bad", json!({"threshold":undefined()})),
        transition(
            "bad",
            json!({"threshold":{"type":"visible","arguments":{"amount":undefined()}}}),
        ),
        transition(
            "bad",
            json!({"threshold":{"type":"inset","arguments":{"self":"hidden"}}}),
        ),
        transition("bad", json!({"timingCurve":undefined()})),
    ]);
    let frames = list(&value(&rows[2])["frames"]);
    let offsets: Vec<_> = frames.iter().map(|frame| &frame["offset"]).collect();
    assert_eq!(json!(offsets), json!([0, 0.075, 0.925, 1]));
    assert!(frames.iter().all(|frame| frame.get("easing").is_none()));
    assert_eq!(rows[3..5], [json!(true), json!(true)]);
    assert_eq!(value(&rows[5])["frames"][1]["offset"], 0.25);
    assert_eq!(list(&value(&rows[6])["frames"]).len(), 2);
    assert_eq!(rows[7..9], [json!(true), json!(true)]);
    assert!(message(&rows[9]).contains("threshold is not known"));
    assert!(message(&rows[10]).contains("threshold is not known"));
    assert!(message(&rows[11]).contains("inset"));
    assert!(message(&rows[12]).contains("curve is not known"));
}

#[test]
fn a_nested_visual_suppression_wins_before_missing_impact_and_api_diagnostics() {
    let overscroll = |inner: V| {
        convert(vec![json!({
            "platform":"Compose","motion":"widget","type":"overscroll",
            "arguments":{"overscrollEffect":{
                "type":"withoutEventHandling","arguments":{"overscrollEffect":inner}}}
        })])
    };
    let rows = run(vec![
        overscroll(json!({"type":"withoutVisualEffect"})),
        overscroll(json!(null)),
        overscroll(undefined()),
        overscroll(json!({"type":"unrecognized"})),
    ]);
    let reason = |at: usize| {
        value(&rows[at])["unresolved"][0]["reason"]
            .as_str()
            .expect("reason")
    };
    assert_eq!(value(&rows[0])["unresolved"], json!([]));
    assert_eq!(value(&rows[1])["animations"], json!([]));
    assert!(reason(2).contains("which one runs"));
    assert!(reason(3).contains("application builds"));
}

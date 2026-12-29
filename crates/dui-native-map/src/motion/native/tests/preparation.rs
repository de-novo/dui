//! Tracks, groups and repeats before they become animations.
use super::layers::{grouped, piled_up};
use super::solved::point_of;
use super::tracks::part_track;
use super::*;
use serde_json::json as facts;

fn part_value(rule: F, value: F) -> Read<F> {
    let frames = [rec! {"offset" => 0., "value" => value}];
    let track = part_track("Android", &rule, &frames, None)?;
    Ok(track.at("keyframes").items()[0].at("value").clone())
}

#[test]
fn a_track_keeps_its_easings_and_a_missing_value_is_not_zero() {
    let easing = rec! {"kind" => "linear", "callback" => handle(6.)};
    let frames = [
        rec! {"offset" => 0., "easing" => &easing},
        rec! {"offset" => 0.2, "value" => 0.},
        rec! {"offset" => 1., "previous" => true},
    ];
    let track = part_track("Compose", &rec! {"part" => "scale"}, &frames, None).expect("track");
    let frames = track.at("keyframes").items();
    assert_eq!(frames[0].at("easing"), &easing);
    assert!(!frames[0].has("value"));
    let zero = json(r#"{"scale":{"x":0,"y":0}}"#);
    assert!(agrees(
        &frames[2].at("value").at("operations").items()[0],
        &zero,
        0.
    ));
    assert_eq!(point_of(Some(&json("[0.25,0.8]")), true), Ok([0.25, 0.8]));
    let color = json("[255,0,25,40]");
    assert_eq!(parts::color_of(Some(&color)), Ok(color.clone()));
}

#[test]
fn a_repeated_group_reuses_its_values_and_holds_the_last_one() {
    let value = rec! {"text" => "門", "read" => handle(2.)};
    let group = rec! {"durationMs" => 400.};
    let timing = json(r#"{"durationMs":100,"iterations":2,"fill":"forwards"}"#);
    let frames = [
        rec! {"offset" => 0.},
        rec! {"offset" => 1., "value" => &value},
    ];
    let (timing, frames) = grouped(&timing, &frames, &group).expect("group");
    assert_eq!(timing, group);
    assert_eq!(frames.last().expect("last").at("value"), &value);
    assert_eq!(offsets(&F::List(frames)), [0., 0.25, 0.25, 0.5, 0.5, 1.]);
}

#[test]
fn one_bad_transform_between_two_stays_on_its_own_source() {
    let make = |to: serde_json::Value, line: i32| {
        fact(facts!({
            "platform": "Android", "motion": "animate", "input": "translationX", "unit": "px",
            "values": {"from": 0, "to": to},
            "spec": {"type": "objectAnimator", "arguments": {"duration": 200}},
            "from": {"syntax": "call", "text": "α", "location": {
                "file": "動き.kt", "line": line, "column": 1, "start": 1, "end": 3,
            }},
        }))
    };
    let bad = make("missing".into(), 4);
    let result = converted("card", &[make(0.into(), 3), bad.clone(), make(1.into(), 5)]);
    let runs = result.at("animations").items();
    let seen: Vec<_> = runs
        .iter()
        .map(|run| (run.string("id"), run.at("location").at("line").number()))
        .collect();
    assert_eq!(
        seen,
        [
            (Some("card/motion-1"), Some(3.)),
            (Some("card/motion-2"), Some(5.))
        ]
    );
    let reason = rec! {"reason" => "A motion value is not known: distance"};
    assert_eq!(
        result.at("unresolved"),
        &F::List(vec![with(bad.at("from"), reason)])
    );
    assert!(part_value(rec! {"part" => "rotate"}, rec! {}).is_err());
}

#[test]
fn bad_clocks_and_overflowing_values_fail_before_the_group_expands() {
    let frames = [
        rec! {"offset" => 0., "value" => 0.},
        rec! {"offset" => 1., "value" => 3.},
    ];
    let timing = rec! {"durationMs" => 1., "iterations" => 1e12};
    refused(piled_up(&timing, &frames), "too many samples");
    refused(
        grouped(&timing, &frames, &rec! {"durationMs" => 1e12}),
        "too many samples",
    );
    let turns = rec! {"part" => "rotate", "turns" => true};
    assert!(part_value(turns, F::numeric(f64::MAX)).is_err());
    let endless = rec! {"fraction" => f64::INFINITY};
    assert!(part_value(rec! {"part" => "translate"}, endless).is_err());
}

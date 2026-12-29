//! Springs, flings and paths at their limits.
use super::outlines::{frames_along, path_of, smooth_frames};
use super::solved::{resting_after, spring_at, thinned};
use super::table::rule_of;
use super::timing::{curve_of, spring_of, timing_of};
use super::*;
use crate::motion::solvers::Solver;
use serde_json::json as facts;

fn spring(mass: f64, stiffness: f64, damping: f64) -> F {
    rec! {"mass" => mass, "stiffness" => stiffness, "damping" => damping}
}
fn rest(spring: F, distance: f64, threshold: f64) -> Read<F> {
    let input = rec! {
        "spring" => spring, "distance" => distance, "speed" => 0., "threshold" => threshold,
    };
    with_cx(|c| c.math.solve(Solver::Reach, input))
}

#[test]
fn a_spring_gap_stays_on_its_source_between_two_animations() {
    let given = |stiffness: i32, line: i32| {
        fact(facts!({
            "platform": "Compose", "motion": "animate", "input": "alpha",
            "values": {"from": 0, "to": 1},
            "spec": {"type": "spring", "arguments": {"stiffness": stiffness}},
            "from": {"syntax": "modifier", "text": "α", "location": {
                "file": "場所.kt", "line": line, "column": 1, "start": 0, "end": 3,
            }},
        }))
    };
    let bad = given(-1, 6);
    let result = converted("box", &[given(20, 2), bad.clone(), given(40, 7)]);
    let runs = result.at("animations").items().iter();
    let lines: Vec<_> = runs
        .map(|run| run.at("location").at("line").number())
        .collect();
    assert_eq!(lines, [Some(2.), Some(7.)]);
    let reason = rec! {"reason" => "The spring has no stiffness or no duration"};
    assert_eq!(
        result.at("unresolved"),
        &F::List(vec![with(bad.at("from"), reason)])
    );
}

#[test]
fn a_spring_starts_at_the_seen_state_and_keeps_the_critical_solution() {
    with_cx(|c| {
        for damping in [6., 20., 30.] {
            let spring = spring(1., 100., damping);
            assert_eq!(spring_at(c, &spring, -1., 2., 0.), Ok([-1., 2.]));
        }
        let [place, _] = spring_at(c, &spring(1., 100., 20.), -1., 2., 0.5).expect("critical");
        assert!((place - -5. * f64::exp(-5.)).abs() < 1e-15);
    });
    assert!(rest(rec! {"damping" => 0.}, 1., 0.1).is_err());
}

#[test]
fn frames_rows_and_the_easing_of_a_fling_stay_those_of_the_source() {
    let own = handle(1.);
    let first = rec! {"offset" => 0., "value" => 1., "callback" => &own};
    let second = rec! {"offset" => 1., "value" => 3.};
    let frames = with_cx(|c| smooth_frames(c, &[first, second.clone()], None)).expect("smooth");
    assert_eq!(frames[0].at("callback"), &own);
    assert_eq!(frames[1], second);
    let rows = [vec![0., 2.], vec![0.5, 3.], vec![1., 4.]];
    assert_eq!(with_cx(|c| thinned(c, &rows, 0.)), Ok(vec![0, 2]));
    // A fling that moves takes the curve that the platform names.
    let name = "splineBasedDecay";
    let known = rule_of("Compose", "timings", name).expect("table");
    assert!(known.is_some(), "{name}");
    let call = rec! {"type" => name, "arguments" => rec!{"initialVelocity" => -120.}};
    let run = with_cx(|c| timing_of(c, "Compose", Some(&call))).expect("fling");
    let known = known.expect("rule");
    let curve = curve_of("Compose", known.field("easing")).expect("curve");
    assert_eq!(run.at("timing").at("easing"), &curve);
}

#[test]
fn the_parser_gives_the_geometry_and_its_own_failures() {
    let read = |segments: fn(&str) -> Segments| {
        let host = Styles::default();
        let cx = Cx {
            segments,
            ..around(&host)
        };
        path_of(&cx, "Android", Some(&text("patternPathMotion")))
    };
    let pattern = read(|data| {
        assert_eq!(data, "M0 0L1 0");
        Segments::Known(json(
            r#"[{"kind":"move","x":4,"y":8},{"kind":"quad","x1":2,"y1":10,"x":4,"y":12}]"#,
        ))
    });
    let pattern = pattern.expect("pattern").expect("a curve");
    let segments = pattern.at("curve").at("segments").items();
    let end = numbers(&segments[0]);
    assert_eq!(end[end.len() - 2..], [1., 0.]);
    let missing = read(|_| Segments::Unknown("source path unavailable".to_owned()));
    refused(missing, "source path unavailable");
    let closed = read(|_| {
        Segments::Known(json(
            r#"[{"kind":"move","x":0,"y":0},{"kind":"line","x":0,"y":0}]"#,
        ))
    });
    refused(closed, "must not end");
}

#[test]
fn numbers_without_an_end_fail_before_a_way_is_made() {
    let usual = || spring(1., 100., 20.);
    for threshold in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(rest(usual(), 1., threshold).is_err());
    }
    let settle = |input: F| with_cx(|c| c.math.solve(Solver::Settle, input));
    assert!(settle(rec! {"seconds" => 0., "ratio" => 1.}).is_err());
    assert!(settle(rec! {"seconds" => 0.5, "ratio" => 1., "rest" => -1.}).is_err());
    assert!(with_cx(|c| spring_at(c, &usual(), 0., 1., f64::NAN)).is_err());
    let far = F::List(vec![
        rec! {"kind" => "move", "x" => 0., "y" => 0.},
        rec! {"kind" => "line", "x" => 1e308, "y" => f64::INFINITY},
    ]);
    assert!(with_cx(|c| frames_along(c, &far)).is_err());
}

#[test]
fn a_spring_without_stiffness_says_so_before_its_damping() {
    let rule = rec! {"stiffness" => "k", "ratio" => "ratio"};
    let read = |k: f64| with_cx(|c| spring_of(c, "Compose", &rule, &rec! {"k" => k}, 1.));
    refused(read(0.), "The spring has no stiffness or no duration");
    assert!(read(f64::INFINITY).is_err());
}

#[test]
fn a_still_spring_is_at_rest_and_both_decays_stay_finite() {
    let usual = spring(1., 100., 6.);
    with_cx(|c| {
        for distance in [0., 1e-10, -1e-10] {
            assert_eq!(resting_after(c, &usual, distance, 0.), Ok(0.));
        }
        assert!(resting_after(c, &usual, f64::NAN, 0.).is_err());
        assert!(resting_after(c, &with(&usual, rec! {"mass" => 0.}), 0., 0.).is_err());
        let slow = spring(0.01, 300., 5.715767664977294);
        let [place, speed] = spring_at(c, &slow, 3., 7., 5.).expect("late");
        assert_eq!(format!("{place:.10e}"), "3.7333651776e-127");
        assert_eq!(format!("{speed:.10e}"), "-2.1827875448e-125");
    });
}

#[test]
fn a_track_goes_on_after_a_still_a_tiny_or_a_long_spring() {
    let cases = [
        (0., spring(1., 100., 6.), None),
        (1e-10, spring(1., 100., 6.), None),
        (1., spring(0.01, 300., 5.715767664977294), Some(5.)),
    ];
    for (to, spring, duration) in cases {
        let spring = rec! {"type" => "Spring", "arguments" => spring};
        let first = rec! {"to" => to, "spring" => spring, "duration" => duration};
        // An argument that is unset on purpose, as the source has it.
        let unset = duration.is_none().then(|| vec!["duration"]);
        let first = rec! {"type" => "SpringKeyframe", "arguments" => first, "unset" => unset};
        let second = json(r#"{"type":"CubicKeyframe","arguments":{"to":3,"duration":0.5}}"#);
        let args = rec! {"initialValue" => 0., "keyframes" => [first, second]};
        let given = rec! {
            "platform" => "iOS", "motion" => "animate", "input" => "transform.translation.x",
            "spec" => rec!{"type" => "KeyframeTrack", "arguments" => args},
        };
        let result = converted("card", &[given]);
        assert_eq!(result.at("unresolved"), &F::List(vec![]));
        let run = &result.at("animations").items()[0];
        let length = run.at("timing").at("durationMs").number();
        assert_eq!(length, Some(if duration.is_some() { 5500. } else { 500. }));
        let frames = run.at("tracks").items()[0].at("keyframes");
        let places: Vec<f64> = frames
            .items()
            .iter()
            .filter_map(|frame| {
                let moved = frame.at("value").at("operations").items()[0].at("translate");
                moved.at("x").at("value").number().filter(|x| x.is_finite())
            })
            .collect();
        assert_eq!(places.len(), frames.items().len());
        assert_eq!(places.last(), Some(&3.));
        let offsets = offsets(frames);
        assert!(offsets.is_sorted() && offsets.iter().all(|at| (0. ..=1.).contains(at)));
    }
}

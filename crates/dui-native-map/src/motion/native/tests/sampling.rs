//! The arguments of SDK calls and the numeric solvers together.
use super::flings::snap_fling;
use super::release::{bounce_motion, overscroll_motion, pulled_bar_motion, simulated};
use super::solved::spring_at;
use super::table::{call_of, rule_of};
use super::timing::timing_of;
use super::*;
use serde_json::json as facts;

fn spring() -> F {
    json(r#"{"type":"SpringDescription","arguments":{"mass":1,"stiffness":100,"damping":20}}"#)
}
/// A call with `more` in place of its usual arguments; none stands for one that is unset.
fn call(kind: &str, usual: F, more: Vec<(&str, Option<F>)>) -> F {
    let mut given: Vec<(String, Option<F>)> = usual
        .pairs()
        .iter()
        .map(|(name, v)| (name.clone(), Some(v.clone())))
        .collect();
    for (name, value) in more {
        given.retain(|(known, _)| known != name);
        given.push((name.to_owned(), value));
    }
    call_of(Some(&text(kind)), given)
}
fn num(value: f64) -> Option<F> {
    Some(F::numeric(value))
}
fn friction(more: Vec<(&str, Option<F>)>) -> F {
    call(
        "FrictionSimulation",
        json(r#"{"position":12,"velocity":1000,"drag":0.135}"#),
        more,
    )
}
fn release(more: Vec<(&str, Option<F>)>) -> F {
    let usual = json(r#"{"position":-70,"velocity":0,"leadingExtent":0,"trailingExtent":400}"#);
    call(
        "BouncingScrollSimulation",
        with(&usual, rec! {"spring" => spring()}),
        more,
    )
}
fn run(spec: &F) -> Read<F> {
    with_cx(|c| simulated(c, "Flutter", Some(spec)))
}
fn length(run: &F) -> f64 {
    run.at("timing")
        .at("durationMs")
        .number()
        .expect("duration")
}
fn last(run: &F) -> f64 {
    run.at("frames")
        .items()
        .last()
        .expect("frames")
        .at("value")
        .number()
        .expect("value")
}
/// The place between two samples of a sampled way.
fn value_at(animation: &F, ms: f64) -> f64 {
    let timing = animation.at("timing");
    let at = (ms / timing.at("durationMs").number().expect("duration")).min(1.);
    let frames = animation.at("tracks").items()[0].at("keyframes");
    let read = |frame: &F| {
        let value = frame.at("value").at("value").number().expect("value");
        assert!(
            !frame.has("easing"),
            "a sampled way is straight between two samples"
        );
        [frame.at("offset").number().expect("offset"), value]
    };
    let frames: Vec<[f64; 2]> = frames.items().iter().map(read).collect();
    let after = frames.iter().position(|[offset, _]| *offset > at);
    let Some(after) = after else {
        return frames.last().expect("frames")[1];
    };
    let ([x, a], [y, b]) = (frames[after - 1], frames[after]);
    a + (b - a) * (at - x) / (y - x)
}

#[test]
fn a_clamped_simulation_follows_the_places_that_flutter_recorded() {
    let samples = json(include_str!(
        "../../../../../../fixtures/native-motion/samples.json"
    ));
    let clamped = samples.at("flutter").at("clamped").items();
    assert!(!clamped.is_empty());
    for row in clamped {
        let [low, high] = ["xMin", "xMax"].map(|key| row.at(key).number().expect(key));
        let convert = |bounds: F| {
            let inner = rec! {"type" => "FrictionSimulation", "arguments" => row.at("friction")};
            let args = with(&rec! {"simulation" => inner}, bounds);
            let given = rec! {
                "platform" => "Flutter", "motion" => "animate",
                "input" => "widgets.Positioned.top", "unit" => "dp",
                "spec" => rec!{"type" => "ClampedSimulation", "arguments" => args},
            };
            let result = converted("card", &[given]);
            assert_eq!(result.at("unresolved"), &F::List(vec![]));
            result.at("animations").items()[0].clone()
        };
        let both = convert(rec! {"xMin" => low, "xMax" => high});
        for (i, sample) in row.at("samples").items().iter().enumerate() {
            let place = numbers(sample)[0];
            let ours = value_at(&both, i as f64 * 100.);
            assert!((ours - place).abs() < 0.06, "{i}: {ours} is not {place}");
        }
        assert!(value_at(&convert(rec! {"xMin" => low}), 5000.) > high);
        let nearer = convert(rec! {"xMin" => low, "xMax" => high - 10.});
        assert_eq!(value_at(&nearer, 5000.), high - 10.);
    }
}

#[test]
fn a_spring_snaps_on_its_display_tick_and_keeps_the_value_before() {
    let rest = json(r#"{"velocity":100,"distance":9,"frame":0.1}"#);
    let simulation = |tolerance: F| {
        run(&rec! {"type" => "SpringSimulation", "arguments" => rec!{
            "spring" => spring(), "start" => 10., "end" => 0., "velocity" => 0.,
            "tolerance" => tolerance,
        }})
    };
    let snapped = simulation(rest.clone()).expect("spring");
    assert_eq!(length(&snapped), 100.);
    let frames = snapped.at("frames").items();
    let [.., before, end] = frames else {
        panic!("two frames at the end")
    };
    assert_eq!(
        [before, end].map(|f| f.at("offset").number()),
        [Some(1.); 2]
    );
    let state = with_cx(|c| {
        let timing = timing_of(c, "Flutter", Some(&spring())).expect("spring");
        spring_at(c, timing.at("timing").at("easing"), 10., 0., 0.1).expect("state")
    });
    assert!((before.at("value").number().expect("value") - state[0]).abs() < 1e-12);
    assert_eq!(end.at("value").number(), Some(0.));
    let ticks = simulation(without(&rest, &["frame"])).expect("usual frame");
    assert_ne!(length(&ticks), 100.);
    assert!(simulation(with(&rest, rec! {"frame" => 0.})).is_err());
    refused(simulation(without(&rest, &["velocity"])), "velocity");
}

#[test]
fn physics_are_missed_only_on_the_leg_that_needs_them() {
    let free = release(vec![
        ("position", num(60.)),
        ("velocity", num(10.)),
        ("spring", None),
    ]);
    assert!(length(&run(&free).expect("free")) > 0.);
    refused(
        run(&release(vec![("spring", None)])),
        "animation is not known",
    );
    refused(run(&friction(vec![("drag", num(1.))])), "no end");
    refused(run(&friction(vec![("drag", num(0.99999))])), "come to rest");
    refused(
        run(&friction(vec![("constantDeceleration", None)])),
        "constantDeceleration",
    );
    for velocity in [None, num(f64::NAN), num(f64::INFINITY), Some(text("bad"))] {
        assert!(run(&friction(vec![("velocity", velocity)])).is_err());
    }
    let still = run(&friction(vec![("velocity", num(0.))])).expect("still");
    let expected =
        r#"{"timing":{"durationMs":0},"frames":[{"offset":0,"value":12},{"offset":1,"value":12}]}"#;
    assert!(agrees(&still, &json(expected), 0.), "{still:?}");
}

#[test]
fn a_snap_without_speed_needs_no_decay_and_a_tie_goes_forward() {
    let name = "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior";
    let rule = rule_of("Compose", "starts", name)
        .expect("table")
        .expect("rule");
    let rule = with(&rule, rec! {"decay" => rec!{"type" => "wrong"}});
    let usual = fact(facts!({
        "platform": "Compose", "input": "translationX", "values": {"from": 0}, "velocity": 0,
        "itemSize": 50, "frameMs": 16, "density": 1, "snapPoints": [-20, 20],
    }));
    let snap = |more: F| with_cx(|c| snap_fling(c, "Compose", &with(&usual, more), &rule));
    assert_eq!(last(&snap(rec! {}).expect("tie")), 20.);
    assert_eq!(
        last(&snap(rec! {"snapPoints" => [-20., 30.]}).expect("nearer")),
        -20.
    );
    let there = snap(rec! {"snapPoints" => [0.]}).expect("there");
    let expected = json(r#"[{"offset":0,"value":0},{"offset":1,"value":0}]"#);
    assert!(agrees(there.at("frames"), &expected, 0.));
    refused(snap(rec! {"velocity" => 500.}), "wrong");
    let open = without(&usual, &["snapPoints"]);
    refused(
        with_cx(|c| snap_fling(c, "Compose", &open, &rule)),
        "snapPoints",
    );
    for frame in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(snap(rec! {"frameMs" => frame}).is_err());
    }
}

#[test]
fn a_pull_measures_only_the_chosen_effects_and_keeps_its_trigger() {
    let rule = rule_of("Flutter", "widgets", "FlexibleSpaceBar")
        .expect("table")
        .expect("rule");
    let own = rec! {"read" => handle(8.)};
    let bar = |modes: Vec<&str>, more: F| {
        let usual = rec! {
            "role" => "background", "spec" => release(vec![]), "trigger" => &own,
            "arguments" => rec!{"stretchModes" => modes},
        };
        with_cx(|c| pulled_bar_motion(c, "Flutter", &rule, &with(&usual, more)))
    };
    let first = |run: &F| {
        run.at("tracks").items()[0].at("keyframes").items()[0]
            .at("value")
            .at("value")
            .number()
    };
    let blurs = bar(vec!["StretchMode.blurBackground"], rec! {}).expect("blur");
    assert_eq!(blurs[0].at("trigger"), &own);
    assert_eq!(blurs[0].at("part").string("id"), Some("blur"));
    assert_eq!(first(&blurs[0]), Some(7.));
    assert_eq!(bar(vec![], rec! {}), Ok(vec![]));
    let zoom = || vec!["StretchMode.zoomBackground"];
    refused(bar(zoom(), rec! {}), "height");
    let grown = bar(zoom(), rec! {"extent" => 150.}).expect("zoom");
    assert_eq!(first(&grown[0]), Some(220.));
    let still = release(vec![("position", num(0.))]);
    assert_eq!(
        bar(zoom(), rec! {"extent" => 150., "spec" => still}),
        Ok(vec![])
    );
}

#[test]
fn a_pinch_comes_back_only_from_past_a_limit() {
    let rule = rule_of("iOS", "widgets", "UIScrollView")
        .expect("table")
        .expect("rule");
    let values = json(r#"{"minimumZoomScale":1,"maximumZoomScale":2,"bouncesZoom":true}"#);
    let pinch_by = |rule: &F, more: F| {
        let usual = rec! {"scale" => 4., "drawn" => 2.};
        let given = rec! {"pinch" => with(&usual, more)};
        with_cx(|c| bounce_motion(c, "iOS", rule, &values, &given)).map(|run| run.expect("pinch"))
    };
    let pinch = |more: F| pinch_by(&rule, more);
    let usual = rec! {
        "type" => rule.field("zooms"),
        "arguments" => rec!{"zoomScale" => 3., "to" => 2.},
    };
    let usual = with_cx(|c| timing_of(c, "iOS", Some(&usual))).expect("the zoom of the platform");
    let back = pinch(rec! {}).expect("back");
    let whole = with(usual.at("timing"), rec! {"fill" => "both"});
    assert_eq!(back.at("timing"), &whole);
    assert!(length(&back) > 0.);
    // Only the way back asks for the time of the platform.
    let untimed = with(&rule, rec! {"zooms" => "unknown"});
    for still in [rec! {"isHeld" => true}, rec! {"scale" => 1.5}] {
        assert_eq!(length(&pinch_by(&untimed, still).expect("still")), 0.);
    }
    assert!(pinch_by(&untimed, rec! {}).is_err());
    let scale = back.at("tracks").items()[0].at("keyframes").items()[0]
        .at("value")
        .clone();
    assert!(agrees(&scale, &value::scaled(1.5, 1.5), 1e-9), "{scale:?}");
    assert_eq!(length(&pinch(rec! {"isHeld" => true}).expect("held")), 0.);
    assert_eq!(length(&pinch(rec! {"scale" => 1.5}).expect("inside")), 0.);
    assert!(pinch(rec! {"drawn" => 0.}).is_err());
}

#[test]
fn a_glow_has_a_top_speed_and_a_stretch_stays_on_its_axis() {
    let rule = rule_of("Compose", "widgets", "overscroll")
        .expect("table")
        .expect("rule");
    let own = rec! {"gesture" => handle(1.)};
    let edge = |api: f64, velocity: f64, side: &str| {
        let impact = rec! {"velocity" => velocity, "side" => side, "length" => 2000.};
        let given = rec! {"apiLevel" => api, "trigger" => &own, "impact" => impact};
        with_cx(|c| overscroll_motion(c, "Compose", &rule, &given)).map(|run| run.expect("edge"))
    };
    let right = |api, velocity| edge(api, velocity, "right").expect("right");
    assert_eq!(length(&right(30., 0.)), 602.15);
    assert_eq!(right(30., -20000.), right(30., 10000.));
    let stretched = right(31., 4000.);
    assert_eq!(stretched.at("trigger"), &own);
    let frame = &stretched.at("tracks").items()[0].at("keyframes").items()[2];
    let operation = &frame.at("value").at("operations").items()[0];
    assert!(operation.at("x").number().expect("x") < 0.);
    assert_eq!(operation.at("y").number(), Some(0.));
    assert_eq!(length(&right(31., 0.)), 0.);
    refused(edge(31., 4000., "wrong"), "side");
}

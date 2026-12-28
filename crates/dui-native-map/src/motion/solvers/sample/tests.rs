use super::*;
use crate::motion::solvers::Solver;

fn facts(raw: &str) -> F {
    serde_json::from_str(raw).expect("sample input")
}
fn run(action: Action, v: &F) -> Read<F> {
    Solver::Sample(action).solve(v, f64::sin_cos)
}
fn math() -> Math {
    Math {
        trig: f64::sin_cos,
        exp: f64::exp,
        log: f64::ln,
    }
}
fn value(row: &F) -> f64 {
    get(row, "value").expect("numeric frame")
}

#[test]
fn flutter_positions_match_the_recorded_simulator_in_both_directions() {
    let data = facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/native-motion/samples.json"
    )));
    let rows = data.at("flutter").at("bouncing").items();
    assert!(!rows.is_empty());
    for row in rows {
        let spring = obj([
            ("mass", number(0.5)),
            ("stiffness", number(100.)),
            ("damping", number(2. * 1.1 * 50_f64.sqrt())),
        ]);
        let path = obj([
            ("kind", text("bouncing")),
            ("position", row.at("position").clone()),
            ("velocity", row.at("velocity").clone()),
            ("drag", number(0.135)),
            ("constantDeceleration", number(0.)),
            ("spring", spring),
            ("leadingExtent", number(0.)),
            ("trailingExtent", number(1000.)),
        ]);
        let motion = simulation::Movement::read(&path, math()).expect("bounce");
        for (i, pair) in row.at("samples").items().iter().enumerate() {
            let expected = scalar(&pair.items()[0]).expect("recorded position");
            let actual = motion.at(i as f64 / 10.).expect("position");
            assert!(
                (actual - expected).abs() < 0.06,
                "{i}: {actual} vs {expected}"
            );
        }
    }
}

#[test]
fn simulation_and_timing_springs_agree_in_all_three_damping_regimes() {
    for damping in [10., 20., 30.] {
        let spec = obj([
            ("mass", number(1.)),
            ("stiffness", number(100.)),
            ("damping", number(damping)),
        ]);
        let s = Spring::read(&spec, f64::sin_cos).expect("spring");
        for time in [0., 0.005, 0.25, 2.] {
            let state = s.state(-20., 7., time).expect("state");
            let distance = s.simulation(-20., 7., time, f64::exp).expect("distance");
            assert!((distance - state[0]).abs() < 1e-12);
        }
    }
}

#[test]
fn a_display_tick_can_have_a_pre_snap_and_a_final_value() {
    let v = facts(
        r#"{"kind":"spring","start":10,"end":0,"velocity":0,"spring":{"stiffness":100,"damping":20},"tolerance":{"velocity":100,"distance":9,"frame":0.1}}"#,
    );
    let output = run(Action::Simulate, &v).expect("first display tick");
    assert_eq!(get(output.at("timing"), "durationMs"), Ok(100.));
    let [.., before, after] = output.at("frames").items() else {
        panic!("missing final pair")
    };
    assert_eq!(get(before, "offset"), Ok(1.));
    assert_eq!(get(after, "offset"), Ok(1.));
    assert!((value(before) - 20. / std::f64::consts::E).abs() < 1e-12);
    assert_eq!(value(after), 0.);
}

#[test]
fn stationary_and_unbounded_motion_do_not_create_partial_runs() {
    let mut v = facts(
        r#"{"kind":"friction","position":20,"velocity":0,"drag":0.135,"constantDeceleration":0}"#,
    );
    let out = run(Action::Simulate, &v).expect("still");
    assert_eq!(get(out.at("timing"), "durationMs"), Ok(0.));
    assert_eq!(
        out.at("frames"),
        &F::List(vec![frame(0., 20.), frame(1., 20.)])
    );
    v.put("velocity", number(5.));
    v.put("drag", number(1.));
    assert!(run(Action::Simulate, &v).is_err());
    v.put("drag", number(0.9999));
    assert_eq!(run(Action::Simulate, &v), Err(NO_REST.into()));
    v.put("velocity", number(f64::INFINITY));
    assert!(run(Action::Simulate, &v).is_err());
    v.assign("velocity", None);
    assert!(run(Action::Simulate, &v).is_err());
}

#[test]
fn drag_needs_a_spring_only_at_an_edge_and_constant_loss_stops_early() {
    let mut v = facts(
        r#"{"kind":"bouncing","position":100,"velocity":2000,"leadingExtent":0,"trailingExtent":1000,"drag":0.135,"constantDeceleration":1400,"tolerance":{"velocity":20,"distance":1,"frame":0.016},"springError":"missing spring"}"#,
    );
    let output = run(Action::Simulate, &v).expect("stops in range");
    let end = value(output.at("frames").items().last().expect("last"));
    assert!((end - 557.0052).abs() < 0.06);
    v.put("constantDeceleration", number(0.));
    assert_eq!(run(Action::Simulate, &v), Err("missing spring".into()));
}

#[test]
fn decay_uses_the_slope_after_a_knot_and_keeps_rounding_debt() {
    let mut v = facts(
        r#"{"from":0.5,"whole":true,"velocity":1500,"itemSize":50,"points":[30,70],"frameMs":50,"density":1,"minFlingDp":400,"decay":{"distance":100,"timing":{"durationMs":100,"easing":{"kind":"points","points":[{"input":0,"output":0},{"input":0.5,"output":0.75},{"input":1,"output":1}]}}}}"#,
    );
    let at = run(Action::Approach, &v).expect("cut");
    assert_eq!(get(&at, "speed"), Ok(500.));
    assert_eq!(get(&at, "place"), Ok(50.5));
    assert_eq!(get(&at, "shown"), Ok(51.));
    assert_eq!(get(&at, "distance"), Ok(19.));
    v.put("density", number(2.));
    v.put("points", numbers([50., 70.]));
    assert_eq!(
        get(&run(Action::Approach, &v).expect("slow"), "distance"),
        Ok(-1.)
    );
    v.put("frameMs", number(0.));
    assert!(run(Action::Approach, &v).is_err());
}

#[test]
fn a_still_snap_has_two_ends_and_the_visibility_threshold_is_required() {
    let v = facts(r#"{"frames":[[0,3]]}"#);
    let out = run(Action::Framed, &v).expect("still");
    assert_eq!(
        out.at("frames"),
        &F::List(vec![frame(0., 3.), frame(1., 3.)])
    );
    let mut input = facts(
        r#"{"frameMs":16,"distance":24,"ms":0,"place":0,"speed":800,"spring":{"mass":1,"stiffness":400,"damping":5}}"#,
    );
    assert!(run(Action::Snap, &input).is_err());
    input.put("threshold", number(0.));
    assert!(run(Action::Snap, &input).is_err());
    input.put("threshold", number(0.01));
    let frames = run(Action::Snap, &input).expect("spring");
    let shown: Vec<_> = frames
        .items()
        .iter()
        .map(|p| scalar(&p.items()[1]).expect("place"))
        .collect();
    assert!(shown.iter().all(|n| *n <= 24.));
    assert_eq!(shown.last(), Some(&24.));
}

#[test]
fn zero_speed_and_a_released_pull_are_distinct_on_both_edges() {
    for moves in ["strength", "distance"] {
        let mut v = obj([
            ("moves", text(moves)),
            ("side", text("bottom")),
            ("length", number(400.)),
            ("velocity", number(0.)),
        ]);
        let still = run(Action::Stretch, &v).expect("still");
        assert_eq!(get(still.at("timing"), "durationMs"), Ok(0.));
        v.put("pulled", number(0.4));
        for (side, sign) in [("bottom", -1.), ("top", 1.)] {
            v.put("side", text(side));
            let out = run(Action::Stretch, &v).expect("released");
            let first = &out.at("tracks").items()[0].at("keyframes").items()[0];
            let op = &first.at("value").at("operations").items()[0];
            assert_eq!(get(op, "x"), Ok(0.));
            assert!(get(op, "y").expect("stretch") * sign > 0.);
        }
    }
}

#[test]
fn shared_momentum_validates_both_fields_before_resolving_constants() {
    let shared = |raw| run(Action::SharedMomentum, &facts(raw));
    assert_eq!(shared("{}"), Err(gap("flingSpeed", "")));
    assert_eq!(
        shared(r#"{"velocity":"unknown"}"#),
        Err(gap(
            "The frames of the screen are not given as `frameMs`",
            ""
        ))
    );
    assert_eq!(
        shared(r#"{"platform":"Compose","velocity":0,"frameMs":16}"#),
        run(Action::Momentum, &facts(r#"{"speed":0,"frameMs":16}"#))
    );
}

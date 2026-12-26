use super::*;
fn input(s: &str) -> F {
    serde_json::from_str(s).expect("solver input")
}
#[test]
fn three_damping_regimes_start_with_the_written_speed() {
    for damping in [6., 20., 30.] {
        let s = F::object([
            ("mass", number(1.)),
            ("stiffness", number(100.)),
            ("damping", number(damping)),
        ]);
        let request = F::object([
            ("spring", s),
            ("place", number(-1.)),
            ("speed", number(2.)),
            ("seconds", number(0.)),
        ]);
        let result = Solver::At.read(&request).expect("spring");
        assert_eq!(result.at("place").number(), Some(-1.));
        assert_eq!(result.at("speed").number(), Some(2.));
    }
}
#[test]
fn sampled_spring_finishes_exactly_at_its_target() {
    let v = input(
        r#"{"spring":{"mass":1,"stiffness":100,"damping":20},"distance":1,"speed":0,"threshold":0.1}"#,
    );
    let result = Solver::Started.read(&v).expect("trace");
    let points = result.at("easing").at("points").items();
    assert_eq!(points[0].at("output").number(), Some(0.));
    assert_eq!(points.last().expect("last").at("output").number(), Some(1.));
    assert!(
        points
            .windows(2)
            .all(|pair| pair[0].at("input").number() < pair[1].at("input").number())
    );
}
#[test]
fn unbounded_or_nonfinite_inputs_do_not_generate_partial_traces() {
    let mut v = input(
        r#"{"spring":{"mass":1,"stiffness":100,"damping":20},"distance":1,"speed":0,"threshold":0}"#,
    );
    assert!(Solver::Reach.read(&v).is_err());
    v.put("threshold", number(0.01));
    v.put("atLeast", number(1e300));
    assert_eq!(Solver::Started.read(&v), Err(LIMIT.into()));
    assert!(clocks::damped(0., 1., 0., 0.001).is_err());
    assert!(clocks::damped(1., 1., 0., -1.).is_err());
    assert!(
        Solver::Along
            .read(&input(
                r#"[{"kind":"move","x":0,"y":0},{"kind":"line","x":1.7e308,"y":1.7e308}]"#
            ))
            .is_err()
    );
}
#[test]
fn error_ties_keep_the_first_row_and_interpolation_keeps_both_ends() {
    let v = input(r#"{"rows":[[0,0],[1,2],[2,2],[3,0]],"seen":1}"#);
    assert_eq!(Solver::Thin.read(&v), Ok(numbers([0., 1., 3.])));
    let v = input(
        r#"[{"kind":"move","x":0,"y":0},{"kind":"line","x":0,"y":1},{"kind":"line","x":3,"y":1}]"#,
    );
    let frames = Solver::Along.read(&v).expect("path");
    assert_eq!(frames.items()[1].at("offset").number(), Some(0.25));
    assert_eq!(frames.items()[2].at("offset").number(), Some(1.));
}

#[test]
fn rest_starts_at_zero_and_large_overdamped_times_remain_bounded() {
    for way in [0., 1e-10, -1e-10] {
        let mut v = input(r#"{"spring":{"mass":1,"stiffness":100,"damping":6},"speed":0}"#);
        v.put("way", number(way));
        assert_eq!(Solver::Resting.read(&v).expect("rest"), number(0.));
    }
    let v = input(
        r#"{"spring":{"mass":0.01,"stiffness":300,"damping":5.715767664977294},"place":-1,"speed":0,"seconds":5}"#,
    );
    let state = Solver::At.read(&v).expect("late state");
    // Independent decimal evaluation of the two roots of m r² + c r + k = 0.
    assert_eq!(
        format!("{:.10e}", get(&state, "place").expect("x")),
        "-1.2388215982e-127"
    );
    assert_eq!(
        format!("{:.10e}", get(&state, "speed").expect("v")),
        "7.2430213122e-126"
    );
}

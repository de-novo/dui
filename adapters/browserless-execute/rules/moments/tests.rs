use super::*;

fn offered(pending: f64) -> Vec<f64> {
    (0..dui_time_count(pending))
        .map(|i| dui_time_choice(i, pending))
        .collect()
}

#[test]
fn bounded_storage_matches_sorting_all_deadlines_then_excluding_unfinished_ones() {
    for beyond in [false, true] {
        for len in [0, 1, 6, 7, 8, 9, 25, 4096] {
            dui_time_reset(false);
            dui_time_settle(0.);
            let mut all = vec![];
            for i in 0..len {
                let time = 501. + f64::from((i * 997) % 4096);
                dui_time_observe(time);
                dui_time_observe(time);
                all.push(time);
            }
            all.sort_by(f64::total_cmp);
            if beyond {
                dui_time_exceeded();
            }
            TIMES.with_borrow(|s| assert!(s.first.len() <= MAX_STATES));
            for pending in [
                f64::NAN,
                500.,
                501.,
                508.,
                509.,
                1027.,
                9000.,
                f64::INFINITY,
            ] {
                let mut expected: Vec<_> = all.iter().copied().filter(|&v| v < pending).collect();
                let capped = expected.len() > 7;
                if capped {
                    let last = expected[expected.len() - 1];
                    expected.truncate(7);
                    if !beyond && pending == f64::INFINITY {
                        expected[6] = last;
                    }
                }
                assert_eq!(dui_time_capped(pending), capped);
                assert_eq!(offered(pending), expected, "{len}, {pending}, {beyond}");
                assert!(dui_time_choice(expected.len(), pending).is_nan());
            }
        }
    }
}

#[test]
fn reset_preserves_no_choice_or_horizon_from_the_previous_step() {
    let open = f64::INFINITY;
    dui_time_reset(false);
    dui_time_observe(600.);
    assert_eq!(dui_time_settle(150.), 650.);
    dui_time_observe(650.);
    dui_time_observe(651.);
    dui_time_observe(10650.);
    assert_eq!(offered(open), [651., 10650.]);
    assert!(!dui_time_beyond());
    let pending = dui_time_pending(open, 10651.);
    assert!(dui_time_beyond());
    assert!(dui_time_unfinished(pending).is_nan());
    assert_eq!(dui_time_pending(pending, 709.), 709.);
    assert_eq!(dui_time_unknown(709.), Status::Limited as u32);
    assert_eq!(dui_time_shown(true, true, pending), Status::Rest as u32);
    dui_time_reset(false);
    assert!(offered(open).is_empty());
    assert!(!dui_time_beyond());
    assert_eq!(dui_time_shown(true, true, open), Status::None as u32);
    assert_eq!(
        dui_time_selection_error(true, f64::NAN, true, open),
        Status::Never as u32
    );
    assert_eq!(dui_time_settle(0.), 500.);
    assert_eq!(dui_time_unknown(600.), Status::Unfinished as u32);
    assert_eq!(dui_time_shown(true, true, open), Status::Complete as u32);
    assert_eq!(dui_time_shown(true, false, 600.), Status::Settled as u32);
}

#[test]
fn only_captured_completed_deadlines_can_be_selected() {
    let open = f64::INFINITY;
    dui_time_reset(false);
    dui_time_settle(0.);
    dui_time_observe(700.);
    for value in [f64::NAN, -0.1, f64::INFINITY] {
        assert!(dui_time_request(value).is_nan());
    }
    assert_eq!(dui_time_request(699.5), 700.);
    let issue = |time, captured, pending| dui_time_selection_error(false, time, captured, pending);
    assert_eq!(issue(f64::NAN, false, open), Status::None as u32);
    assert_eq!(issue(499., true, open), Status::Early as u32);
    assert_eq!(issue(500., true, open), Status::None as u32);
    assert_eq!(issue(700., true, open), Status::None as u32);
    assert_eq!(issue(700., false, open), Status::NoTime as u32);
    assert_eq!(issue(700., true, 700.), Status::NotOffered as u32);
    assert_eq!(issue(10501., false, 700.), Status::Distant as u32);
    assert_eq!(
        dui_time_selection_error(true, f64::NAN, false, open),
        Status::NoSettle as u32
    );
    let names = labels();
    assert!(!names.contains_key(&(Status::None as u32)));
    assert_eq!(names[&issue(700., true, 700.)], "not-an-offered-due-time");
}

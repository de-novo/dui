use super::*;

#[test]
fn refreshed_timers_go_last_and_events_keep_their_creation_time() {
    let mut s = Server::default();
    s.schedule(1, 2.9, false, true);
    s.schedule(2, 2., false, true);
    s.schedule(1, 2., false, true);
    s.schedule(3, f64::NAN, false, false);
    assert_eq!(s.step(false, 11.), 3);
    assert_eq!(s.step(false, 12.), 2);
    assert_eq!(s.step(false, 13.), 1);
    assert_eq!((s.time_at(10.), s.time_at(11.), s.time_at(12.)), (0, 1, 2));
    s.schedule(4, 1., false, false);
    assert_eq!(s.step(false, 14.), 0);
    assert_eq!(s.quiet(2, false), 3);
}

#[test]
fn host_work_precedes_immediates_but_immediates_cannot_starve_a_timer() {
    let mut s = Server::default();
    s.schedule(1, 2147483648., false, true);
    s.requests.insert(9);
    assert_eq!(s.step(true, 2.), -1);
    s.requests.remove(&9);
    for _ in 0..MAX_IMMEDIATES {
        assert_eq!(s.step(true, 3.), -2);
    }
    assert_eq!(s.step(true, 4.), 1);
    assert_eq!(s.now, 1);
}

#[test]
fn both_callback_limits_stop_before_the_extra_callback() {
    for (recurring, limit) in [(true, MAX_RECURRING), (false, MAX_CALLBACKS)] {
        let mut s = Server::default();
        for _ in 0..limit {
            s.schedule(1, 1., recurring, true);
            assert_eq!(s.step(false, 0.), 1);
        }
        s.schedule(1, 1., recurring, true);
        assert_eq!(s.step(false, 0.), -3);
        assert_eq!(s.now, u64::from(limit));
    }
}

#[test]
fn cancellation_reference_changes_and_pending_promises_reset_idle_observations() {
    dui_server_schedule(1, 10., false, false);
    assert_eq!(dui_server_quiet(1, false), 2);
    dui_server_reference(1, true);
    assert_eq!(dui_server_quiet(2, false), 0);
    dui_server_cancel(1);
    dui_server_promise(true);
    assert_eq!(dui_server_quiet(2, false), 0);
    dui_server_promise(false);
    assert_eq!(dui_server_quiet(2, true), 0);
    assert!(!dui_server_idle(2));
    assert!(dui_server_idle(dui_server_quiet(2, false)));
    assert_eq!(dui_server_step(false, 1.), 0);
    assert_eq!(dui_server_now(), 0.);
}

#[test]
fn an_earlier_reading_is_subtracted_in_seconds_and_positive_nanoseconds() {
    dui_server_schedule(1, 2500., false, true);
    assert_eq!(dui_server_step(false, 0.), 1);
    for (seconds, nanos, expected) in [
        (0., 0., (2., 5e8)),
        (2., 5e8, (0., 0.)),
        (1., 6e8, (0., 9e8)),
        (3., 0., (-1., 5e8)),
    ] {
        assert_eq!(dui_server_elapsed_seconds(seconds, nanos), expected.0);
        assert_eq!(dui_server_elapsed_nanos(seconds, nanos), expected.1);
    }
}

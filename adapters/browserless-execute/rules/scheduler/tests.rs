use super::{
    BACKGROUND, Change, Stage, VISIBLE, dui_idle_claim, dui_idle_register, dui_idle_remaining,
    dui_idle_timeout, dui_priority_change, dui_priority_label, dui_priority_rank,
    dui_priority_source, dui_scheduler_delay_valid, dui_scheduler_step, instants, utf16,
};

#[test]
fn a_continuation_stays_below_the_next_priority_band() {
    for (label, code) in [
        ("background", BACKGROUND),
        ("user-visible", VISIBLE),
        ("user-blocking", 2),
    ] {
        utf16::write(label);
        assert_eq!(dui_priority_label(), code as i32);
        assert_eq!(
            dui_priority_rank(code, true),
            dui_priority_rank(code, false) + 1
        );
    }
    assert_eq!(
        dui_priority_rank(u32::MAX, false),
        dui_priority_rank(VISIBLE, false)
    );
    assert_eq!(super::kinds::PRIORITIES.len(), super::PRIORITIES.len());
    assert!(dui_priority_rank(BACKGROUND, true) < dui_priority_rank(VISIBLE, false));
    assert!(dui_priority_rank(VISIBLE, true) < dui_priority_rank(2, false));
    for invalid in ["", "user-Visible", "user-visible ", "background\0"] {
        utf16::write(invalid);
        assert_eq!(dui_priority_label(), -1);
    }
}

#[test]
fn an_explicit_priority_takes_precedence_over_a_live_source() {
    assert_eq!(dui_priority_source(0, true), 0);
    assert_eq!(dui_priority_source(-1, true), -1);
    assert_eq!(dui_priority_source(-1, false), VISIBLE as i32);
    assert_eq!(
        dui_priority_change(2, 2, true, false),
        Change::InProgress as u32
    );
    assert_eq!(dui_priority_change(2, 2, false, false), Change::Same as u32);
    assert_eq!(
        dui_priority_change(2, 1, false, false),
        Change::SourceFirst as u32
    );
    assert_eq!(
        dui_priority_change(2, 1, false, true),
        Change::DependentsFirst as u32
    );
}

#[test]
fn scheduling_accepts_safe_integral_delays_and_idle_accepts_fractions() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {
        assert!(!dui_scheduler_delay_valid(bad));
        assert_eq!(dui_idle_timeout(bad), -1);
    }
    assert!(dui_scheduler_delay_valid(9_007_199_254_740_991.));
    assert!(!dui_scheduler_delay_valid(9_007_199_254_740_992.));
    assert!(!dui_scheduler_delay_valid(0.125));
    assert_eq!(dui_idle_timeout(0.125), 1);
    assert_eq!(dui_idle_timeout(-0.), 0);
}

#[test]
fn only_pending_tasks_accept_an_abort() {
    let new = Stage::New as u32;
    let waiting = dui_scheduler_step(new, 2., false);
    let ready = dui_scheduler_step(waiting, 2., false);
    let started = dui_scheduler_step(ready, 2., false);
    assert_eq!(waiting, Stage::Delay as u32);
    assert_eq!(ready, Stage::Ready as u32);
    assert_eq!(ready, dui_scheduler_step(new, 0., false));
    assert_eq!(started, Stage::Started as u32);
    for stage in [new, waiting, ready] {
        let aborted = dui_scheduler_step(stage, 2., true);
        assert_eq!(aborted, Stage::Aborted as u32);
        assert_eq!(dui_scheduler_step(aborted, 2., false), aborted);
    }
    assert_eq!(dui_scheduler_step(started, 2., true), started);
    assert_eq!(
        dui_scheduler_step(u32::MAX, 2., false),
        Stage::Aborted as u32
    );
}

#[test]
fn an_idle_pair_can_be_claimed_only_once() {
    dui_idle_register(0, 1);
    assert!(super::IDLE.with_borrow(|book| !book.contains_key(&0)));
    dui_idle_register(1, 2);
    dui_idle_register(3, 0);
    for unknown in [0., -1., 1.5, f64::NAN, 4_294_967_297., 2.] {
        assert_eq!(dui_idle_claim(unknown), -1.);
    }
    assert_eq!(dui_idle_claim(1.), 2.);
    assert_eq!(dui_idle_claim(1.), -1.);
    assert_eq!(dui_idle_claim(3.), 0.);
    instants::dui_clock_advance(12.);
    assert_eq!(dui_idle_remaining(11.), 0.);
    assert_eq!(dui_idle_remaining(12.75), 0.75);
}

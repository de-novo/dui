use super::super::{DELAY, MARGIN, ROOT, TARGET, TRACK_VISIBILITY};
use super::*;

#[test]
fn an_unknown_check_preserves_the_last_known_threshold() {
    use super::super::ENTRY;
    let observer = dui_intersection_observer();
    let ticket = dui_intersection_observe(observer, 0);
    assert!(dui_intersection_enqueue(observer, ticket));
    assert!(dui_intersection_begin(observer, ticket));
    assert_eq!(dui_intersection_group(), observer);
    assert_eq!(dui_intersection_target(), ticket);
    let mut seen = 0;
    for (reason, hit, threshold, notify) in [
        (TARGET, false, 0, false),
        (0, true, 2, true),
        (MARGIN, false, 0, false),
        (0, true, 2, false),
        (0, true, 1, true),
    ] {
        seen = evidence::dui_intersection_checked(ticket, seen, reason, hit, threshold);
        assert_eq!(seen & ENTRY != 0, notify);
    }
    let length = evidence::dui_intersection_evidence();
    let report = super::super::super::utf16::read(String::from_utf16_lossy);
    assert_eq!(length as usize, report.len());
    assert_eq!(
        report,
        concat!(
            r#"{"callbacks":0,"deliveredEntries":0,"checks":5,"targets":1,"unknownChecks":2,"#,
            r#""unknownTargets":1,"mixedTargets":1,"unknownByReason":{"target":1,"root":0,"margin":1}}"#
        )
    );
    dui_intersection_end();
    dui_intersection_disconnect(observer);
    assert!(!dui_intersection_active());
}

#[test]
fn an_empty_generation_cannot_be_revived_by_observing_the_same_element() {
    let mut state = Delivery::default();
    let id = state.observer();
    let first = state.observe(id, 0);
    assert_eq!(state.observe(id, first), 0);
    state.remove(id, first);
    let second = state.observe(id, 0);
    assert!(!state.begin(id, first));
    assert!(state.begin(id, second));
    assert_eq!(state.next_group(), id);
    assert_eq!(state.next_target(), second);
    assert!(state.changed(second, (true, 1)));
    assert!(!state.changed(second, (true, 1)));
    assert!(state.changed(second, (false, 1)));
    assert!(state.changed(second, (false, 2)));
    assert_eq!(state.next_target(), 0);
}

#[test]
fn removing_only_the_first_target_keeps_the_existing_microtask() {
    let mut state = Delivery::default();
    let id = state.observer();
    let a = state.observe(id, 0);
    let b = state.observe(id, 0);
    state.remove(id, a);
    assert!(!state.begin(id, b));
    assert!(state.begin(id, a));
    assert_eq!(state.next_group(), id);
    assert_eq!(state.next_target(), b);
    assert_eq!(state.next_target(), 0);
    assert!(!state.begin(id, a));
}

#[test]
fn a_nested_sweep_keeps_its_own_order_and_cannot_reactivate_old_tickets() {
    let mut state = Delivery::default();
    let a = state.observer();
    let b = state.observer();
    let c = state.observer();
    let first = state.observe(a, 0);
    let old = state.observe(b, 0);
    let last = state.observe(c, 0);
    assert!(state.begin(0, 0));
    assert_eq!(state.next_group(), a);
    assert_eq!(state.next_target(), first);
    assert!(state.changed(first, (true, 3)));
    state.disconnect(b);
    let new = state.observe(b, 0);
    assert_ne!(new, old);
    assert!(state.begin(0, 0));
    for (group, target) in [(a, first), (c, last), (b, new)] {
        assert_eq!(state.next_group(), group);
        assert_eq!(state.next_target(), target);
        assert_eq!(state.changed(target, (true, 3)), target != first);
    }
    assert_eq!(state.next_group(), 0);
    state.sweeps.pop();
    assert_eq!(state.next_group(), b);
    assert_eq!(state.next_target(), 0);
    assert!(!state.changed(old, (false, 1)));
    assert_eq!(state.next_group(), c);
    assert_eq!(state.next_target(), last);
    assert!(!state.changed(last, (true, 3)));
    assert_eq!(state.next_group(), 0);
}

#[test]
fn unknown_reasons_and_mixed_targets_are_distinct_from_notifications() {
    let mut seen = Evidence::default();
    assert_eq!(seen.json([0; 5]), None);
    let mut first = 0;
    for reason in [TARGET, TARGET, ROOT, MARGIN, DELAY, TRACK_VISIBILITY, 0, 0] {
        first = seen.check(first, reason);
    }
    let second = seen.check(0, 0);
    seen.check(second, TARGET);
    assert!(!seen.callback(0));
    assert!(seen.callback(2));
    assert_eq!(
        seen.json([2, 1, 3, 4, 5]).as_deref(),
        Some(concat!(
            r#"{"callbacks":1,"deliveredEntries":2,"checks":10,"targets":2,"unknownChecks":7,"unknownTargets":2,"mixedTargets":2,"#,
            r#""unknownByReason":{"target":3,"root":1,"margin":1,"delay":1,"trackVisibility":1},"#,
            r#""liveLayout":{"snapshots":2,"shared":1,"attemptLimit":3,"layoutLimit":4,"skippedSerialization":5}}"#
        ))
    );
    assert!(
        !seen
            .json([0, 0, 0, 1, 1])
            .expect("evidence")
            .contains("liveLayout")
    );
}

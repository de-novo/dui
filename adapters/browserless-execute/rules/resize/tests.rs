use super::super::utf16;
use super::{measurement::*, targets::*, watched::*, *};

#[test]
fn removing_a_whole_group_never_revives_its_microtask() {
    assert_eq!(dui_resize_register(0, false, 0), 0);
    let first = dui_resize_register(0, true, 0);
    assert!(dui_resize_enqueue(first));
    assert_eq!(dui_resize_register(first, true, first), 0);
    let second = dui_resize_register(first, true, 0);
    assert!(!dui_resize_enqueue(second));
    let other = dui_resize_register(0, true, 0);
    dui_resize_cancel(first);
    dui_resize_cancel(second);
    let later = dui_resize_register(first, true, 0);
    assert!(dui_resize_enqueue(later));
    assert_eq!(dui_resize_next(0), other);
    assert_eq!(dui_resize_next(other), later);
    assert_eq!(dui_resize_next(later), 0);
    assert_eq!(dui_resize_gather(first), 0);
    assert_eq!(dui_resize_gather(other), 1);
    assert_eq!(dui_resize_ticket(0), other);
    assert!(dui_resize_finish());
    assert_eq!(dui_resize_gather(later), 1);
    assert_eq!(dui_resize_ticket(0), later);
}

#[test]
fn cancelling_the_first_member_keeps_the_remaining_group_in_place() {
    let first = dui_resize_register(0, true, 0);
    let second = dui_resize_register(first, true, 0);
    dui_resize_cancel(first);
    let third = dui_resize_register(first, true, 0);
    assert!(!dui_resize_enqueue(third));
    assert_eq!(dui_resize_gather(first), 2);
    assert_eq!(
        [dui_resize_ticket(0), dui_resize_ticket(1)],
        [second, third]
    );
    assert!(dui_resize_finish());
    assert_eq!(dui_resize_next(0), 0);
    assert_eq!(dui_resize_register(first, true, second), 0);
}

#[test]
fn disconnect_does_not_remove_the_current_callbacks_geometry() {
    let first = dui_resize_register(0, true, 0);
    assert_eq!(dui_resize_gather(first), 1);
    assert_eq!(
        dui_resize_request(first, true, true, false, 0., 0., false),
        BEGIN
    );
    assert!(dui_resize_accept(false));
    utf16::write("/div");
    dui_resize_capture(first);
    assert_eq!(dui_resize_checkpoint(true, false, false), FRESH);
    assert_eq!(
        dui_resize_delivery_mode(true, true, first),
        LIVE | MARK_LOOKUP
    );
    assert!(dui_resize_enter(1, true));
    assert!(!dui_resize_cancel(first));
    assert!(dui_resize_current(false, true, true, false, 0., 0.));
    let later = dui_resize_register(first, true, 0);
    assert!(dui_resize_enqueue(later));
    assert_eq!(dui_resize_gather(later), 0);
    assert_eq!(dui_resize_ticket(0), first);
    assert!(!dui_resize_finish());
    assert_eq!(dui_resize_gather(later), 1);
    assert_eq!(
        dui_resize_request(later, true, true, false, 0., 0., false),
        LOOKUP
    );
    assert!(!dui_resize_matches(later));
    assert_eq!(dui_resize_delivery_mode(true, false, later), LIVE | MISSING);
    assert!(dui_resize_finish());
    assert!(!dui_resize_current(false, true, true, false, 0., 0.));
}

#[test]
fn replay_alignment_and_prior_live_reads_are_gather_wide() {
    for reason in 0..3 {
        let id = dui_resize_register(0, true, 0);
        assert_eq!(dui_resize_gather(id), 1);
        assert!(!dui_resize_live(true, true));
        assert_eq!(dui_resize_delivery_mode(false, true, id), REPLAY);
        dui_resize_changed(reason == 0, reason == 1, false);
        assert!(dui_resize_live(true, reason != 2));
        assert!(!dui_resize_live(false, false));
        assert!(dui_resize_finish());
    }
    assert!(dui_resize_enter(1, false));
    assert!(dui_resize_delivered());
    assert_eq!(dui_resize_delivery_mode(true, false, 0), LIVE);
}

#[test]
fn a_missing_reply_does_not_invalidate_a_later_target() {
    let first = dui_resize_register(0, true, 0);
    let second = dui_resize_register(0, true, 0);
    assert_eq!(dui_resize_gather(first), 1);
    assert_eq!(
        dui_resize_request(first, true, true, false, 0., 0., false),
        BEGIN
    );
    assert!(dui_resize_accept(false));
    utf16::write("/div");
    dui_resize_capture(first);
    dui_resize_capture(second);
    assert_eq!(dui_resize_paths(), 1);
    assert_eq!(dui_resize_checkpoint(true, false, true), RESERVE);
    assert!(dui_resize_saved(true, true));
    assert!(dui_resize_enter(1, true));
    assert!(!dui_resize_finish());
    assert_eq!(dui_resize_gather(second), 1);
    assert!(dui_resize_matches(second));
    assert_eq!(dui_resize_delivery_mode(true, false, second), LIVE);
    dui_resize_invalidate();
    assert!(!dui_resize_matches(second));
    assert_eq!(
        dui_resize_delivery_mode(true, false, second),
        LIVE | MISSING
    );
    assert!(dui_resize_finish());
    assert!(dui_resize_saved(true, true));
}

#[test]
fn the_whole_gather_is_live_when_its_last_member_was_moved() {
    let first = dui_resize_register(0, true, 0);
    let second = dui_resize_register(first, true, 0);
    assert_eq!(dui_resize_gather(first), 2);
    dui_resize_changed(false, false, false);
    assert!(!dui_resize_live(true, true));
    dui_resize_changed(false, false, true);
    assert!(dui_resize_live(true, true));
    assert!(!dui_resize_live(false, false));
    let later = dui_resize_register(first, true, 0);
    assert_eq!(
        [
            dui_resize_ticket(0),
            dui_resize_ticket(1),
            dui_resize_ticket(2)
        ],
        [first, second, 0]
    );
    assert_eq!(
        dui_resize_request(first, true, true, false, 0., 0., false),
        BEGIN
    );
    assert!(dui_resize_accept(false));
    assert!(!dui_resize_enter(0, true));
    assert!(dui_resize_enter(2, true));
    assert!(dui_resize_delivered());
    assert!(!dui_resize_finish());
    assert_eq!(dui_resize_gather(later), 1);
    assert_eq!(dui_resize_ticket(0), later);
    assert!(dui_resize_live(true, true));
    assert_eq!(dui_resize_delivery_mode(true, false, later), LIVE | MISSING);
    assert!(dui_resize_finish());
}

#[test]
fn the_checkpoint_is_invalid_after_any_document_change() {
    for event in 0..6 {
        DOCUMENT.set(Checkpoint::default());
        assert!(dui_resize_accept(false));
        assert!(dui_resize_current(false, true, true, false, 0., 0.));
        assert!(!dui_resize_current(
            event == 0,
            event != 1,
            event != 2,
            event == 3,
            f64::from(event == 4),
            f64::from(event == 5)
        ));
        assert!(!dui_resize_current(false, true, true, false, 0., 0.));
    }
}

#[test]
fn rejection_is_limited_to_tickets_waiting_at_admission() {
    assert!(CODES.contains(&("LIMIT", LIMIT)));
    let first = dui_resize_register(0, true, 0);
    for _ in 0..LIMIT {
        dui_resize_register(first, true, 0);
    }
    assert_eq!(
        dui_resize_request(first, false, true, false, 0., 0., false),
        SKIP
    );
    assert!(!dui_resize_requested());
    assert_eq!(
        dui_resize_request(first, true, true, false, 0., 0., false),
        OVER_LIMIT
    );
    assert_eq!(
        dui_resize_request(first + 1, true, true, false, 0., 0., false),
        REJECTED
    );
    let later = dui_resize_register(0, true, 0);
    assert_eq!(
        dui_resize_request(later, true, true, false, 0., 0., false),
        SKIP
    );
}

#[test]
fn source_limits_do_not_spend_a_frame_for_an_ineligible_read() {
    let id = dui_resize_register(0, true, 0);
    for reason in 0..6 {
        assert_eq!(
            dui_resize_request(
                id,
                reason != 0,
                reason != 1,
                reason == 2,
                f64::from(reason == 3),
                f64::from(reason == 4),
                reason == 5
            ),
            SKIP
        );
        assert!(!dui_resize_requested());
    }
    assert_eq!(
        dui_resize_request(id, true, true, false, 0., 0., false),
        BEGIN
    );
    assert!(!dui_resize_accept(true));
    assert_eq!(
        dui_resize_request(id, true, true, false, 0., 0., false),
        REJECTED
    );
    let later = dui_resize_register(0, true, 0);
    assert_eq!(
        dui_resize_request(later, true, true, false, 0., 0., false),
        SKIP
    );
}

#[test]
fn speculative_targets_must_all_match_and_fit_before_reservation() {
    let id = dui_resize_register(0, true, 0);
    for number in 1..=LIMIT + 1 {
        utf16::write(&format!("/{number}"));
        dui_resize_previous(f64::from(number), true);
    }
    assert!(dui_resize_plan(false));
    utf16::write("/1");
    assert!(!dui_resize_target(id, false, true, false));
    assert_eq!(dui_resize_commit(false), 0);
    assert!(dui_resize_plan(false));
    assert!(dui_resize_target(id, false, true, true));
    assert_eq!(dui_resize_commit(false), 0);
    assert!(!dui_resize_saved(true, true));
    // Duplicate paths count once, including the final planned path.
    dui_resize_previous(f64::from(LIMIT + 1), true);
    assert!(dui_resize_plan(false));
    assert!(dui_resize_target(id, false, true, true));
    assert_eq!(dui_resize_commit(false), LIMIT as usize);
    assert!(!dui_resize_plan(false));
}

#[test]
fn a_saved_reply_requires_its_original_node_or_an_independent_planned_match() {
    let id = dui_resize_register(0, true, 0);
    for (number, path) in [(id, "/div"), (id + 1, "/b"), (id + 2, "/div")] {
        utf16::write(path);
        dui_resize_previous(f64::from(number), true);
    }
    assert!(dui_resize_available());
    assert!(dui_resize_plan(false));
    utf16::write("/div");
    assert!(dui_resize_target(id, false, true, true));
    assert_eq!(dui_resize_commit(false), 2);
    assert_eq!(dui_resize_path(0), 4);
    assert_eq!(utf16::read(String::from_utf16_lossy), "/div");
    assert_eq!(dui_resize_path(1), 2);
    assert_eq!(utf16::read(String::from_utf16_lossy), "/b");
    let sibling = dui_resize_register(id, true, 0);
    let replacement = dui_resize_register(id, true, 0);
    assert_eq!(
        dui_resize_request(id, true, true, false, 0., 0., false),
        BEGIN
    );
    assert!(dui_resize_accept(false));
    for (ticket, path) in [(id, "/div"), (sibling, "/b"), (replacement, "/div")] {
        utf16::write(path);
        dui_resize_capture(ticket);
    }
    assert_eq!(dui_resize_paths(), 2);
    assert!(dui_resize_reuse(id, false, true));
    assert!(dui_resize_reuse(sibling, false, true));
    assert!(!dui_resize_reuse(replacement, true, true));
    assert!(dui_resize_has_target(id));
    assert!(!dui_resize_has_target(replacement));
    assert!(!dui_resize_matches(replacement));
    assert!(dui_resize_matches(id));
    assert!(!dui_resize_reuse(id, false, false));
    assert!(!dui_resize_matches(id));
    assert!(!dui_resize_matches(sibling));
    utf16::write("/b");
    assert!(dui_resize_matches(sibling));
    assert!(!dui_resize_saved(false, true));
    assert!(!dui_resize_saved(true, false));
    assert_eq!(dui_resize_checkpoint(false, true, true), INVALID);
    assert_eq!(dui_resize_checkpoint(true, false, true), INVALID);
    assert_eq!(dui_resize_checkpoint(true, true, true), SHARE);
    assert!(!dui_resize_plan(true));
}

#[test]
fn a_single_client_can_reserve_its_prior_non_delivery_read() {
    let id = dui_resize_register(0, true, 0);
    utf16::write("/section");
    dui_resize_previous(f64::from(id), false);
    assert!(!dui_resize_available());
    assert!(dui_resize_plan(true));
    assert!(!dui_resize_target(id, true, false, true));
    assert_eq!(dui_resize_commit(true), 0);
    assert!(dui_resize_plan(true));
    assert!(dui_resize_target(id, true, true, true));
    assert_eq!(dui_resize_commit(true), 1);
    assert!(dui_resize_available());
}

#[test]
fn an_invalid_previous_registration_cannot_alias_a_real_ticket() {
    let id = dui_resize_register(0, true, 0);
    utf16::write("/div");
    for prior in [f64::NAN, f64::INFINITY, -1., 0., 1.5, 4_294_967_297.] {
        dui_resize_previous(prior, true);
        assert!(!dui_resize_available());
        assert!(dui_resize_plan(true));
        assert!(!dui_resize_target(id, true, true, true));
    }
    dui_resize_previous(f64::from(id), true);
    assert!(dui_resize_available());
}

#[test]
fn content_sizes_do_not_use_partial_or_non_finite_answers() {
    assert_eq!(FIELDS.len(), 6);
    assert!(!dui_resize_known(1., 1., 0., 0., f64::NAN, 0.));
    assert!(dui_resize_known(0., 0., 1., 1., 2., 2.));
    assert_eq!(dui_resize_device(1.25, 2.), 3.);
    assert_eq!(dui_resize_device(2.25, 0.), 2.);
    assert_eq!(dui_resize_device(2.5, f64::NAN), 3.);
    assert_eq!(dui_resize_device(-1.25, 2.), -2.);
    assert_eq!(dui_resize_device(0.49999999999999994, 1.), 0.);
    assert!(dui_resize_device(-0.25, 2.).is_sign_negative());
}

#[test]
fn an_observer_hears_again_only_of_the_side_that_it_watches() {
    let content = dui_resize_register(0, true, 0);
    let border = dui_resize_register(content, true, 0);
    dui_resize_watch(content, false);
    dui_resize_watch(border, true);
    // Its first size is still on its way.
    assert!(!dui_resize_watches());
    assert!(!dui_resize_again(content));
    assert_eq!(dui_resize_gather(content), 2);
    assert!(dui_resize_tell(content, 40., 20., 44., 24.));
    assert!(dui_resize_tell(border, 40., 20., 44., 24.));
    assert!(dui_resize_finish());
    assert!(dui_resize_watches() && dui_resize_border(border));
    assert_eq!(dui_resize_told(content, false), 40.);
    assert_eq!(dui_resize_told(border, true), 24.);

    assert!(dui_resize_again(content) && dui_resize_again(border));
    assert!(!dui_resize_again(content), "it is gathered already");
    assert_eq!(dui_resize_next(0), content);
    // More padding changes the border box alone.
    assert!(!dui_resize_tell(content, 40., 20., 60., 24.));
    assert!(dui_resize_tell(border, 40., 20., 60., 24.));
    assert!(dui_resize_finish());
    assert_eq!(dui_resize_next(0), 0);
}

#[test]
fn an_observer_that_was_let_go_hears_of_nothing_more() {
    let id = dui_resize_register(0, true, 0);
    dui_resize_watch(id, false);
    dui_resize_gather(id);
    dui_resize_tell(id, 1., 1., 1., 1.);
    dui_resize_finish();
    assert!(dui_resize_again(id));
    dui_resize_cancel(id);
    assert!(!dui_resize_watched(id) && !dui_resize_watches());
    assert!(dui_resize_told(id, false).is_nan());
    dui_resize_finish();
    assert!(!dui_resize_again(id));
}

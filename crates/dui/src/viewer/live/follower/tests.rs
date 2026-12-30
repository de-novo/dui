//! Preparation can finish before or after later server events reach this worker.

use super::{Outcome, Pending, Refused, Update};

mod missed;
use crate::served_inputs::ServedInputs;
use dui_ports::FollowQueue;
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn picture(text: &str) -> Update {
    Update::Picture(
        Box::new(Outcome {
            picture: Ok((Arc::from(text.as_bytes()), json!({ "clock": 37 }))),
            inputs: ServedInputs::new(),
            refused: vec![],
            failed: vec![],
            document: None,
            began: Instant::now(),
            kept: None,
        }),
        vec![Arc::from("p {color: red}")],
    )
}

fn must_wait(_: Update) {
    panic!("the viewer was given an obsolete result");
}

fn expect_picture(value: Update, text: &str) {
    let Update::Picture(outcome, sheets) = value else {
        panic!("the changed picture was lost");
    };
    let (bytes, times) = outcome.picture.expect("usable picture");
    assert_eq!(&*bytes, text.as_bytes());
    assert_eq!(times["clock"], 37);
    assert_eq!(sheets.as_slice(), &[Arc::from("p {color: red}")]);
}

fn in_flight(queue: &FollowQueue) -> Pending {
    let preparing = queue.batch();
    // The next message has been delivered but the worker has not taken it yet.
    queue.queued();
    picture("preparing").publish(Some(preparing), None, must_wait)
}

#[test]
fn a_final_unchanged_batch_confirms_the_last_picture_once() {
    let queue = FollowQueue::default();
    let mut pending = in_flight(&queue);
    for _ in 0..128 {
        let batch = queue.batch();
        queue.queued();
        pending = Update::Unchanged { loaded: false }.publish(Some(batch), pending, must_wait);
    }
    let mut commits = 0;
    pending = Update::Unchanged { loaded: false }.publish(Some(queue.batch()), pending, |update| {
        expect_picture(update, "preparing");
        commits += 1;
    });
    assert_eq!(commits, 1);
    assert!(pending.is_none());
    Update::Unchanged { loaded: false }.publish(Some(queue.batch()), pending, |value| {
        assert!(matches!(value, Update::Unchanged { loaded: false }));
    });
}

#[test]
fn each_changed_batch_replaces_the_deferred_picture() {
    let queue = FollowQueue::default();
    let mut pending = in_flight(&queue);
    for i in 0..128 {
        let batch = queue.batch();
        queue.queued();
        pending = picture(&i.to_string()).publish(Some(batch), pending, must_wait);
    }
    let mut received = None;
    let pending =
        Update::Unchanged { loaded: false }.publish(Some(queue.batch()), pending, |value| {
            received = Some(value);
        });
    assert!(pending.is_none());
    expect_picture(received.expect("final frame"), "127");
}

#[test]
fn a_worker_cannot_confirm_a_picture_from_the_page_it_replaced() {
    let queue = FollowQueue::default();
    let pending = in_flight(&queue);
    let other = FollowQueue::default();
    other.queued();
    let mut received = None;
    let pending = Update::Confirm(None, false).publish(Some(other.batch()), pending, |value| {
        received = Some(value);
    });
    assert!(pending.is_none());
    assert!(matches!(received, Some(Update::Confirm(None, false))));
}

#[test]
fn a_broken_batch_replaces_the_unpublished_success() {
    let queue = FollowQueue::default();
    let pending = in_flight(&queue);
    let Update::Picture(mut outcome, sheets) = picture("interrupted") else {
        unreachable!();
    };
    outcome.picture = Err("could not load".to_owned());
    let mut received = None;
    let pending = Update::Picture(outcome, sheets).publish(Some(queue.batch()), pending, |value| {
        received = Some(value);
    });
    assert!(pending.is_none());
    let Some(Update::Picture(outcome, _)) = received else {
        panic!("missing failure");
    };
    assert_eq!(outcome.picture.expect_err("broken page"), "could not load");
}

/// A save comes every 3 s and a drawing takes 4 s, so each one is too late when it is done.
#[test]
fn drawings_that_take_longer_than_the_next_save_are_shown_late_and_in_order() {
    let queue = FollowQueue::default();
    let refused = Refused::default();
    let mut pending = None;
    let mut now = Instant::now();
    let mut shown = Vec::new();
    for save in 1..=9_u64 {
        queue.queued();
        let batch = queue.batch();
        // The next save comes while this one is drawn.
        queue.queued();
        now += Duration::from_secs(4);
        pending = picture(&save.to_string()).publish(Some(batch), pending, must_wait);
        if let Some((model, times)) = refused.late(&pending, now) {
            assert_eq!(&*model, save.to_string().as_bytes(), "not the newest one");
            assert_eq!(times["updates"]["shown"], 2 * save - 1);
            assert_eq!(times["updates"]["newer"], 1);
            refused.shown(&pending);
            shown.push(save);
        }
    }
    assert_eq!(shown, [2, 4, 6, 8]);
    // The last update changes nothing, and no other one comes.
    let mut last = None;
    let pending =
        Update::Unchanged { loaded: false }.publish(Some(queue.batch()), pending, |update| {
            last = Some(update);
        });
    let last = last.expect("the last save");
    let Update::Picture(outcome, _) = &last else {
        panic!("the last save has a picture");
    };
    let (_, times) = outcome.picture.as_ref().expect("usable picture");
    assert_eq!(times["updates"], json!({"shown": 18, "newer": 0}));
    expect_picture(last, "9");
    assert!(refused.late(&pending, now).is_none());
}

#[test]
fn a_page_that_opens_again_does_not_start_the_time_again() {
    let refused = Refused::default();
    let start = Instant::now();
    let opened = |after| {
        let queue = FollowQueue::default();
        let pending = in_flight(&queue);
        refused.late(&pending, start + Duration::from_secs(after))
    };
    assert!(opened(0).is_none());
    assert!(opened(2).is_none());
    assert!(opened(4).is_some());
}

#[test]
fn a_picture_with_a_refused_file_is_not_shown_late() {
    let queue = FollowQueue::default();
    let refused = Refused::default();
    let start = Instant::now();
    let Update::Picture(mut outcome, sheets) = picture("half a save") else {
        unreachable!();
    };
    outcome.refused = vec![
        serde_json::from_value(json!({"url": "/part.js", "destination": "script"})).expect("input"),
    ];
    let batch = queue.batch();
    queue.queued();
    let pending = Update::Picture(outcome, sheets).publish(Some(batch), None, must_wait);
    for seconds in [0, 9] {
        let now = start + Duration::from_secs(seconds);
        assert!(refused.late(&pending, now).is_none());
    }
}

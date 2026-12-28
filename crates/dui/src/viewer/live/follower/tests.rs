//! Preparation can finish before or after later server events reach this worker.

use super::{Outcome, Pending, Update};
use crate::served_inputs::ServedInputs;
use dui_ports::FollowQueue;
use serde_json::json;
use std::sync::Arc;

fn picture(text: &str) -> Update {
    Update::Picture(
        Outcome {
            picture: Ok((Arc::from(text.as_bytes()), json!({ "clock": 37 }))),
            inputs: ServedInputs::new(),
            refused: vec![],
            failed: vec![],
            kept: None,
        },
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
        pending = Update::Unchanged.publish(Some(batch), pending, must_wait);
    }
    let mut commits = 0;
    pending = Update::Unchanged.publish(Some(queue.batch()), pending, |update| {
        expect_picture(update, "preparing");
        commits += 1;
    });
    assert_eq!(commits, 1);
    assert!(pending.is_none());
    Update::Unchanged.publish(Some(queue.batch()), pending, |value| {
        assert!(matches!(value, Update::Unchanged));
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
    let pending = Update::Unchanged.publish(Some(queue.batch()), pending, |value| {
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
    let pending = Update::Confirm(None).publish(Some(other.batch()), pending, |value| {
        received = Some(value);
    });
    assert!(pending.is_none());
    assert!(matches!(received, Some(Update::Confirm(None))));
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

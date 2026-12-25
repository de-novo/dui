//! What the producer sends when a screen takes longer to draw than the next save.

use super::{Fact, gather, stuck};
use serde_json::json;
use std::{fs, path::Path, time::Duration};

fn changed(folder: &Path, name: &str) -> Fact {
    let file = folder.join(name);
    fs::write(&file, "{}").expect("report");
    Fact::Settled {
        file,
        fact: json!({"follow":"changed"}),
    }
}

#[test]
fn a_change_already_being_applied_overtakes_the_queued_picture() {
    let folder = tempfile::tempdir().expect("folder");
    let first = changed(folder.path(), "first");
    let last = changed(folder.path(), "last");
    let mut ready = [Fact::Listens, Fact::Heard].into_iter();
    let mut later = [last, Fact::Renewed].into_iter();
    let (said, renewed) = gather(
        first,
        || Duration::ZERO,
        |wait| {
            ready
                .next()
                .or_else(|| if wait.is_zero() { None } else { later.next() })
        },
    );
    assert!(matches!(said.last, Some(Fact::Settled { file, .. }) if file.ends_with("last")));
    assert!(!folder.path().join("first").exists());
    assert!(said.listens && !said.heard && renewed);
}

#[test]
fn an_update_without_a_change_keeps_the_preceding_report() {
    let folder = tempfile::tempdir().expect("folder");
    let mut ready = [changed(folder.path(), "result"), Fact::Heard].into_iter();
    let mut later = Some(Fact::Unchanged);
    let (said, _) = gather(
        Fact::Heard,
        || Duration::ZERO,
        |wait| {
            ready
                .next()
                .or_else(|| if wait.is_zero() { None } else { later.take() })
        },
    );
    assert!(matches!(said.last, Some(Fact::Settled { file, .. }) if file.exists()));
    assert!(!said.heard);
}

#[test]
fn a_lone_change_is_drawn_at_once() {
    let folder = tempfile::tempdir().expect("folder");
    let (said, _) = gather(
        changed(folder.path(), "single"),
        || Duration::ZERO,
        |wait| {
            assert!(wait.is_zero());
            None
        },
    );
    assert!(matches!(said.last, Some(Fact::Settled { .. })));
}

#[test]
fn an_interrupted_change_replaces_the_picture_with_the_failure() {
    let folder = tempfile::tempdir().expect("folder");
    let mut ready = [changed(folder.path(), "result"), Fact::Heard].into_iter();
    let mut failure = Some(Fact::Broken {
        reason: "bad script".to_owned(),
    });
    let (said, _) = gather(
        Fact::Heard,
        || Duration::ZERO,
        |wait| {
            ready
                .next()
                .or_else(|| if wait.is_zero() { None } else { failure.take() })
        },
    );
    assert!(matches!(said.last, Some(Fact::Broken { .. })));
    assert!(!folder.path().join("result").exists());
}

#[test]
fn a_stream_of_changes_cannot_keep_the_picture_back_forever() {
    let folder = tempfile::tempdir().expect("folder");
    let mut ready = [changed(folder.path(), "one"), Fact::Heard].into_iter();
    let elapsed = std::cell::Cell::new(Duration::ZERO);
    let mut at_limit = Some(changed(folder.path(), "latest"));
    let (said, _) = gather(
        Fact::Heard,
        || elapsed.get(),
        |wait| {
            if let Some(file) = ready.next() {
                return Some(file);
            }
            if wait.is_zero() {
                return at_limit.take();
            }
            elapsed.set(elapsed.get() + wait);
            assert!(elapsed.get() <= stuck::LONG);
            Some(Fact::Heard)
        },
    );
    assert_eq!(elapsed.get(), stuck::LONG);
    assert!(matches!(said.last, Some(Fact::Settled { file, .. }) if file.ends_with("latest")));
}

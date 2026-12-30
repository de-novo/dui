//! Stops the openings of a page that is open, asks for more layouts than it may have, and ends for
//! that each time. With the same files the next page would only do the same.

use super::{
    Condition, Inner, LiveState, ended,
    follower::Found,
    missed::unchanged,
    page::say,
    repair::{Ended, has_changed},
};
use crate::{served_inputs::ServedInputs, silent_save::ProjectFiles};
use dui_ports::FollowEnd;
use serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// How often the files of the project are looked at while no page is open.
const LOOK: Duration = Duration::from_secs(1);
/// How soon it is noticed that another page heard something, or that nobody waits any more.
const CHECK: Duration = Duration::from_millis(200);

/// A picture with what is known of its making.
pub(super) type Drawn = (Arc<[u8]>, Value);

/// The end of the page before the present one, when that was open and could not stay open.
pub(super) struct SameEnd {
    reason: String,
    loaded: ServedInputs,
    /// The files of the project since then. A server can write each document anew, and then its text
    /// tells nothing of a save.
    files: Option<ProjectFiles>,
    /// Its last picture, when that is a later one than the one it opened with.
    later: Option<Drawn>,
}

impl SameEnd {
    /// Nothing for a page that ended in any other way, or for a reason that nobody knows.
    pub(super) fn of(
        inner: &Inner,
        screen: &str,
        found: &Found,
        end: &Result<FollowEnd, String>,
    ) -> Option<Self> {
        if !found.was_open || !matches!(end, Ok(FollowEnd::Renewed)) {
            return None;
        }
        let reason = found.refused.clone().or_else(|| found.refuted.clone())?;
        let state = inner.lock()?;
        let loaded = found.last.as_ref().map(|last| last.loaded.clone());
        let loaded = loaded.unwrap_or_else(|| state.screens.loaded(screen));
        let later = found.drew_later.then(|| state.screens.drawn(screen));
        drop(state);
        Some(Self {
            reason,
            loaded,
            files: ProjectFiles::open(&inner.source.session.source_root()),
            later: later.flatten(),
        })
    }

    /// After a page that ended like the one `before` it, with the same files: says so and waits for
    /// a change. False when another page can do better at once.
    pub(super) fn stops(
        &self,
        inner: &Inner,
        screen: &str,
        before: Option<Self>,
        cancel: &Arc<AtomicBool>,
    ) -> bool {
        let Some(mut before) = before.filter(|before| before.reason == self.reason) else {
            return false;
        };
        say(inner, screen, Condition::Loading, cancel);
        let mut loaded = self.loaded.clone();
        loaded.append(&mut before.loaded);
        // A save can have come since either of them read the files.
        let may_ask = || inner.wait_for_quiet(&|| !ended(cancel));
        let asking = inner.common.asking.begin();
        let now = unchanged(&inner.common.origin, &loaded, &may_ask);
        drop(asking);
        let Some(now) = now else {
            return false;
        };
        if before.files.as_mut().is_some_and(ProjectFiles::has_save) {
            return false;
        }
        let reason = cannot_stay_open(&self.reason);
        inner.change(cancel, |state| {
            let revision = state.revision;
            // The page before came further than this one.
            if let Some(picture) = before.later.take().filter(|_| self.later.is_none()) {
                state.screens.show_late(screen, picture, revision);
            }
            let failed = Condition::Failed(reason);
            state.screens.set_condition(screen, failed, revision);
        });
        wait(inner, screen, now, before.files, cancel);
        say(inner, screen, Condition::Loading, cancel);
        inner.change(cancel, LiveState::server_spoke);
        true
    }
}

pub(super) fn cannot_stay_open(reason: &str) -> String {
    format!("the page cannot be kept open: {reason}; it is opened again after a change")
}

/// Waits until one of `files` is saved, or until another open page hears something new. While no page
/// is open, nothing asks the server: it can tell each question to the pages that the developer has
/// open. Without `files` nobody sees a save, so the server is asked for the scripts and stylesheets in
/// `loaded`, more rarely with time.
fn wait(
    inner: &Inner,
    screen: &str,
    loaded: ServedInputs,
    files: Option<ProjectFiles>,
    cancel: &AtomicBool,
) {
    let news = || inner.common.news.load(Ordering::SeqCst);
    let before = news();
    let rests = || !ended(cancel) && news() == before;
    let Some(mut files) = files else {
        let page = Ended::without_documents(loaded);
        if page.loaded.is_empty() {
            while rests() {
                thread::sleep(CHECK);
            }
        } else {
            has_changed(inner, screen, &page, &rests);
        }
        return;
    };
    let mut looked = Instant::now();
    while rests() {
        thread::sleep(CHECK);
        if looked.elapsed() >= LOOK {
            if files.has_save() {
                return;
            }
            looked = Instant::now();
        }
    }
}

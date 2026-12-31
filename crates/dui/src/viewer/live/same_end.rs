//! Stops the openings of a page that is open, asks for more layouts than it may have, and ends for
//! that each time. With the same files the next page would only do the same.

use super::{
    Condition, Inner, LiveState,
    asking::TRAIL,
    ended,
    follower::Found,
    missed::unchanged,
    page::{Retries, say},
    repair::{Ended, has_changed},
};
use crate::{served_inputs::ServedInputs, served_page::MissingPage, silent_save::ProjectFiles};
use dui_ports::FollowEnd;
use serde_json::Value;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// How often the files of the project are looked at while no page is open.
const LOOK: Duration = Duration::from_secs(1);
/// How soon it is noticed that another page heard something, or that nobody waits any more.
const CHECK: Duration = Duration::from_millis(200);
/// How long after a look that found no change the next one comes, at first and at most. A server can
/// say something new for each question, and then every look asks for another one.
const LOOK_PAUSES: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(16)];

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
    /// The page that the server does not have, when this one was in its place.
    missing: Option<MissingPage>,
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
            missing: found.missing.clone(),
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
        // What an open page hears during the question below can be an answer to it, and more.
        let heard = Heard::by_now(inner);
        let pending = inner
            .lock()
            .and_then(|state| Some((state.turns.asked()?, state.save_count)));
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
        let pending = pending.map(|(words, saves)| {
            Arc::new(super::rest::Checked {
                words,
                saves,
                inputs: now.checked,
            })
        });
        if !super::rest::before_stop(inner, cancel, pending.as_ref()) {
            return false;
        }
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
        let missing = self.missing.as_ref();
        wait(
            inner,
            screen,
            now.stable,
            before.files,
            missing,
            heard,
            cancel,
        );
        drop(pending);
        say(inner, screen, Condition::Loading, cancel);
        inner.change(cancel, LiveState::server_spoke);
        true
    }
}

pub(super) fn cannot_stay_open(reason: &str) -> String {
    format!("the page cannot be kept open: {reason}; it is opened again after a change")
}

/// What the open pages of all sizes heard so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Heard {
    news: u64,
    unsure: u64,
    repeated: u64,
}

impl Heard {
    fn by_now(inner: &Inner) -> Self {
        let count = |counter: &AtomicU64| counter.load(Ordering::SeqCst);
        Self {
            news: count(&inner.common.news),
            unsure: count(&inner.common.unsure),
            repeated: count(&inner.common.repeated),
        }
    }
}

/// The looks for a change behind words that can be answers to dui.
struct Looks {
    heard: Heard,
    pause: Duration,
    /// When the next one may come; at once for the first one.
    next: Option<Instant>,
}

impl Looks {
    fn after(heard: Heard) -> Self {
        Self {
            heard,
            pause: Duration::ZERO,
            next: None,
        }
    }

    fn is_due(&self, heard: Heard, now: Instant) -> bool {
        (heard.unsure, heard.repeated) != (self.heard.unsure, self.heard.repeated)
            && self.next.is_none_or(|next| now >= next)
    }

    /// A look that found no change ended at `now`. Something new that came since it `began` asks for
    /// another one: it can be about a file that was answered before. What the server only repeats to
    /// the look does not.
    fn end(&mut self, began: Heard, heard: Heard, now: Instant) {
        self.heard.unsure = began.unsure;
        self.heard.repeated = heard.repeated;
        let [first, longest] = LOOK_PAUSES;
        self.pause = (self.pause * 2).clamp(first, longest);
        self.next = Some(now + self.pause);
    }
}

/// Waits until one of `files` is saved, or until another open page hears something new. While no page
/// is open, no clock asks the server: it can tell each question to the pages that the developer has
/// open. Without `files` nobody sees a save, so the server is asked for the scripts and stylesheets in
/// `loaded`, more rarely with time. A change can hide behind what another page hears while dui asks,
/// and behind what the server repeats. So dui asks for all of `loaded` again, and more rarely while
/// the server says something new to that. It also asks for a `missing` page for about a minute, as
/// long as for any other one that the server does not have.
fn wait(
    inner: &Inner,
    screen: &str,
    loaded: ServedInputs,
    files: Option<ProjectFiles>,
    missing: Option<&MissingPage>,
    heard: Heard,
    cancel: &AtomicBool,
) {
    let looks = Mutex::new(Looks::after(heard));
    let retries = Mutex::new(Retries::new(Instant::now(), inner.news()));
    let is_undisturbed = || !ended(cancel) && Heard::by_now(inner).news == heard.news;
    let everything = loaded.clone();
    let is_same = || {
        let may_ask = || inner.wait_for_quiet(&is_undisturbed);
        let _asking = inner.common.asking.begin();
        unchanged(&inner.common.origin, &everything, &may_ask).is_some()
    };
    let rests = || {
        // Another thread that asks looks already.
        if let Ok(mut looks) = looks.try_lock() {
            let began = Heard::by_now(inner);
            if looks.is_due(began, Instant::now()) {
                if !is_same() {
                    return false;
                }
                let answered = Instant::now();
                while is_undisturbed() && answered.elapsed() < TRAIL {
                    thread::sleep(CHECK);
                }
                looks.end(began, Heard::by_now(inner), answered);
            }
        }
        if let Some(missing) = missing
            && let Ok(mut retries) = retries.try_lock()
            && retries.find(inner, missing, cancel)
        {
            return false;
        }
        is_undisturbed()
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// How many seconds after the first look the others come in the next minute, when the open pages
    /// hear `during` each look what is added to what they heard.
    fn looks(during: impl Fn(&mut Heard)) -> Vec<u64> {
        let start = Instant::now();
        let mut heard = Heard::default();
        let mut looks = Looks::after(heard);
        assert!(!looks.is_due(heard, start), "nobody heard anything");
        heard.unsure += 1;
        let seconds = (0..60).filter(|second| {
            let now = start + Duration::from_secs(*second);
            let is_due = looks.is_due(heard, now);
            if is_due {
                let began = heard;
                during(&mut heard);
                looks.end(began, heard, now);
            }
            is_due
        });
        seconds.collect()
    }

    #[test]
    fn a_server_that_says_something_new_for_each_question_is_asked_more_and_more_rarely() {
        assert_eq!(looks(|heard| heard.unsure += 1), [0, 1, 3, 7, 15, 31, 47]);
    }

    #[test]
    fn what_the_server_repeats_for_a_question_asks_for_no_other_one() {
        assert_eq!(looks(|heard| heard.repeated += 1), [0]);
        assert_eq!(looks(|_| ()), [0]);
    }
}

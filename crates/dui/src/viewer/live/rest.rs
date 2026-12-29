//! Loads the screens that are not shown: first all of them, later those that a change reaches.

use super::{Cancel, Inner, LiveState, ended, kept::Job, page};
use crate::{
    served_changes::ServedChanges,
    served_inputs::{ServedInputs, confirmed},
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Each loading page takes up to 0.4 GB, beside the 0.5 GB of the one that stays open. The sizes
/// share them, and each has one at least.
const LOADERS: usize = 2;
/// How soon ended work is noticed.
const CANCELLATION_CHECK: Duration = Duration::from_millis(200);
/// How long the server is left alone after a look at all screens that found nothing new, at first
/// and at most. The look itself can be what it speaks of.
const ECHO_PAUSES: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(1)];

/// The screens that load now. A change that reaches one of them ends its loading.
pub(super) type Taken = BTreeMap<String, Cancel>;

pub(super) fn start(inner: &Arc<Inner>, cancel: &Arc<AtomicBool>) {
    for loader in 0..LOADERS {
        let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
        thread::spawn(move || while load_next(&inner, loader, &cancel) {});
    }
    let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
    thread::spawn(move || {
        let mut changes = ServedChanges::with(&inner.texts);
        let mut pause = Duration::ZERO;
        while let Some(words) = next_words(&inner, &cancel, Instant::now() + pause) {
            let started = Instant::now();
            let found_news = look_at_all(&inner, &cancel, &mut changes, words);
            pause = pause_after(pause, found_news);
            inner.change(&cancel, |state| state.turns.look(words, started));
        }
    });
}

/// Waits until `ready` finds something; nothing when the work ended.
fn wait_for<T>(
    inner: &Inner,
    cancel: &AtomicBool,
    mut ready: impl FnMut(&mut LiveState) -> Option<T>,
) -> Option<T> {
    let mut state = inner.lock()?;
    loop {
        if ended(cancel) {
            return None;
        }
        if let Some(found) = ready(&mut state) {
            return Some(found);
        }
        state = wait(inner, state)?;
    }
}

fn wait<'a>(
    inner: &'a Inner,
    state: MutexGuard<'a, LiveState>,
) -> Option<MutexGuard<'a, LiveState>> {
    let waited = inner.changed.wait_timeout(state, CANCELLATION_CHECK);
    waited.ok().map(|(state, _)| state)
}

/// The words that nobody looked at all screens for, not before `earliest`. Until they come, new
/// screens get the place of others.
fn next_words(inner: &Inner, cancel: &AtomicBool, earliest: Instant) -> Option<u64> {
    wait_for(inner, cancel, |state| {
        make_way(inner, state);
        let now = Instant::now();
        state.turns.due(now).filter(|_| now >= earliest)
    })
}

/// Ends the loading of one screen when somebody waits for a new one and none is free to load it.
pub(super) fn make_way(inner: &Inner, state: &mut LiveState) {
    let taken = &mut state.taken;
    taken.retain(|name, _| state.screens.contains(name));
    let is_full = taken.len() >= loaders(inner.common.sizes.load(Ordering::SeqCst));
    if is_full
        && let Some(screen) = state
            .screens
            .giving_way(&state.shown, taken, state.checking_routes)
    {
        taken.remove(&screen);
    }
}

/// Whether the shown screen has had its turn.
fn may_load(state: &LiveState) -> bool {
    state.turns.are_free(Instant::now()) && !state.screens.is_loading(&state.shown)
}

/// How long to leave the server alone after a look that `found_news` or not.
fn pause_after(last: Duration, found_news: bool) -> Duration {
    let [first, longest] = ECHO_PAUSES;
    if found_news {
        Duration::ZERO
    } else {
        (last * 2).clamp(first, longest)
    }
}

/// Finds out which screens the server answers differently for by now. False when it answers all as
/// it did at the last look.
fn look_at_all(
    inner: &Inner,
    cancel: &AtomicBool,
    changes: &mut ServedChanges,
    words: u64,
) -> bool {
    let Some((shown, recorded, sheets, before)) = inner.lock().map(|state| {
        let recorded = state.screens.recorded();
        let before = state.answers.clone();
        (state.shown.clone(), recorded, state.sheets.clone(), before)
    }) else {
        return false;
    };
    // An existing picture can wait for a fresh load. A new route gets
    // its first picture even during a burst. Check what it read at completion.
    let make_room = |now: &ServedInputs| {
        if differs(&before, now)
            && let Some(mut state) = inner.lock()
        {
            let state = &mut *state;
            state
                .taken
                .retain(|name, _| state.screens.first_load(name).is_some());
        }
    };
    let origin = &inner.common.origin;
    let Some(answers) = changes.look(origin, &recorded, &sheets, make_room) else {
        inner.change(cancel, |state| state.screens.server_gone(state.revision));
        // It can come back at any time.
        return true;
    };
    let mut found_news = false;
    inner.change(cancel, |state| {
        // The next check includes the newly recorded inputs. Applying an
        // earlier partial result could declare a stale first picture current.
        if !state.turns.covers_loads(words) {
            found_news = true;
            return;
        }
        // What a screen loaded since the last look was asked for the first time now.
        found_news = differs(&state.answers, &answers.now);
        state.screens.compare(&shown, &answers, state.revision);
        state.answers = answers.now;
    });
    found_news
}

fn differs(before: &ServedInputs, now: &ServedInputs) -> bool {
    before
        .iter()
        .any(|(input, answer)| now.get(input).is_some_and(|new| new != answer))
}

/// How many screens may load at once in each of so many sizes.
fn loaders(sizes: usize) -> usize {
    (LOADERS / sizes.max(1)).max(1)
}

/// Draws the next waiting screen, after the shown one had its turn. A new one is drawn beside it:
/// somebody waits for both. False when the work ended.
fn load_next(inner: &Inner, loader: usize, cancel: &AtomicBool) -> bool {
    let next = wait_for(inner, cancel, |state| {
        let waits = loader >= loaders(inner.common.sizes.load(Ordering::SeqCst));
        if waits || state.paused {
            return None;
        }
        let (screen, job) = {
            let is_busy = state.checking_routes || !may_load(state);
            let screens = &state.screens;
            screens.next(&state.shown, &state.answers, &state.taken, is_busy)?
        };
        let mine = Cancel::new();
        let flag = Arc::clone(&mine.0);
        state.taken.insert(screen.clone(), mine);
        let first = state.screens.first_load(&screen);
        Some((screen, job, flag, first, state.last_word))
    });
    let Some((screen, job, flag, first, last_word)) = next else {
        // Ends the loading that other loaders still do for it.
        if let Some(mut state) = inner.lock() {
            state.taken.clear();
        }
        return false;
    };
    let is_shown = |state: &LiveState| state.shown == screen;
    match job {
        Job::Restyle(page, swaps) => {
            let picture = page.restyled(&swaps);
            inner.change(&flag, |state| {
                state.taken.remove(&screen);
                if !is_shown(state) {
                    let revision = state.revision;
                    state.screens.restyled(&screen, picture, revision);
                }
            });
        }
        Job::Load => {
            let outcome = page::load(inner, &screen, &flag);
            inner.change(&flag, |state| {
                state.taken.remove(&screen);
                if is_shown(state)
                    || !state.screens.contains(&screen)
                    || first != state.screens.first_load(&screen)
                {
                    return;
                }
                let revision = state.revision;
                let newer = differs(&state.answers, &outcome.inputs);
                let overlaps_save = state.last_word != last_word;
                let unchecked = overlaps_save
                    && (state.turns.asked().is_some()
                        || !confirmed(&outcome.inputs, &state.answers));
                let recheck = outcome.picture.is_ok() && (unchecked || first.is_some() && newer);
                let lost = state.screens.finish(&screen, outcome, revision);
                if recheck && lost.is_none() {
                    // A picture made from different inputs must never be
                    // reported as current before the server confirms them.
                    state
                        .screens
                        .set_condition(&screen, super::Condition::Loading, revision);
                    state.turns.confirm_load();
                } else if newer || !state.screens.is_any_loading() {
                    // The last load can introduce new addresses even without a save.
                    state.turns.ask();
                }
                // Only the page that stays open hears the server.
                state.screens.take_echo();
            });
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_share_the_loaders_and_each_has_one() {
        assert_eq!([1, 2, 3].map(loaders), [LOADERS, 1, 1]);
        // No size is counted while the first one starts.
        assert_eq!(loaders(0), LOADERS);
    }

    #[test]
    fn words_that_bring_nothing_new_are_followed_more_and_more_rarely() {
        let mut pause = Duration::ZERO;
        let pauses = [false, false, false, false, true, false].map(|found_news| {
            pause = pause_after(pause, found_news);
            pause.as_millis()
        });
        assert_eq!(pauses, [250, 500, 1000, 1000, 0, 250]);
    }
}

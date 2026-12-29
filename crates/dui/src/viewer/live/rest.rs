//! Loads the screens that are not shown: first all of them, later those that a change reaches.

use super::{
    Cancel, Inner, LiveState, ended,
    kept::Job,
    page,
    screens::{Room, Screens},
};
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

/// The screens that load now. A change ends the loading of those that have a picture already.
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

/// Which screens may load, beside those that somebody added.
fn room(state: &LiveState) -> Room {
    if state.checking_routes {
        return Room::Added;
    }
    if may_load(state) {
        return Room::All {
            first_pictures: state.first_pictures,
        };
    }
    // The first picture of the shown screen has the machine for itself.
    let is_late = state.turns.are_kept_waiting(Instant::now())
        && state.taken.is_empty()
        && state.screens.has_picture(&state.shown);
    if is_late {
        Room::FirstPictures
    } else {
        Room::Added
    }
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
    // An existing picture can wait for a fresh load. A screen without one gets
    // it even during a burst. Check what it read at completion.
    let make_room = |now: &ServedInputs| {
        if differs(&before, now)
            && let Some(mut state) = inner.lock()
        {
            let state = &mut *state;
            state
                .taken
                .retain(|name, _| goes_on_beside_a_save(&state.screens, name));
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

/// Whether the load of `name` goes on when the server has something else by then.
fn goes_on_beside_a_save(screens: &Screens, name: &str) -> bool {
    screens.first_load(name).is_some() || screens.waits_for_its_first_picture(name)
}

fn differs(before: &ServedInputs, now: &ServedInputs) -> bool {
    before
        .iter()
        .any(|(input, answer)| now.get(input).is_some_and(|new| new != answer))
}

/// Whether a save can have come while a page loaded `inputs`, since the news before were
/// `last_news`, and no look at all screens confirmed them after it. An echo is no save: each load
/// beside one would ask for a look, which makes the server speak again.
fn is_unchecked(state: &LiveState, last_news: Option<Instant>, inputs: &ServedInputs) -> bool {
    state.may_have_saved_since(last_news)
        && (state.turns.asked().is_some() || !confirmed(inputs, &state.answers))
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
            let screens = &state.screens;
            screens.next(&state.shown, &state.answers, &state.taken, room(state))?
        };
        let mine = Cancel::new();
        let flag = Arc::clone(&mine.0);
        state.taken.insert(screen.clone(), mine);
        let first = state.screens.first_load(&screen);
        let goes_on = goes_on_beside_a_save(&state.screens, &screen);
        if matches!(job, Job::Load) {
            state.first_pictures = !goes_on;
        }
        Some((screen, job, flag, first, goes_on, state.last_news))
    });
    let Some((screen, job, flag, first, goes_on, last_news)) = next else {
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
                let unchecked = is_unchecked(state, last_news, &outcome.inputs);
                let recheck = outcome.picture.is_ok() && (unchecked || goes_on && newer);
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
    use super::{
        super::{Openness, Outcome},
        *,
    };
    use crate::{served_changes::ServedAnswers, served_inputs::ServedFacts};
    use serde_json::json;

    const BROKEN: &str = "/bad.js does not compile";

    fn inputs(url: &str, sha256: Option<&str>) -> ServedInputs {
        let input = json!({"url": url, "destination": "script", "sha256": sha256});
        ServedFacts::of(&json!({"served": {"inputs": [input]}})).inputs
    }

    /// The open page of the shown screen came to this error again, or for the first time.
    fn fail(state: &mut LiveState) {
        let outcome = Outcome {
            picture: Err(BROKEN.to_owned()),
            inputs: inputs("/bad.js", None),
            refused: Vec::new(),
            failed: Vec::new(),
            kept: None,
        };
        state.screens.finish("shown", outcome, 2);
        state.server_spoke();
    }

    /// A page listens to a server that refuses one file, and all screens were looked at.
    fn listening_while_a_file_is_broken() -> LiveState {
        let names = ["shown", "other"].map(str::to_owned).to_vec();
        let mut state = LiveState::new(names, 1);
        state.shown = "shown".to_owned();
        state.page = Openness::Listening;
        state.server_heard();
        fail(&mut state);
        let now = inputs("/bad.js", None);
        let answers = ServedAnswers::of(now.clone());
        state.screens.compare("shown", &answers, 3);
        state.answers = now;
        let words = state.turns.asked().expect("an error is news once");
        state.turns.look(words, Instant::now());
        state
    }

    #[test]
    fn a_load_beside_an_echo_asks_for_no_other_look() {
        let mut state = listening_while_a_file_is_broken();
        let before = state.last_news;
        // The look at all screens did not know this file.
        let loaded = inputs("/slow.js", Some("1"));
        assert!(!is_unchecked(&state, before, &loaded));
        for _ in 0..3 {
            state.server_heard();
            assert!(
                is_unchecked(&state, before, &loaded),
                "it can be a save as well"
            );
            fail(&mut state);
            assert_eq!(state.turns.asked(), None, "it was an echo");
            assert!(!is_unchecked(&state, before, &loaded));
        }
    }

    #[test]
    fn a_load_beside_a_save_is_checked_also_while_a_file_is_broken() {
        let mut state = listening_while_a_file_is_broken();
        let before = state.last_news;
        let loaded = inputs("/slow.js", Some("1"));
        state.server_heard();
        // The page came to something else than the error that was known.
        state.server_spoke();
        let words = state.turns.asked().expect("news");
        assert!(is_unchecked(&state, before, &loaded));
        state.turns.look(words, Instant::now());
        assert!(
            is_unchecked(&state, before, &loaded),
            "that look did not ask for it"
        );
        state.answers.extend(loaded.clone());
        assert!(!is_unchecked(&state, before, &loaded));
    }

    #[test]
    fn what_a_page_heard_before_it_ended_counts_as_a_save() {
        let mut state = listening_while_a_file_is_broken();
        let before = state.last_news;
        state.server_heard();
        assert!(state.page_ended());
        let loaded = inputs("/slow.js", Some("1"));
        assert!(is_unchecked(&state, before, &loaded));
    }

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

//! Loads the screens that are not shown: first all of them, later those that a change reaches.

use super::{Cancel, Inner, LiveState, ended, page, screens::Job};
use crate::{served_changes::ServedChanges, served_inputs::ServedInputs};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// Each loading page takes up to 0.4 GB, beside the 0.5 GB of the one that stays open. The sizes
/// share them, and each has one at least.
const LOADERS: usize = 2;
/// How soon ended work is noticed.
const CANCELLATION_CHECK: Duration = Duration::from_millis(200);

/// The screens that load now. A change that reaches one of them ends its loading.
type Taken = Mutex<BTreeMap<String, Cancel>>;

pub(super) fn start(inner: &Arc<Inner>, cancel: &Arc<AtomicBool>) {
    let taken = Arc::new(Taken::default());
    for loader in 0..LOADERS {
        let (inner, cancel, taken) = (Arc::clone(inner), Arc::clone(cancel), Arc::clone(&taken));
        thread::spawn(move || while load_next(&inner, loader, &cancel, &taken) {});
    }
    let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
    thread::spawn(move || {
        let mut heard = 0;
        let mut changes = ServedChanges::default();
        while let Some(words) = next_word(&inner, &cancel, heard) {
            heard = words;
            look_at_all(&inner, &cancel, &taken, &mut changes);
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

fn next_word(inner: &Inner, cancel: &AtomicBool, heard: u64) -> Option<u64> {
    wait_for(inner, cancel, |state| {
        (state.words > heard).then_some(state.words)
    })
}

/// Finds out which screens the server answers differently for by now.
fn look_at_all(inner: &Inner, cancel: &AtomicBool, taken: &Taken, changes: &mut ServedChanges) {
    let Some((shown, recorded, sheets)) = inner.lock().map(|state| {
        let recorded = state.screens.recorded();
        (state.shown.clone(), recorded, state.sheets.clone())
    }) else {
        return;
    };
    let Some(answers) = changes.look(&inner.common.origin, &recorded, &sheets) else {
        inner.change(cancel, |state| state.screens.server_gone(state.revision));
        return;
    };
    inner.change(cancel, |state| {
        if differs(&state.answers, &answers.now)
            && let Ok(mut taken) = taken.lock()
        {
            // What loads now may have read the old answers.
            taken.clear();
        }
        state.screens.compare(&shown, &answers, state.revision);
        state.answers = answers.now;
    });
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

/// Draws the next waiting screen, after the shown one had its turn. False when the work ended.
fn load_next(inner: &Inner, loader: usize, cancel: &AtomicBool, taken: &Taken) -> bool {
    let next = wait_for(inner, cancel, |state| {
        let waits = loader >= loaders(inner.common.sizes.load(Ordering::SeqCst));
        if waits || state.screens.is_loading(&state.shown) {
            return None;
        }
        let mut taken = taken.lock().ok()?;
        let (screen, job) = state.screens.next(&state.shown, &state.answers, &taken)?;
        let mine = Cancel::new();
        let flag = Arc::clone(&mine.0);
        taken.insert(screen.clone(), mine);
        Some((screen, job, flag))
    });
    let Some((screen, job, flag)) = next else {
        // Ends the loading that other loaders still do for it.
        if let Ok(mut taken) = taken.lock() {
            taken.clear();
        }
        return false;
    };
    let is_shown = |state: &LiveState| state.shown == screen;
    let forget = || {
        if let Ok(mut taken) = taken.lock() {
            taken.remove(&screen);
        }
    };
    match job {
        Job::Restyle(page, swaps) => {
            let picture = page.restyled(&swaps);
            inner.change(&flag, |state| {
                forget();
                if !is_shown(state) {
                    let revision = state.revision;
                    state.screens.restyled(&screen, picture, revision);
                }
            });
        }
        Job::Load => {
            let outcome = page::load(inner, &screen, &flag);
            inner.change(&flag, |state| {
                forget();
                if is_shown(state) {
                    return;
                }
                let revision = state.revision;
                let newer = differs(&state.answers, &outcome.inputs);
                state.screens.finish(&screen, outcome, revision);
                // Only the page that stays open hears the server.
                state.screens.take_echo();
                // It read something newer than the last look at all screens, or it was the last
                // one, and the texts that it loaded are not known yet.
                if newer || !state.screens.is_any_loading() {
                    state.words += 1;
                }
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
}

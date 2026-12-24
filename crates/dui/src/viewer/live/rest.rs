//! Loads the screens that are not shown: first all of them, later those that a change reaches.

use super::{Cancel, Inner, LiveState, ended, page};
use crate::served_inputs::{ServedInputs, answers_now};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
    thread,
    time::Duration,
};

/// Each loading page takes up to 0.4 GB, beside the 0.5 GB of the one that stays open.
const LOADERS: usize = 2;
/// How soon ended work is noticed.
const CANCELLATION_CHECK: Duration = Duration::from_millis(200);

/// The screens that load now. A change that reaches one of them ends its loading.
type Taken = Mutex<BTreeMap<String, Cancel>>;

pub(super) fn start(inner: &Arc<Inner>, cancel: &Arc<AtomicBool>) {
    let taken = Arc::new(Taken::default());
    for _ in 0..LOADERS {
        let (inner, cancel, taken) = (Arc::clone(inner), Arc::clone(cancel), Arc::clone(&taken));
        thread::spawn(move || while load_next(&inner, &cancel, &taken) {});
    }
    let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
    thread::spawn(move || {
        let mut heard = 0;
        while let Some(words) = next_word(&inner, &cancel, heard) {
            heard = words;
            look_at_all(&inner, &cancel, &taken);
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
fn look_at_all(inner: &Inner, cancel: &AtomicBool, taken: &Taken) {
    let Some((shown, loaded)) = inner.lock().and_then(|state| {
        let shown = state.shown.as_ref()?.screen.clone();
        let mut loaded = state.answers.clone();
        loaded.extend(state.screens.inputs(&shown));
        Some((shown, loaded))
    }) else {
        return;
    };
    let Some(now) = answers_now(&inner.origin, &loaded) else {
        inner.change(cancel, |state| state.screens.server_gone(state.revision));
        return;
    };
    inner.change(cancel, |state| {
        if differs(&state.answers, &now)
            && let Ok(mut taken) = taken.lock()
        {
            // What loads now may have read the old answers.
            taken.clear();
        }
        state.screens.compare(&shown, &now, state.revision);
        state.answers = now;
    });
}

fn differs(before: &ServedInputs, now: &ServedInputs) -> bool {
    before
        .iter()
        .any(|(input, answer)| now.get(input).is_some_and(|new| new != answer))
}

/// Loads the next waiting screen, after the shown one had its turn. False when the work ended.
fn load_next(inner: &Inner, cancel: &AtomicBool, taken: &Taken) -> bool {
    let next = wait_for(inner, cancel, |state| {
        let shown = state.shown.as_ref()?;
        if state.screens.is_loading(&shown.screen) {
            return None;
        }
        let mut taken = taken.lock().ok()?;
        let screen = state.screens.next(&shown.screen, &taken)?;
        let mine = Cancel::new();
        let flag = Arc::clone(&mine.0);
        taken.insert(screen.clone(), mine);
        Some((screen, flag, shown.frame.clone(), Arc::clone(&shown.source)))
    });
    let Some((screen, flag, frame, source)) = next else {
        // Ends the loading that other loaders still do for it.
        if let Ok(mut taken) = taken.lock() {
            taken.clear();
        }
        return false;
    };
    let outcome = page::load(&inner.origin, &source, &frame, &screen, &flag);
    inner.change(&flag, |state| {
        if let Ok(mut taken) = taken.lock() {
            taken.remove(&screen);
        }
        if state
            .shown
            .as_ref()
            .is_some_and(|shown| shown.screen == screen)
        {
            return;
        }
        if differs(&state.answers, &outcome.inputs) {
            // It read something newer than the last look at all screens.
            state.words += 1;
        }
        let revision = state.revision;
        state.screens.finish(&screen, outcome, revision);
    });
    true
}

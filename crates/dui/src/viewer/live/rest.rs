//! Loads the screens that are not shown: first all of them, later those that a change reaches.

use super::{Cancel, Inner, LiveState, Openness, Outcome, ended, kept::Job, page, screens::Room};
use crate::{
    served_changes::{Recorded, ServedAnswers, ServedChanges},
    served_inputs::{ServedInput, ServedInputs, confirmed},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, MutexGuard, Weak,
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

/// How long after its first answer a document is asked for again before its screen is drawn without a
/// save: a clock with seconds gives two answers in a row the same time.
const CLOCK_MOVES: Duration = Duration::from_millis(1100);

/// The screens that load now. A change that reaches one of them ends its loading.
pub(super) type Taken = BTreeMap<String, Cancel>;

pub(super) fn start(inner: &Arc<Inner>, cancel: &Arc<AtomicBool>) {
    for loader in 0..LOADERS {
        let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
        thread::spawn(move || while load_next(&inner, loader, &cancel) {});
    }
    let (inner, cancel) = (Arc::clone(inner), Arc::clone(cancel));
    thread::spawn(move || {
        // A look asks for many documents, and a save can come between two of them.
        let may_ask = || inner.wait_for_quiet(&|| !ended(&cancel));
        let mut changes = ServedChanges::with(&inner.texts, &may_ask);
        let mut pause = Duration::ZERO;
        while let Some(words) = next_words(&inner, &cancel, Instant::now() + pause) {
            if !inner.quiet.may_ask() {
                continue;
            }
            let _asking = inner.common.asking.begin();
            let Some((started, found_news)) = look_at_all(&inner, &cancel, &mut changes, words)
            else {
                pause = Duration::ZERO;
                continue;
            };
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
        // Until the shown page has asked for its update, a look would take that away.
        let takes_it_in = inner.quiet.applies() && state.turns.takes_in(now);
        let is_free = now >= earliest && inner.quiet.is_quiet() && !takes_it_in;
        let words = due(state, now).filter(|_| is_free)?;
        state.turns.begin_look();
        Some(words)
    })
}

/// The same at `now`, also before the server may be asked.
fn due(state: &LiveState, now: Instant) -> Option<u64> {
    if waits_for_selection(state, now) {
        return None;
    }
    state.turns.due(now, others_load(state))
}

pub(super) fn others_load(state: &LiveState) -> bool {
    state.taken.keys().any(|name| name != &state.shown)
        || state.screens.is_other_loading(&state.shown)
}

/// When a background load becomes the shown page, its result will be ignored.
/// Only work for a different screen can need this check before the page listens.
fn waits_for_selection(state: &LiveState, now: Instant) -> bool {
    state.turns.waits_for_selection(now) && !others_load(state)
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

/// Only the answers obtained by this page, before the next save, can stand
/// in for an outstanding check. Failed and retained pictures may use other files.
pub(super) struct Checked {
    pub(super) words: u64,
    pub(super) saves: u64,
    pub(super) inputs: BTreeSet<ServedInput>,
}

/// The single background reader can already hold a copy of the page's inputs.
/// Its ticket expires even on an error or if the reader exits.
#[derive(Default)]
pub(super) struct Looks {
    reading: Weak<()>,
    checked: Weak<Checked>,
}

impl Looks {
    pub(super) fn is_reading(&self) -> bool {
        self.reading.strong_count() != 0
    }

    fn reading(&mut self) -> Arc<()> {
        let ticket = Arc::new(());
        self.reading = Arc::downgrade(&ticket);
        ticket
    }

    fn checked(&mut self, pending: Option<&Arc<Checked>>) -> Weak<()> {
        self.checked = pending.map(Arc::downgrade).unwrap_or_default();
        self.reading.clone()
    }
}

/// The page has just checked its own files. Leave them to the page for the pending
/// request, and finish only the read that already copied them. A queued request
/// need not have a running reader yet. New words still get their own check.
pub(super) fn before_stop(
    inner: &Inner,
    cancel: &AtomicBool,
    pending: Option<&Arc<Checked>>,
) -> bool {
    let Some(mut state) = inner.lock() else {
        return false;
    };
    if ended(cancel) {
        return false;
    }
    let reading = state.looks.checked(pending);
    drop(state);
    wait_for(inner, cancel, |_| reading.upgrade().is_none().then_some(())).is_some()
}

/// Recheck the selection under the lock that protects the input snapshot.
/// An overtaken reader must return to selection without acknowledging a word
/// or delaying the next check.
/// Date the check with the copy. A new scan can cover a save while the
/// selected reader is still waiting for the lock.
fn recorded(state: &LiveState, words: u64) -> Option<(Instant, Recorded)> {
    let asked = state.turns.asked();
    if state.turns.waits_for_files()
        || asked.is_some_and(|latest| latest != words)
        || waits_for_selection(state, Instant::now())
    {
        return None;
    }
    let checked = state
        .looks
        .checked
        .upgrade()
        .filter(|last| asked == Some(last.words) && last.saves == state.save_count);
    let confirming = state.page != Openness::Listening
        && state.screens.has_failed(&state.shown)
        && state.turns.is_confirming();
    let inputs = state.screens.recorded(|name, input| {
        name == state.shown
            && (confirming
                || checked
                    .as_ref()
                    .is_some_and(|last| last.inputs.contains(input)))
    });
    Some((Instant::now(), inputs))
}

/// When the reader took the inputs and whether any answers changed. If a
/// selection overtook the reader, return None so the next check can start.
fn look_at_all(
    inner: &Inner,
    cancel: &AtomicBool,
    changes: &mut ServedChanges<'_>,
    words: u64,
) -> Option<(Instant, bool)> {
    let generation = |state: &LiveState| (state.save_count, state.saves, state.turns.news());
    let (selection, snapshot, started, recorded, sheets, before, reading) = {
        let mut state = inner.lock()?;
        let (started, recorded) = recorded(&state, words)?;
        (
            Selection(state.foreground.clone()),
            generation(&state),
            started,
            recorded,
            state.sheets.clone(),
            state.answers.clone(),
            state.looks.reading(),
        )
    };
    // An existing picture can wait for a fresh load. Any new screen gets
    // its first picture even during a burst. Check what it read at completion.
    let mut answered = Instant::now();
    let make_room = |now: &ServedInputs| {
        answered = Instant::now();
        if differs(&before, now)
            && let Some(mut state) = inner.lock()
        {
            selection.make_room(&mut state);
        }
    };
    let origin = &inner.common.origin;
    let mut answers = changes.look(origin, &recorded, &sheets, make_room);
    let first = answers
        .as_mut()
        .map(|reply| std::mem::take(&mut reply.first));
    let applies = |state: &LiveState| {
        !state.paused
            && selection.0.ptr_eq(&state.foreground)
            && generation(state) == snapshot
            && state.turns.covers_loads(words)
    };
    let mut unsaved = BTreeSet::new();
    let mut result = None;
    inner.change(cancel, |state| {
        // Wake a page waiting in before_stop even when we discard the reply.
        drop(reading);
        result = selection.finish(state, answers, words);
        if first.is_some() && applies(state) {
            unsaved = state.screens.changed_unsaved(&state.shown);
        } else {
            state.screens.abandon_checks(state.revision);
        }
    });
    let found_news = result?;
    if let Some(first) = first
        && !unsaved.is_empty()
        && wait_until(answered + CLOCK_MOVES, cancel)
    {
        // Only ask for documents still needed by a background screen.
        {
            let state = inner.lock()?;
            if applies(&state) {
                let current = state.screens.changed_unsaved(&state.shown);
                unsaved.retain(|document| current.contains(document));
            } else {
                unsaved.clear();
            }
        }
        let changed = (!unsaved.is_empty())
            .then(|| changes.still_changed(origin, unsaved, &first))
            .flatten();
        inner.change(cancel, |state| {
            if let Some(changed) = changed.filter(|_| applies(state)) {
                state
                    .screens
                    .draw_unsaved(&state.shown, &changed, state.revision);
            } else {
                state.screens.abandon_checks(state.revision);
            }
        });
        if !selection.0.ptr_eq(&inner.lock()?.foreground) {
            return None;
        }
    }
    Some((started, found_news))
}

/// False when the work ended before `time`.
fn wait_until(time: Instant, cancel: &AtomicBool) -> bool {
    while !ended(cancel) {
        let left = time.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        thread::sleep(left.min(CANCELLATION_CHECK));
    }
    false
}

/// The same screen can be selected again while the server answers. Each opening
/// has its own cancellation flag. Keeping a weak reference identifies the opening
/// without keeping it alive. A switch already requested a fresh comparison.
struct Selection(Weak<AtomicBool>);

impl Selection {
    fn make_room(&self, state: &mut LiveState) {
        if self.0.ptr_eq(&state.foreground) {
            keep_first_loads(state);
        }
    }

    fn finish(
        &self,
        state: &mut LiveState,
        answers: Option<ServedAnswers>,
        words: u64,
    ) -> Option<bool> {
        if !self.0.ptr_eq(&state.foreground) {
            return None;
        }
        let Some(answers) = answers else {
            state.screens.server_gone(state.revision);
            return Some(true);
        };
        Some(take_answers(state, answers, words))
    }
}

fn keep_first_loads(state: &mut LiveState) {
    state
        .taken
        .retain(|name, _| name != &state.shown && state.screens.keep_first_load(name));
}

/// Takes in what the server `answers` for all screens. Whether some of it is another answer than at
/// the last look, or the look did not cover all.
fn take_answers(state: &mut LiveState, answers: ServedAnswers, words: u64) -> bool {
    // The next check includes the newly recorded inputs. Applying an
    // earlier partial result could declare a stale first picture current.
    if !state.turns.covers_loads(words) {
        return true;
    }
    // What a screen loaded since the last look was asked for the first time now.
    let found_news = differs(&state.answers, &answers.now);
    let news = state.turns.news();
    let given = state.turns.answers();
    let shown = &state.shown;
    state.screens.try_again(shown, news, given, state.revision);
    state.screens.compare(shown, &answers, state.revision);
    state.answers = answers.now;
    found_news
}

/// Whether something that was asked for `before` has another answer `now`.
pub(super) fn differs(before: &ServedInputs, now: &ServedInputs) -> bool {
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
        if waits || state.paused || !inner.quiet.is_quiet() {
            return None;
        }
        take_turn(state)
    });
    let Some(Turn {
        screen,
        job,
        flag,
        first,
        first_picture_at,
        last_news,
        signals,
    }) = next
    else {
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
        // Somebody saved a file just now. Another screen can be more important after that.
        Job::Load if !inner.quiet.may_ask() => {
            inner.change(&flag, |state| {
                state.taken.remove(&screen);
            });
        }
        Job::Load => {
            {
                let Some(mut state) = inner.lock() else {
                    return false;
                };
                if !begin_load(&mut state, &screen, &flag, signals) {
                    return true;
                }
            }
            let asking = inner.common.asking.begin();
            let mut outcome = page::load(inner, &screen, &flag);
            drop(asking);
            inner.learn(&outcome.inputs);
            let document = outcome.document.take();
            inner.change(&flag, |state| {
                if let Some(document) = document {
                    inner.texts.keep_loaded(document);
                }
                state.taken.remove(&screen);
                if is_shown(state)
                    || !state.screens.contains(&screen)
                    || first != state.screens.first_load(&screen)
                {
                    return;
                }
                take_load(state, &screen, outcome, first_picture_at, last_news);
            });
        }
    }
    true
}

/// The work for one screen, and what was known when it began.
struct Turn {
    screen: String,
    job: Job,
    flag: Arc<AtomicBool>,
    first: Option<u64>,
    // The save count at the start of a first picture. A file can change
    // while it loads without any news from the server.
    first_picture_at: Option<u64>,
    last_news: Option<Instant>,
    signals: (u64, u64),
}

/// Count only a load that passed the file check and still owns its turn.
/// New signals during the check must remain newer than this attempt.
fn begin_load(
    state: &mut LiveState,
    screen: &str,
    flag: &AtomicBool,
    (news, answers): (u64, u64),
) -> bool {
    if ended(flag) {
        return false;
    }
    state.screens.tries(screen, news, answers);
    true
}

/// Gives the most important waiting screen its turn.
fn take_turn(state: &mut LiveState) -> Option<Turn> {
    let screens = &state.screens;
    let room = if state.checking_routes {
        Room::Added
    } else if may_load(state) {
        Room::All {
            first_pictures: state.first_pictures,
        }
    } else if state.taken.is_empty()
        && screens.can_share_loader(&state.shown)
        && state.turns.are_kept_waiting(Instant::now())
    {
        Room::FirstPictures
    } else {
        Room::Added
    };
    let (screen, job) = screens.next(&state.shown, &state.answers, &state.taken, room)?;
    let mine = Cancel::new();
    let flag = Arc::clone(&mine.0);
    state.taken.insert(screen.clone(), mine);
    let first = state.screens.first_load(&screen);
    let first_picture = screens.keep_first_load(&screen);
    if matches!(job, Job::Load) {
        state.first_pictures = !first_picture;
    }
    let signals = (state.turns.news(), state.turns.answers());
    state.turns.begin_load();
    Some(Turn {
        signals,
        screen,
        job,
        flag,
        first,
        first_picture_at: first_picture.then_some(state.save_count),
        last_news: state.last_news,
    })
}

/// Takes in what the load of `screen` came to, which began when the last news were `last_news`.
fn take_load(
    state: &mut LiveState,
    screen: &str,
    outcome: Outcome,
    first_picture_at: Option<u64>,
    last_news: Option<Instant>,
) {
    if first_picture_at.is_some() && state.screens.has_first_picture(screen) {
        return;
    }
    let revision = state.revision;
    let newer = differs(&state.answers, &outcome.inputs);
    let unchecked = is_unchecked(state, last_news, &outcome.inputs);
    let provisional = first_picture_at.is_some_and(|saves| {
        saves != state.save_count || newer || state.turns.awaits_confirmation()
    });
    let recheck = outcome.picture.is_ok() && (unchecked || provisional);
    let lost = state.screens.finish(screen, outcome, revision);
    if recheck && lost.is_none() {
        // A picture made from different inputs must never be
        // reported as current before the server confirms them.
        state
            .screens
            .set_condition(screen, super::Condition::Loading, revision);
        state.turns.confirm_load();
    } else if newer || !state.screens.is_any_loading() {
        // The last load can introduce new addresses even without a save.
        state.turns.look_again();
    }
    // Only the page that stays open hears the server.
    state.screens.take_echo();
}

#[cfg(test)]
mod tests {
    use super::{
        super::{Condition, Openness},
        *,
    };
    use crate::{
        served_inputs::{ServedFacts, ServedInput},
        served_words::Variation,
        silent_save::Saved,
    };
    use dui_ports::Words;
    use serde_json::json;

    const CARDS: [&str; 4] = ["shown", "other", "broken", "unsure"];
    const BROKEN: &str = "/bad.js does not compile";

    // Most tests run the selected work without a file watcher.
    fn take_turn(state: &mut LiveState) -> Option<Turn> {
        let turn = super::take_turn(state)?;
        if matches!(turn.job, Job::Load) {
            assert!(begin_load(state, &turn.screen, &turn.flag, turn.signals));
        }
        Some(turn)
    }

    fn filling() -> LiveState {
        let names = ["home", "old", "first", "next"].map(str::to_owned);
        let mut state = LiveState::new(names.to_vec(), 1);
        state.shown = "home".into();
        for name in ["home", "old"] {
            let page = Outcome {
                picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
                inputs: ServedInputs::new(),
                refused: Vec::new(),
                failed: Vec::new(),
                document: None,
                began: Instant::now(),
                kept: None,
            };
            state.screens.finish(name, page, 2);
        }
        state.screens.set_condition("old", Condition::Loading, 3);
        state
    }

    #[test]
    fn overlapping_saves_allow_one_first_load() {
        let mut state = filling();
        let now = Instant::now();
        for ago in [12, 8, 4, 0] {
            let at = now - Duration::from_secs(ago);
            let earlier = state.turns.asked();
            state.turns.hear(at, false, false, false);
            if let Some(words) = earlier {
                state.turns.look(words, at);
            }
            state.turns.rest();
        }
        assert!(!state.turns.are_free(now));
        state.checking_routes = true;
        assert!(take_turn(&mut state).is_none());
        state.checking_routes = false;
        assert_eq!(take_turn(&mut state).expect("first load").screen, "first");
        assert!(take_turn(&mut state).is_none());
        state.taken.clear();
        let words = state.turns.asked().expect("last save");
        state.turns.look(words, now);
        assert!(state.turns.are_free(now));
        state.turns.hear(now, false, false, false);
        assert!(take_turn(&mut state).is_none());
    }

    fn late_while_saving(shown: &str, since: u64, have_picture: bool) -> LiveState {
        let mut state = filling();
        state.shown = shown.to_owned();
        if have_picture {
            let frame = (Arc::from(&b"{\"saved\":1}"[..]), json!({}));
            state.screens.show_late(shown, frame, 4);
        }
        let now = Instant::now();
        state
            .turns
            .hear(now - Duration::from_secs(since), false, false, false);
        state.turns.hear(now, false, false, false);
        state
    }

    #[test]
    fn a_late_picture_leaves_one_place_for_an_empty_screen_after_the_wait() {
        let mut state = late_while_saving("home", 12, true);
        assert!(!state.screens.has_first_picture("home"));
        assert!(state.screens.is_loading("home"));
        let prior = state.screens.drawn("home");
        assert!(prior.is_some());
        let turn = take_turn(&mut state).expect("one waiting map entry may start");
        assert_eq!(turn.screen, "first");
        assert!(turn.first_picture_at.is_some());
        assert!(take_turn(&mut state).is_none(), "only one waiting load");
        assert_eq!(state.screens.drawn("home"), prior);
        assert!(state.screens.is_loading("home"));
        assert!(!state.screens.has_first_picture("home"));
    }

    #[test]
    fn a_changed_failed_input_gets_the_spare_loader_after_untried_screens() {
        let mut state = late_while_saving("home", 12, true);
        let page = |picture, inputs| Outcome {
            picture,
            inputs,
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        let failed = page(Err("throws".into()), inputs("/first.js", None));
        state.screens.finish("first", failed, 5);
        state.answers = inputs("/first.js", Some("2"));
        let answers = ServedAnswers::of(state.answers.clone());
        state.screens.compare("home", &answers, 6);
        assert!(state.screens.keep_first_load("first"));
        assert!(!state.screens.untried("first"));

        let turn = take_turn(&mut state).expect("untried screen");
        assert_eq!(turn.screen, "next");
        state.taken.remove(&turn.screen);
        let drawn = page(Ok((Arc::from(&b"{}"[..]), json!({}))), ServedInputs::new());
        state.screens.finish("next", drawn, 7);
        let retry = take_turn(&mut state).expect("retry after the input changed");
        assert_eq!(retry.screen, "first");
        assert!(retry.first_picture_at.is_some());
    }

    #[test]
    fn an_empty_selection_or_an_early_save_keeps_priority() {
        for (selected, age, picture) in [("home", 2, true), ("first", 12, false)] {
            let mut state = late_while_saving(selected, age, picture);
            assert!(take_turn(&mut state).is_none(), "{selected}");
        }
        let mut checking = late_while_saving("home", 12, true);
        checking.checking_routes = true;
        assert!(take_turn(&mut checking).is_none());
    }

    #[test]
    fn a_load_declined_by_the_quiet_check_leaves_three_redraws() {
        let mut state = LiveState::new(vec!["home".into(), "unsure".into()], 1);
        state.shown = "home".into();
        state.screens.set_condition("home", Condition::Current, 1);
        let page = Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
            inputs: unsure(1),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        state.screens.finish("unsure", page, 2);
        let mut answers = ServedAnswers::default();
        let document = unsure(1).into_keys().next().expect("document");
        answers
            .varied
            .insert((document, "1".into()), Variation::Source);
        state.screens.compare("home", &answers, 3);
        state.screens.draw_unsaved("home", &answers.varied, 4);

        // The final file check declines the reservation before page::load.
        let declined = super::take_turn(&mut state).expect("reserved redraw");
        assert!(matches!(declined.job, Job::Load));
        state.taken.remove(&declined.screen);
        assert!(ended(&declined.flag));
        for load in 1..=3 {
            assert!(state.screens.is_loading("unsure"), "load {load}");
            let turn = take_turn(&mut state).expect("redraw");
            assert!(matches!(turn.job, Job::Load));
            keep_first_loads(&mut state);
            assert!(ended(&turn.flag));
            state.screens.compare("home", &answers, 4 + load);
        }
        assert!(!state.screens.is_loading("unsure"));
    }

    #[test]
    fn a_restarted_load_leaves_the_next_turn_to_an_empty_card() {
        let mut state = filling();
        for expected in ["old", "first", "old"] {
            let turn = take_turn(&mut state).expect("work");
            assert_eq!(turn.screen, expected);
            state.taken.remove(&turn.screen);
        }
    }

    #[test]
    fn a_first_load_waits_for_the_script_the_listening_page_just_replaced() {
        let mut state = LiveState::new(vec!["home".into(), "other".into()], 1);
        state.page = Openness::Listening;
        state.shown = "home".into();
        state.turns.see_saves();
        let page = |digest| Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
            inputs: inputs("/shared.js", Some(digest)),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        state.answers = inputs("/shared.js", Some("1"));
        state.screens.finish("home", page("1"), 2);
        let turn = take_turn(&mut state).expect("first load");
        assert_eq!(turn.screen, "other");
        assert!(turn.first_picture_at.is_some());
        // The word arrived during our own request. No scan has reported a save.
        state.server_heard(Words::New, true);
        assert!(state.turns.waits_for_one_look());
        let old = state.turns.asked().unwrap_or_default();
        assert!(state.finish_selected("home", page("2"), true).is_none());
        state.page_settled(true);
        assert_eq!(state.last_news, turn.last_news);
        let pending = state
            .turns
            .asked()
            .expect("the changed script requested a look");
        assert!(pending > old);
        state.taken.remove("other");
        take_load(
            &mut state,
            "other",
            page("1"),
            turn.first_picture_at,
            turn.last_news,
        );
        assert!(state.screens.drawn("other").is_some());
        assert!(
            state.screens.is_loading("other"),
            "the old script is not current"
        );

        // Neither a comparison from before the change nor one started
        // without the new screen can certify the background picture.
        for words in [old, pending] {
            let previous = ServedAnswers::of(inputs("/shared.js", Some("1")));
            assert!(take_answers(&mut state, previous, words));
            assert!(state.screens.is_loading("other"));
        }
        let words = state
            .turns
            .asked()
            .expect("confirmation of the first picture");
        let latest = ServedAnswers::of(inputs("/shared.js", Some("2")));
        assert!(take_answers(&mut state, latest, words));
        state.turns.look(words, Instant::now());
        assert!(state.screens.is_loading("other"));
        let turn = take_turn(&mut state).expect("redraw with the new script");
        state.taken.remove("other");
        take_load(
            &mut state,
            "other",
            page("2"),
            turn.first_picture_at,
            turn.last_news,
        );
        assert!(!state.screens.is_loading("other"));
        assert_eq!(
            state.screens.loaded("other"),
            inputs("/shared.js", Some("2"))
        );
    }

    #[test]
    fn a_comparison_while_the_page_is_busy_does_not_restart_the_wait() {
        let mut state = filling();
        let now = Instant::now();
        for ago in [12, 9, 6, 3, 0] {
            let at = now - Duration::from_secs(ago);
            state.turns.hear(at, false, false, false);
            let checking = state.turns.asked().expect("server word");
            // Servers without a quiet period can answer the check before
            // the selected page finishes applying the update.
            state.turns.look(checking, at);
            state.server_spoke();
            assert!(state.turns.asked().is_some());
        }
        assert!(!state.turns.are_free(now));
        assert_eq!(take_turn(&mut state).expect("first load").screen, "first");
        assert!(take_turn(&mut state).is_none(), "only one spare loader");
    }

    #[test]
    fn silent_saves_overtaking_a_confirmation_leave_room_for_one_empty_card() {
        let mut state = filling();
        state.turns.see_saves();
        state.turns.confirm_load();
        let now = Instant::now();
        for ago in [12, 9, 6, 3, 0] {
            let at = now - Duration::from_secs(ago);
            let checking = state.turns.asked().expect("checking a first picture");
            state.turns.begin_look();
            state.file_saved(Saved {
                after: at,
                before: at,
            });
            assert!(!state.turns.covers_loads(checking));
            state.turns.look(checking, at);
        }
        assert!(!state.turns.are_free(now));
        assert_eq!(take_turn(&mut state).expect("first load").screen, "first");
        assert!(take_turn(&mut state).is_none(), "one spare loader");
        state.taken.clear();
        let latest = state.turns.asked().expect("latest comparison");
        state.turns.look(latest, now);
        assert!(state.turns.are_free(now));
        state.turns.confirm_load();
        save(&mut state);
        assert!(
            take_turn(&mut state).is_none(),
            "a new burst gets its own wait"
        );
    }

    #[test]
    fn a_silent_save_while_listening_starts_keeps_the_scan_and_rejects_old_answers() {
        let mut state = LiveState::new(vec!["home".into(), "other".into()], 1);
        state.shown = "home".into();
        state.turns.see_saves();
        state.answers = inputs("/common.js", Some("1"));
        state.screens.finish("home", common_page("1"), 2);
        let turn = take_turn(&mut state).expect("first load");
        state.taken.remove("other");
        take_load(
            &mut state,
            "other",
            common_page("2"),
            turn.first_picture_at,
            turn.last_news,
        );
        let checking = state.turns.asked().expect("confirm the first picture");
        state.turns.begin_look();
        let (started, _) = recorded(&state, checking).expect("copied before listening");
        let prior = ServedAnswers::of(inputs("/common.js", Some("2")));
        state.listen_afresh();
        save(&mut state);
        assert!(state.turns.waits_for_files());
        take_answers(&mut state, prior, checking);
        state.turns.look(checking, started);
        assert!(
            state.screens.is_loading("other"),
            "the save may have changed v2"
        );
        assert_eq!(state.answers, inputs("/common.js", Some("1")));
        assert!(state.turns.due(Instant::now(), false).is_none());
        assert!(!state.turns.checked_files(started));
        let scan = Instant::now() + Duration::from_millis(1);
        assert!(state.turns.checked_files(scan));
        let latest = state.turns.due(scan, false).expect("fresh comparison");
        assert!(latest > checking);
        let current = ServedAnswers::of(inputs("/common.js", Some("3")));
        take_answers(&mut state, current, latest);
        state.turns.look(latest, scan);
        assert!(state.screens.is_loading("other"), "v3 needs a redraw");
        assert_eq!(state.answers, inputs("/common.js", Some("3")));
        assert_eq!(state.turns.asked(), None);
    }

    #[test]
    fn a_save_supersedes_the_look_that_would_confirm_the_first_picture() {
        compare_across_save(true);
    }

    #[test]
    fn a_silent_save_also_supersedes_an_earlier_confirmation() {
        compare_across_save(false);
    }

    fn common_page(digest: &str) -> Outcome {
        Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
            inputs: inputs("/common.js", Some(digest)),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        }
    }

    #[test]
    fn a_silent_save_during_the_first_load_needs_a_new_comparison() {
        let mut state = LiveState::new(vec!["home".into(), "other".into()], 1);
        state.shown = "home".into();
        state.page = Openness::Listening;
        state.turns.see_saves();
        state.answers = inputs("/common.js", Some("1"));
        state.screens.finish("home", common_page("1"), 2);
        let turn = take_turn(&mut state).expect("first load");
        assert_eq!(turn.screen, "other");
        assert!(turn.first_picture_at.is_some());
        let old = common_page("1");
        save(&mut state);
        assert_eq!(turn.last_news, state.last_news);
        assert!(!state.turns.awaits_confirmation());
        state.taken.remove("other");
        take_load(
            &mut state,
            "other",
            old,
            turn.first_picture_at,
            turn.last_news,
        );
        assert!(state.screens.drawn("other").is_some());
        assert!(
            state.screens.is_loading("other"),
            "the save can make v1 stale"
        );
        let words = state.turns.asked().expect("compare the saved inputs");
        let answers = ServedAnswers::of(inputs("/common.js", Some("2")));
        take_answers(&mut state, answers, words);
        state.turns.look(words, Instant::now());
        assert!(
            state.screens.is_loading("other"),
            "v2 requires another load"
        );
        assert_eq!(state.answers, inputs("/common.js", Some("2")));
    }

    fn compare_across_save(server_speaks: bool) {
        let mut state = LiveState::new(vec!["home".into(), "other".into()], 1);
        state.shown = "home".into();
        state.page = Openness::Listening;
        state.turns.see_saves();
        state.answers = inputs("/common.js", Some("1"));
        state.screens.finish("home", common_page("1"), 2);
        let turn = take_turn(&mut state).expect("the first load");
        state.taken.remove("other");
        take_load(
            &mut state,
            "other",
            common_page("2"),
            turn.first_picture_at,
            turn.last_news,
        );
        assert!(state.screens.is_loading("other"));
        let before = state.turns.asked().expect("confirmation");
        let prior = ServedAnswers::of(inputs("/common.js", Some("2")));
        let started = Instant::now();
        state.turns.begin_look();
        if server_speaks {
            state.server_heard(Words::New, false);
            assert!(
                state
                    .finish_selected("home", common_page("3"), true)
                    .is_none()
            );
            state.page_settled(true);
        } else {
            state.file_saved(Saved {
                after: started,
                before: Instant::now(),
            });
        }
        let latest = state.turns.asked().expect("look for the new save");
        assert!(latest > before);
        take_answers(&mut state, prior, before);
        state.turns.look(before, started);
        assert!(state.screens.is_loading("other"), "v2 cannot confirm v3");
        assert_eq!(state.turns.asked(), Some(latest));
        assert_eq!(state.answers, inputs("/common.js", Some("1")));
        let current = ServedAnswers::of(inputs("/common.js", Some("3")));
        take_answers(&mut state, current, latest);
        state.turns.look(latest, Instant::now());
        assert!(state.screens.is_loading("other"));
        assert_eq!(state.answers, inputs("/common.js", Some("3")));
        assert_eq!(state.turns.asked(), None);
    }

    #[test]
    fn a_retry_gets_a_first_picture_turn_between_two_redraws() {
        let mut state = filling();
        let outcome = |picture| Outcome {
            picture,
            inputs: inputs("/broken.js", None),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        state
            .screens
            .finish("first", outcome(Err("throws".into())), 4);
        state.answers = inputs("/broken.js", Some("2"));
        state
            .screens
            .compare("home", &ServedAnswers::of(state.answers.clone()), 5);
        assert!(state.screens.keep_first_load("first"));
        assert!(!state.screens.untried("first"));
        state.screens.set_condition("old", Condition::Loading, 6);
        for expected in ["old", "next", "old", "first", "old"] {
            let turn = take_turn(&mut state).expect("another load");
            assert_eq!(turn.screen, expected);
            state.taken.remove(&turn.screen);
            if expected == "next" {
                let seen = outcome(Ok((Arc::from(&b"{}"[..]), json!({}))));
                state.screens.finish("next", seen, 7);
            }
        }
    }

    fn inputs(url: &str, sha256: Option<&str>) -> ServedInputs {
        let input = json!({"url": url, "destination": "script", "sha256": sha256});
        ServedFacts::of(&json!({"served": {"inputs": [input]}})).inputs
    }

    #[test]
    fn the_first_picture_after_a_failure_still_needs_confirmation() {
        for (digest, stale) in [("2", false), ("3", true)] {
            check_recovered_picture(digest, stale, Visit::None);
        }
    }

    #[test]
    fn a_retry_cannot_replace_the_picture_drawn_during_a_selection() {
        check_recovered_picture("2", false, Visit::Drawn);
        check_recovered_picture("2", false, Visit::Late);
    }

    enum Visit {
        None,
        Drawn,
        Late,
    }

    fn check_recovered_picture(digest: &str, stale: bool, visit: Visit) {
        let mut state = LiveState::new(vec!["a".into(), "b".into()], 1);
        state.shown = "a".into();
        state.screens.set_condition("a", Condition::Current, 1);
        let outcome = |picture, inputs| Outcome {
            picture,
            inputs,
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        let failed = outcome(Err("throws".into()), inputs("/b.js", None));
        state.screens.finish("b", failed, 2);
        assert!(!state.screens.keep_first_load("b"));
        state.answers = inputs("/b.js", Some("2"));
        let answers = ServedAnswers::of(state.answers.clone());
        state.screens.compare("a", &answers, 3);
        let turn = take_turn(&mut state).expect("retry");
        assert_eq!(turn.screen, "b");
        assert!(turn.first.is_none());
        if !matches!(visit, Visit::None) {
            state.shown = "b".into();
            let picture = (Arc::from(&b"[]"[..]), json!({}));
            if matches!(visit, Visit::Late) {
                state.screens.show_late("b", picture, 4);
            } else {
                let shown = outcome(Ok(picture), inputs("/b.js", Some("3")));
                state.screens.finish("b", shown, 4);
            }
            state.shown = "a".into();
            state.revision = 5;
            assert!(!ended(&turn.flag));
        }
        state.taken.remove("b");
        let picture = Ok((Arc::from(&b"{}"[..]), json!({})));
        let outcome = outcome(picture, inputs("/b.js", Some(digest)));
        assert!(!is_unchecked(&state, turn.last_news, &outcome.inputs));
        take_load(
            &mut state,
            "b",
            outcome,
            turn.first_picture_at,
            turn.last_news,
        );
        assert_eq!(state.screens.is_loading("b"), stale);
        assert_eq!(state.turns.covers_loads(0), !stale);
        assert!(!state.screens.keep_first_load("b"));
        if matches!(visit, Visit::Drawn) {
            assert_eq!(state.screens.loaded("b"), inputs("/b.js", Some("3")));
            assert!(state.screens.report(Some(4)).is_empty());
        } else if matches!(visit, Visit::Late) {
            assert_eq!(state.screens.loaded("b"), inputs("/b.js", Some("2")));
        }
    }

    #[test]
    fn a_change_keeps_only_unshown_loads_with_no_picture() {
        let names = ["a", "b", "c", "d"];
        let mut state = LiveState::new(names.map(str::to_owned).to_vec(), 1);
        state.shown = "a".into();
        let page = |picture| Outcome {
            picture,
            inputs: inputs("/b.js", Some("1")),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        let prior = page(Ok((Arc::from(&b"{}"[..]), json!({}))));
        state.screens.finish("b", prior, 2);
        state.screens.finish("d", page(Err("busy".into())), 2);
        let [shown, drawn, first, retry] = names.map(|name| {
            state.screens.set_condition(name, Condition::Loading, 3);
            let cancel = Cancel::new();
            let flag = Arc::clone(&cancel.0);
            state.taken.insert(name.into(), cancel);
            flag
        });
        keep_first_loads(&mut state);
        assert!(ended(&shown));
        assert!(ended(&drawn));
        assert!(!ended(&first));
        assert!(!ended(&retry));
        assert_eq!(state.taken.len(), 2);
    }

    #[test]
    fn a_background_load_of_the_selected_screen_is_not_another_screen() {
        let mut state = LiveState::new(vec!["a".into(), "b".into()], 1);
        state.shown = "a".into();
        state.screens.set_condition("a", Condition::Current, 1);
        let turn = take_turn(&mut state).expect("background load");
        assert!(others_load(&state));
        state.shown = turn.screen;
        assert!(!others_load(&state));
        state.taken.insert("a".into(), Cancel::new());
        assert!(others_load(&state));
    }

    /// The open page of the shown screen came to this error again, or for the first time.
    fn fail(state: &mut LiveState) {
        let outcome = Outcome {
            picture: Err(BROKEN.to_owned()),
            inputs: inputs("/bad.js", None),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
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
        state.server_heard(Words::New, false);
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
            state.server_heard(Words::New, false);
            assert!(
                is_unchecked(&state, before, &loaded),
                "it can be a save as well"
            );
            fail(&mut state);
            assert_eq!(state.turns.asked(), None, "it was an echo");
            assert!(!is_unchecked(&state, before, &loaded));
        }
    }

    fn is_document(input: &ServedInput) -> bool {
        input.destination == "document"
    }

    /// The document of the screen `unsure`. The server writes it anew for each request, and its
    /// answers cannot be compared.
    fn unsure(answer: usize) -> ServedInputs {
        let input = json!({
            "url": "/unsure", "destination": "document", "sha256": answer.to_string(),
        });
        ServedFacts::of(&json!({"served": {"inputs": [input]}})).inputs
    }

    /// A file was saved just now.
    fn save(state: &mut LiveState) {
        let now = Instant::now();
        state.file_saved(Saved {
            after: now,
            before: now,
        });
    }

    /// How often all screens were looked at, and each loaded screen.
    #[derive(Debug, Default, PartialEq)]
    struct Asked {
        looks: usize,
        loads: Vec<String>,
    }

    /// Does all that looks and loads would do until nothing is left, however late it is due. The
    /// server refuses the page of `refused`, and `speaks` after each look and load.
    fn until_rest(
        state: &mut LiveState,
        refused: Option<&str>,
        speaks: impl Fn(&mut LiveState),
    ) -> Asked {
        let mut asked = Asked::default();
        let mut now = Instant::now();
        let file = |screen: &str| inputs(&format!("/{screen}.js"), Some("1"));
        for _ in 0..50 {
            if let Some(words) = due(state, now) {
                state.turns.begin_look();
                let mut answers = ServedInputs::new();
                for screen in CARDS {
                    answers.extend(file(screen));
                }
                // The server speaks during the look, and `now` jumps ahead of its words.
                let started = Instant::now();
                speaks(state);
                let mut answers = ServedAnswers::of(answers);
                for (input, digests) in state.screens.recorded(|_, _| false) {
                    if is_document(&input) {
                        let digests = digests.into_iter().flatten();
                        let varied = digests.map(|it| ((input.clone(), it), Variation::Unknown));
                        answers.varied.extend(varied);
                    }
                }
                take_answers(state, answers, words);
                state.turns.look(words, started);
                asked.looks += 1;
            } else if let Some(turn) = take_turn(state) {
                let began = Instant::now();
                let is_refused = refused == Some(turn.screen.as_str());
                let mut loaded = file(&turn.screen);
                if turn.screen == "unsure" {
                    loaded.extend(unsure(asked.loads.len()));
                }
                let outcome = Outcome {
                    picture: match is_refused {
                        true => Err("the page answered 500".to_owned()),
                        false => Ok((Arc::from(&b"{}"[..]), json!({}))),
                    },
                    inputs: match is_refused {
                        true => ServedInputs::new(),
                        false => loaded,
                    },
                    refused: Vec::new(),
                    failed: Vec::new(),
                    document: None,
                    began,
                    kept: None,
                };
                speaks(state);
                state.taken.remove(&turn.screen);
                take_load(
                    state,
                    &turn.screen,
                    outcome,
                    turn.first_picture_at,
                    turn.last_news,
                );
                asked.loads.push(turn.screen);
            } else {
                now += Duration::from_secs(3600);
                if due(state, now).is_none() {
                    return asked;
                }
            }
        }
        panic!("dui never stops asking: {asked:?}");
    }

    /// Four cards, one of them of a page that the server refuses and one that nobody can compare, all
    /// at rest.
    fn at_rest() -> LiveState {
        let names = CARDS.map(str::to_owned).to_vec();
        let mut state = LiveState::new(names, 1);
        state.shown = "shown".to_owned();
        state.page = Openness::Listening;
        state.screens.set_condition("shown", Condition::Current, 1);
        let first = until_rest(&mut state, Some("broken"), |_| {});
        assert_eq!(first.loads, ["other", "broken", "unsure"], "{first:?}");
        state
    }

    #[test]
    fn a_refused_page_loads_once_for_each_news_and_an_unsure_one_for_each_save() {
        let nothing = Asked::default();
        let mut state = at_rest();
        let again = |state: &mut LiveState| until_rest(state, Some("broken"), |_| {});
        assert_eq!(again(&mut state), nothing, "nobody saved anything");
        // A word of the server, a save that it says nothing about, and its first word after that.
        let word = |state: &mut LiveState| {
            state.server_heard(Words::New, false);
            state.server_spoke();
        };
        let causes = [
            (word as fn(&mut LiveState), &["broken"][..]),
            (save, &["broken", "unsure"]),
            (word, &["broken", "unsure"]),
            (word, &["broken"]),
        ];
        for (cause, loads) in causes {
            cause(&mut state);
            let mut loaded = again(&mut state).loads;
            loaded.sort();
            assert_eq!(loaded, loads);
            assert_eq!(again(&mut state), nothing);
            assert!(!state.screens.is_loading("unsure"));
        }
        word(&mut state);
        let repaired = until_rest(&mut state, None, |_| {});
        assert_eq!(repaired.loads, ["broken"]);
        assert!(!state.screens.is_loading("broken"));
        word(&mut state);
        let later = until_rest(&mut state, None, |_| {});
        assert!(later.loads.is_empty(), "it is as good as the others");
    }

    /// The open page got no answer about a size, so a fresh one has to come to the picture.
    #[test]
    fn a_save_that_changes_nothing_makes_no_picture_current_that_waits_for_a_fresh_page() {
        let mut state = at_rest();
        let revision = state.revision;
        let loading = Condition::Loading;
        state.screens.set_condition("shown", loading, revision);
        save(&mut state);
        let asked = until_rest(&mut state, Some("broken"), |_| {});
        assert!(asked.looks > 0, "{asked:?}");
        assert!(state.screens.is_loading("shown"));
    }

    #[test]
    fn a_server_that_speaks_of_each_question_is_not_asked_for_ever() {
        let echo = |state: &mut LiveState| {
            state.server_heard(Words::Repeated, true);
            state.server_repeated();
        };
        for refused in [None, Some("broken")] {
            let mut state = at_rest();
            state.turns.see_saves();
            let asked = until_rest(&mut state, refused, echo);
            assert_eq!(asked, Asked::default());
            // An answer that came late: a save can hide behind it, but nothing failed loads again.
            echo(&mut state);
            let asked = until_rest(&mut state, refused, echo);
            assert_eq!((asked.looks, asked.loads.len()), (1, 0), "{asked:?}");
            // Somebody else asked the server, or it repeats itself for a save.
            state.server_heard(Words::Repeated, false);
            state.server_repeated();
            let asked = until_rest(&mut state, refused, echo);
            assert!((1..=4).contains(&asked.looks), "{asked:?}");
            // The words of a save hide behind an answer.
            echo(&mut state);
            save(&mut state);
            let asked = until_rest(&mut state, refused, echo);
            assert!((1..=4).contains(&asked.looks), "{asked:?}");
        }
    }

    /// How often the server was asked for a screen until the map of so many was full and at rest. It
    /// says something new for each load, as `next dev` names each page that it had not made before.
    /// After `saved_after` loads a file is saved that all screens show, and each has it at the end.
    fn questions_while_the_map_fills(count: usize, saved_after: Option<usize>) -> usize {
        let names: Vec<String> = (0..count).map(|at| format!("screen{at}")).collect();
        let mut state = LiveState::new(names.clone(), 1);
        state.shown = names[0].clone();
        state.page = Openness::Listening;
        state.turns.see_saves();
        state.turns.ask();
        state
            .screens
            .set_condition(&names[0], Condition::Current, 1);
        let file = |screen: &str, text: &str| inputs(&format!("/{screen}.js"), Some(text));
        let (mut text, mut loads, mut questions) = ("old", 0, 0);
        let mut shown = BTreeMap::<String, &str>::new();
        let mut now = Instant::now();
        loop {
            if let Some(words) = due(&state, now) {
                state.turns.begin_look();
                let mut answers = ServedInputs::new();
                for screen in shown.keys() {
                    answers.extend(file(screen, text));
                }
                questions += shown.len();
                let started = Instant::now();
                state.server_heard(Words::Repeated, true);
                state.server_repeated();
                take_answers(&mut state, ServedAnswers::of(answers), words);
                state.turns.look(words, started);
            } else if let Some(turn) = take_turn(&mut state) {
                loads += 1;
                questions += 1;
                let outcome = Outcome {
                    picture: Ok((Arc::from(text.as_bytes()), json!({}))),
                    inputs: file(&turn.screen, text),
                    refused: Vec::new(),
                    failed: Vec::new(),
                    document: None,
                    began: Instant::now(),
                    kept: None,
                };
                state.server_heard(Words::New, true);
                state.server_spoke();
                shown.insert(turn.screen.clone(), text);
                state.taken.remove(&turn.screen);
                take_load(
                    &mut state,
                    &turn.screen,
                    outcome,
                    turn.first_picture_at,
                    turn.last_news,
                );
                if saved_after == Some(loads) {
                    text = "new";
                    save(&mut state);
                }
            } else {
                now += Duration::from_secs(3600);
                if due(&state, now).is_none() {
                    break;
                }
            }
            assert!(questions < 100 * count, "dui never stops asking");
        }
        assert_eq!(shown.len(), count - 1);
        for (screen, shown) in shown {
            assert_eq!(shown, text, "{screen}");
            assert!(!state.screens.is_loading(&screen), "{screen}");
        }
        questions
    }

    #[test]
    fn a_server_that_names_each_new_page_is_asked_for_each_a_few_times() {
        for count in [10, 40] {
            let questions = questions_while_the_map_fills(count, None);
            assert!(questions <= 3 * count, "{questions} for {count} screens");
        }
    }

    #[test]
    fn a_page_that_draws_by_itself_is_no_news_and_asks_for_one_look() {
        let mut state = at_rest();
        state.turns.see_saves();
        let news = (state.last_news, state.turns.news());
        for _ in 0..5 {
            state.page_settled(false);
        }
        assert_eq!((state.last_news, state.turns.news()), news);
        assert_eq!(state.turns.asked(), None);
        let asked = until_rest(&mut state, Some("broken"), |_| {});
        assert_eq!((asked.looks, asked.loads.len()), (1, 0), "{asked:?}");
        // One that loaded something newer than the others tells that they are old.
        state.page_settled(true);
        assert!(state.turns.asked().is_some());
    }

    #[test]
    fn a_selected_look_overtaken_before_copying_cannot_read_the_stopped_document() {
        let mut state = at_rest();
        let document = ServedFacts::of(&json!({"served": {"inputs": [
            {"url": "/shown", "destination": "document", "sha256": "1"}
        ]}}))
        .inputs;
        let outcome = Outcome {
            picture: Err(BROKEN.to_owned()),
            inputs: document.clone(),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        state.screens.finish("shown", outcome, 1);
        state.screens.set_condition("shown", Condition::Loading, 1);
        state.turns.ask();
        let selected = due(&state, Instant::now()).expect("ordinary look");
        state.turns.begin_look();
        assert!(!state.turns.is_confirming());

        // The reader has left next_words but has not locked the inputs yet.
        state.page_settled(true);
        let pending = Arc::new(Checked {
            words: state.turns.asked().expect("page settled"),
            saves: state.save_count,
            inputs: document.keys().cloned().collect(),
        });
        assert_eq!(pending.words, selected + 1);
        state.page_ended();
        assert!(state.looks.checked(Some(&pending)).upgrade().is_none());
        state
            .screens
            .set_condition("shown", Condition::Failed(BROKEN.to_owned()), 2);
        let all = state.screens.recorded(|_, _| false);
        assert!(!document.is_empty() && document.keys().all(|key| all.contains_key(key)));
        assert!(
            recorded(&state, selected).is_none(),
            "stale look copied the stopped document"
        );
        assert_eq!(due(&state, Instant::now()), Some(pending.words));
        state.turns.begin_look();
        let (_, latest) = recorded(&state, pending.words).expect("latest look");
        assert!(document.keys().all(|key| !latest.contains_key(key)));
        assert!(
            all.keys()
                .filter(|key| !document.contains_key(*key))
                .all(|key| latest.contains_key(key))
        );
        save(&mut state);
        let (_, after) = recorded(&state, pending.words).expect("save leaves the request pending");
        assert_eq!(after, all);
    }

    #[test]
    fn the_latest_look_skips_only_documents_checked_by_the_stopping_page() {
        let mut state = at_rest();
        let document = |id: &str| {
            ServedFacts::of(&json!({"served": {"inputs": [
                {"url": "/shown", "destination": "document", "sha256": id}
            ]}}))
            .inputs
        };
        let loaded = document("first");
        let key = loaded.keys().next().expect("document");
        state.screens.finish(
            "shown",
            Outcome {
                picture: Err(BROKEN.to_owned()),
                inputs: loaded.clone(),
                refused: Vec::new(),
                failed: Vec::new(),
                document: None,
                began: Instant::now(),
                kept: None,
            },
            1,
        );
        state.turns.ask();
        let selected = due(&state, Instant::now()).expect("ordinary look");
        state.turns.begin_look();
        state.page_settled(true);
        state.page_ended();
        let words = state.turns.asked().expect("page settled");
        assert_eq!(words, selected + 1);
        assert!(recorded(&state, selected).is_none());

        let check = |answers: Vec<ServedInputs>| {
            let mut answers = answers.into_iter();
            super::super::missed::same(&loaded, |_| answers.next().expect("answer"))
        };
        assert!(check(vec![document("second"), document("second")]).is_none());
        for (answers, retry) in [
            (vec![ServedInputs::new()], true),
            (vec![document("second"), ServedInputs::new()], true),
            (vec![document("second"), document("third")], false),
        ] {
            let now = check(answers).expect("no stable change");
            assert!(now.stable.is_empty(), "no stable digest");
            let pending = Arc::new(Checked {
                words,
                saves: state.save_count,
                inputs: now.checked,
            });
            state.looks.checked(Some(&pending));
            state
                .screens
                .set_condition("shown", Condition::Failed(BROKEN.to_owned()), 2);
            state.turns.begin_look();
            let (_, latest) = recorded(&state, words).expect("latest look");
            assert_eq!(
                latest.contains_key(key),
                retry,
                "latest look retried a twice-answered document"
            );
        }
    }

    fn checked_page(state: &mut LiveState) -> Arc<Checked> {
        let inputs = inputs("/shown.js", Some("1"));
        let outcome = Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), json!({}))),
            inputs: inputs.clone(),
            refused: Vec::new(),
            failed: Vec::new(),
            document: None,
            began: Instant::now(),
            kept: None,
        };
        state.screens.finish("shown", outcome, 1);
        Arc::new(Checked {
            words: state.turns.asked().expect("unread word"),
            saves: state.save_count,
            inputs: inputs.into_keys().collect(),
        })
    }

    fn includes_page(state: &LiveState, words: u64) -> bool {
        let (_, asked) = recorded(state, words).expect("current look");
        asked.keys().any(|input| input.url == "/shown.js")
    }

    #[test]
    fn a_partial_check_keeps_retained_files_and_another_screens_shared_input() {
        let mut state = at_rest();
        state.turns.ask();
        let retained = checked_page(&mut state);
        let shared = unsure(8);
        let mut checked = inputs("/failed.js", Some("2"));
        checked.extend(shared.clone());
        let mut failed = checked.clone();
        failed.extend(inputs("/unchecked.js", Some("3")));
        state.screens.finish(
            "shown",
            Outcome {
                picture: Err(BROKEN.to_owned()),
                inputs: failed,
                refused: Vec::new(),
                failed: Vec::new(),
                document: None,
                began: Instant::now(),
                kept: None,
            },
            2,
        );
        let pending = Arc::new(Checked {
            words: retained.words,
            saves: state.save_count,
            inputs: checked.into_keys().collect(),
        });
        state.looks.checked(Some(&pending));
        let (_, asked) = recorded(&state, pending.words).expect("pending look");
        assert!(retained.inputs.iter().all(|key| asked.contains_key(key)));
        assert!(shared.keys().all(|key| asked.contains_key(key)));
        assert!(asked.keys().any(|key| key.url == "/unchecked.js"));
        assert!(!asked.keys().any(|key| key.url == "/failed.js"));
    }

    #[test]
    fn stopping_waits_only_for_the_reader_that_already_has_the_inputs() {
        let mut state = at_rest();
        state.page = Openness::Open;
        state.turns.ask();
        let words = state.turns.asked().expect("unread word");
        let pending = checked_page(&mut state);
        let reader = state.looks.reading();
        assert!(includes_page(&state, words));
        let outstanding = state.looks.checked(Some(&pending));
        assert!(outstanding.upgrade().is_some());
        drop(reader);
        let _next = state.looks.reading();
        assert!(outstanding.upgrade().is_none());
        assert!(!includes_page(&state, words));
        state.turns.ask();
        let newer = state.turns.asked().expect("later word");
        assert!(includes_page(&state, newer));
        state.turns.look(words, Instant::now());
        assert_eq!(state.turns.asked(), Some(newer));
    }

    #[test]
    fn stopping_before_the_reader_starts_needs_no_acknowledgement() {
        let mut state = at_rest();
        state.turns.ask();
        let pending = checked_page(&mut state);
        let words = pending.words;
        assert!(state.looks.checked(Some(&pending)).upgrade().is_none());
        assert!(!includes_page(&state, words));
        drop(pending);
        assert!(includes_page(&state, words), "the page restarted");
        state.turns.look(words, Instant::now());
        assert_eq!(state.turns.asked(), None);
        assert!(state.looks.checked(None).upgrade().is_none());
        assert!(includes_page(&state, words));
    }

    #[test]
    fn the_later_look_leaves_out_the_files_of_a_page_that_stopped() {
        let asks_for_it = |page: Openness, condition: Condition, is_news: bool| {
            let mut state = at_rest();
            state.turns.see_saves();
            // The document of the screen `unsure`, and files that no other screen loaded.
            let shared = unsure(1);
            let own = json!({"url": "/shown", "destination": "document", "sha256": "1"});
            let script = json!({"url": "/shown.js", "destination": "script", "sha256": "1"});
            let own = ServedFacts::of(&json!({"served": {"inputs": [own, script]}})).inputs;
            let outcome = Outcome {
                picture: Err(BROKEN.to_owned()),
                inputs: shared
                    .iter()
                    .chain(&own)
                    .map(|(it, answer)| (it.clone(), answer.clone()))
                    .collect(),
                refused: Vec::new(),
                failed: Vec::new(),
                document: None,
                began: Instant::now(),
                kept: None,
            };
            state.screens.finish("shown", outcome, 1);
            state.page = page;
            state.screens.set_condition("shown", condition, 1);
            if is_news {
                state.turns.ask();
            }
            state.page_settled(false);
            let later = Instant::now() + Duration::from_secs(5);
            let words = due(&state, later).expect("the others are looked at");
            state.turns.begin_look();
            let (_, recorded) = recorded(&state, words).expect("current look");
            assert!(shared.keys().all(|it| recorded.contains_key(it)));
            let asked = own.keys().filter(|it| recorded.contains_key(it)).count();
            assert!(asked == 0 || asked == own.len());
            asked > 0
        };
        let failed = || Condition::Failed("over the limit".to_owned());
        assert!(!asks_for_it(Openness::Open, failed(), false));
        assert!(asks_for_it(Openness::Open, failed(), true), "after news");
        assert!(asks_for_it(Openness::Listening, failed(), false));
        assert!(asks_for_it(Openness::Open, Condition::Current, false));
    }

    /// The look that confirms the answers to dui is the last one, unless something comes during it or
    /// at any time after it: that can be a change that is no saved file.
    #[test]
    fn nothing_is_forgotten_that_comes_beside_the_confirming_look() {
        let hears_new = |state: &mut LiveState| {
            state.server_heard(Words::New, true);
            state.server_spoke();
        };
        // The page draws what changed, and its word of that got lost.
        let draws = |state: &mut LiveState| state.page_settled(false);
        for comes in [hears_new, draws] {
            for is_during in [true, false] {
                let mut state = at_rest();
                state.turns.see_saves();
                comes(&mut state);
                let mut now = Instant::now() + Duration::from_secs(5);
                let words = due(&state, now).expect("the look for the answers");
                state.turns.begin_look();
                let started = Instant::now();
                if is_during {
                    comes(&mut state);
                }
                state.turns.look(words, started);
                if !is_during {
                    let day = now + Duration::from_secs(86400);
                    assert_eq!(due(&state, day), None, "at rest");
                    comes(&mut state);
                }
                now += Duration::from_secs(5);
                assert!(due(&state, now).is_some(), "during the look: {is_during}");
            }
        }
    }

    #[test]
    fn a_selected_check_waits_if_the_page_connects_before_its_inputs_are_copied() {
        let mut state = at_rest();
        state.turns.see_saves();
        state.turns.ask();
        let selected = due(&state, Instant::now()).expect("before the connection");
        state.turns.begin_look();
        state.listen_afresh();
        assert_eq!(state.turns.asked(), Some(selected));
        assert!(recorded(&state, selected).is_none(), "no inputs copied yet");
        let scan = Instant::now() + Duration::from_millis(1);
        assert!(state.turns.checked_files(scan));
        assert_eq!(due(&state, scan), Some(selected));
        state.turns.begin_look();
        assert!(recorded(&state, selected).is_some());
    }

    #[test]
    fn a_check_that_copies_inputs_after_the_opening_scan_covers_the_save() {
        let mut state = at_rest();
        state.turns.see_saves();
        state.turns.ask();
        // The reader selected the check but has yet to acquire the input lock.
        let selected = Instant::now() - Duration::from_secs(4);
        let words = due(&state, selected).expect("selected check");
        state.turns.begin_look();
        state
            .turns
            .wait_for_files(selected + Duration::from_secs(1));
        let scan = selected + Duration::from_secs(2);
        let before = selected + Duration::from_secs(3);
        state.file_saved(Saved {
            after: selected,
            before,
        });
        assert!(state.turns.checked_files(scan));
        let (started, _) = recorded(&state, words).expect("the check is still due");
        state.turns.look(words, started);
        assert_eq!(
            due(&state, before + Duration::from_secs(30)),
            None,
            "the inputs already include the save"
        );
    }

    #[test]
    fn a_failed_page_without_inputs_recovers_in_either_save_order() {
        for save_first in [false, true] {
            let mut state = at_rest();
            state.turns.see_saves();
            let after = Instant::now();
            let message = |state: &mut LiveState| {
                state.server_heard(Words::New, false);
                state.server_spoke();
            };
            let file = |state: &mut LiveState| {
                state.file_saved(Saved {
                    after,
                    before: Instant::now(),
                });
            };
            if save_first {
                file(&mut state);
            } else {
                message(&mut state);
            }
            let refused = until_rest(&mut state, Some("broken"), |_| {});
            assert_eq!(
                refused
                    .loads
                    .iter()
                    .filter(|name| *name == "broken")
                    .count(),
                1,
                "{refused:?}"
            );
            // The next event can describe a later edit, even in the same scan interval.
            if save_first {
                message(&mut state);
            } else {
                file(&mut state);
            }
            let restored = until_rest(&mut state, None, |_| {});
            assert_eq!(
                restored
                    .loads
                    .iter()
                    .filter(|name| *name == "broken")
                    .count(),
                1,
                "{restored:?}"
            );
            assert!(!state.screens.is_loading("broken"));
            assert_eq!(until_rest(&mut state, None, |_| {}), Asked::default());
        }
    }

    #[test]
    fn a_comparison_cannot_outlive_its_selection_even_if_the_screen_returns() {
        let mut state = at_rest();
        let page = Cancel::new();
        state.foreground = Arc::downgrade(&page.0);
        let old = Selection(state.foreground.clone());
        state.turns.ask();
        let words = state.turns.asked().expect("a comparison");
        let before = state.answers.clone();
        // The name comes back but the selection has changed.
        state.begin_selection("other");
        state.foreground = Arc::downgrade(&Cancel::new().0);
        drop(page);
        state.begin_selection("shown");
        let reopened = Cancel::new();
        state.foreground = Arc::downgrade(&reopened.0);
        let latest = state.turns.asked().expect("recheck the selection");
        assert!(latest > words);
        let load = Cancel::new();
        let flag = Arc::clone(&load.0);
        state.taken.insert("other".to_owned(), load);
        old.make_room(&mut state);
        assert!(!ended(&flag));
        let changed = ServedAnswers::of(inputs("/other.js", Some("2")));
        assert_eq!(old.finish(&mut state, Some(changed), words), None);
        assert_eq!(old.finish(&mut state, None, words), None);
        assert_eq!(state.answers, before);
        assert!(!state.screens.has_failed("shown"));
        assert!(!state.screens.is_loading("other"));
        assert_eq!(state.turns.asked(), Some(latest));
        let current = Selection(state.foreground.clone());
        current.make_room(&mut state);
        assert!(ended(&flag));
        assert_eq!(current.finish(&mut state, None, latest), Some(true));
        assert!(state.screens.has_failed("shown"));
    }

    #[test]
    fn a_switch_during_a_read_checks_once_after_the_new_page_listens() {
        let names = ["shown", "other"].map(str::to_owned).to_vec();
        let mut state = LiveState::new(names, 1);
        state.shown = "shown".to_owned();
        state.page = Openness::Listening;
        state.screens.set_condition("shown", Condition::Current, 1);
        let first = until_rest(&mut state, None, |_| {});
        assert_eq!(first.loads, ["other"]);
        state.turns.see_saves();
        state.turns.ask();
        let start = Instant::now();
        let held = due(&state, start).expect("the held comparison");
        state.turns.begin_look();
        let ticket = state.looks.reading();
        state.begin_selection("other");
        let selection = state.turns.asked().expect("selection");
        assert!(selection > held);
        drop(ticket);
        state.turns.look(held, start);
        state.file_saved(Saved {
            after: start,
            before: Instant::now(),
        });
        assert!(waits_for_selection(&state, Instant::now()));
        assert_eq!(due(&state, Instant::now()), None);
        assert!(recorded(&state, selection).is_none());
        state.server_heard(Words::New, false);
        let message = state.turns.asked().expect("first message");
        assert!(message > selection);
        assert_eq!(due(&state, Instant::now()), None);
        assert!(recorded(&state, message).is_none());
        state.page = Openness::Open;
        state.opening_settled(false);
        let latest = state.turns.asked().expect("opened");
        let scan = Instant::now() + Duration::from_millis(1);
        assert!(state.turns.checked_files(scan));
        assert_eq!(due(&state, scan), None, "the listener is not ready");
        state.page = Openness::Listening;
        state.listen_afresh();
        assert_eq!(due(&state, scan), None, "a fresh file scan is still needed");
        let fresh = Instant::now() + Duration::from_millis(2);
        assert!(state.turns.checked_files(fresh));
        assert_eq!(due(&state, fresh), Some(latest));
        assert!(recorded(&state, selection).is_none());
        let (started, _) = recorded(&state, latest).expect("fresh inputs");
        let later = started + Duration::from_millis(1);
        state.file_saved(Saved {
            after: started,
            before: later,
        });
        state.turns.look(latest, started);
        assert_eq!(
            due(&state, later + Duration::from_secs(6)),
            Some(latest),
            "one more save after the snapshot needs a comparison"
        );
    }

    #[test]
    fn only_a_load_for_a_different_screen_can_interrupt_the_wait() {
        let mut state = at_rest();
        state.turns.see_saves();
        state.taken.insert("other".to_owned(), Cancel::new());
        let ticket = state.looks.reading();
        state.begin_selection("other");
        drop(ticket);
        let words = state.turns.asked().expect("selection");
        let now = Instant::now();
        assert_eq!(due(&state, now), None);
        assert!(recorded(&state, words).is_none());
        state.taken.insert("shown".to_owned(), Cancel::new());
        assert_eq!(due(&state, now), Some(words));
        assert!(recorded(&state, words).is_some());
        state.taken.remove("shown");
        assert!(recorded(&state, words).is_none());
        assert_eq!(due(&state, now + Duration::from_secs(10)), Some(words));
    }

    #[test]
    fn a_page_that_ends_or_another_loading_card_releases_the_check() {
        let mut state = at_rest();
        state.turns.see_saves();
        let ticket = state.looks.reading();
        state.begin_selection("other");
        drop(ticket);
        let now = Instant::now();
        let selected = state.turns.asked().expect("selection");
        assert!(recorded(&state, selected).is_none());
        save(&mut state);
        assert!(state.screens.is_loading("unsure"));
        assert_eq!(due(&state, now), Some(selected));
        assert!(recorded(&state, selected).is_some());
        state
            .screens
            .set_condition("unsure", Condition::Current, state.revision);
        assert!(recorded(&state, selected).is_none());
        state.page_ended();
        assert_eq!(due(&state, now), Some(selected));
        assert!(recorded(&state, selected).is_some());
    }

    #[test]
    fn the_picture_can_change_before_the_page_says_it_listens() {
        let mut state = at_rest();
        state.turns.see_saves();
        state.page = Openness::Open;
        state.opening_settled(true);
        let words = state.turns.asked().expect("updated picture");
        let now = Instant::now();
        assert_eq!(due(&state, now), None, "before Listens");
        state.page = Openness::Listening;
        state.listen_afresh();
        let scan = now + Duration::from_secs(1);
        assert!(state.turns.checked_files(scan));
        assert_eq!(due(&state, scan), Some(words));
    }

    #[test]
    fn an_opening_redraw_can_have_new_local_files_and_unchanged_http_inputs() {
        for copied in [false, true] {
            let mut state = at_rest();
            state.turns.see_saves();
            state.page = Openness::Open;
            let after = Instant::now();
            let pending = copied.then(|| {
                state.turns.ask();
                let words = due(&state, after).expect("before the redraw");
                state.turns.begin_look();
                assert!(recorded(&state, words).is_some());
                words
            });
            state.opening_settled(false);
            assert!(state.turns.waits_for_files(), "even before Listens");
            state.page = Openness::Listening;
            state.listen_afresh();
            if let Some(words) = pending {
                state.turns.look(words, after);
            }
            let scan = Instant::now() + Duration::from_millis(1);
            let before = scan + Duration::from_secs(7);
            assert_eq!(
                due(&state, before),
                None,
                "the scan has not ended, copied={copied}"
            );
            state.file_saved(Saved { after, before });
            assert!(state.turns.checked_files(scan));
            let started = before + Duration::from_secs(1);
            let words = due(&state, started).expect("one delayed check");
            state.turns.begin_look();
            state.turns.look(words, started);
            assert!(due(&state, started + Duration::from_secs(30)).is_none());
        }
    }

    #[test]
    fn a_slow_regular_scan_still_leaves_one_check_after_the_redraw() {
        let mut state = at_rest();
        state.turns.see_saves();
        let after = Instant::now();
        state.turns.ask();
        state.listen_afresh();
        let now = after + Duration::from_secs(3);
        let mut checks = 0;
        if let Some(words) = due(&state, now) {
            state.turns.begin_look();
            state.turns.look(words, now);
            checks += 1;
        }
        let before = now + Duration::from_secs(1);
        state.file_saved(Saved { after, before });
        state.turns.checked_files(now);
        for seconds in [1, 6, 12] {
            let started = before + Duration::from_secs(seconds);
            if let Some(words) = due(&state, started) {
                state.turns.begin_look();
                state.turns.look(words, started);
                checks += 1;
            }
        }
        assert_eq!(checks, 1, "one opening check covers the saved font");
        let after = before + Duration::from_secs(13);
        let before = after + Duration::from_secs(1);
        state.file_saved(Saved { after, before });
        assert!(due(&state, before + Duration::from_secs(5)).is_some());
    }

    /// A previous message is inside the watcher's interval. Its comparison has already
    /// read the old content when a second, silent edit lands.
    #[test]
    fn a_look_before_the_last_possible_save_does_not_settle_that_save() {
        for during in [false, true] {
            let mut state = at_rest();
            state.turns.see_saves();
            state.listen_afresh();
            let after = Instant::now();
            state.server_heard(Words::New, false);
            state.server_spoke();
            let words = state.turns.asked().expect("the earlier message");
            state.turns.begin_look();
            let started = Instant::now();
            if !during {
                state.turns.look(words, started);
            }
            let before = started + Duration::from_millis(1);
            state.file_saved(Saved { after, before });
            if during {
                state.turns.look(words, started);
            }
            let retry = before + Duration::from_secs(5);
            let pending = due(&state, retry).unwrap_or_else(|| {
                panic!("the later edit needs a comparison, earlier comparison active: {during}")
            });
            state.turns.begin_look();
            state.turns.look(pending, retry);
            assert_eq!(due(&state, retry + Duration::from_secs(40)), None);
        }
    }

    /// The page listens since a moment, which is no word about the save.
    #[test]
    fn a_save_right_after_the_page_listens_asks_for_a_look_while_others_load() {
        for is_named in [true, false] {
            let mut state = at_rest();
            state.turns.see_saves();
            let after = Instant::now();
            state.listen_afresh();
            if is_named {
                state.server_heard(Words::New, true);
                state.server_spoke();
            }
            state.screens.set_condition("other", Condition::Loading, 1);
            let before = Instant::now();
            state.file_saved(Saved { after, before });
            let soon = before + Duration::from_secs(5);
            assert!(due(&state, soon).is_some(), "a word came: {is_named}");
        }
    }

    /// A server that makes one page has no time for another, and says so to nobody.
    #[test]
    fn a_page_without_an_answer_in_time_loads_again_after_new_answers() {
        let names = ["shown", "broken"].map(str::to_owned).to_vec();
        let mut state = LiveState::new(names, 1);
        state.shown = "shown".to_owned();
        state.page = Openness::Listening;
        state.turns.see_saves();
        state.screens.set_condition("shown", Condition::Current, 1);
        let loads_again = |state: &mut LiveState, seconds: u64| {
            state.server_heard(Words::New, true);
            state.server_spoke();
            let words = due(state, Instant::now() + Duration::from_secs(3600));
            let words = words.expect("a look");
            state.turns.begin_look();
            take_answers(state, ServedAnswers::of(ServedInputs::new()), words);
            state.turns.look(words, Instant::now());
            let Some(turn) = take_turn(state) else {
                return false;
            };
            assert_eq!(turn.screen, "broken");
            state.taken.remove(&turn.screen);
            let began = Instant::now().checked_sub(Duration::from_secs(seconds));
            let outcome = Outcome {
                picture: Err("no answer".to_owned()),
                inputs: ServedInputs::new(),
                refused: Vec::new(),
                failed: Vec::new(),
                document: None,
                began: began.expect("a time before"),
                kept: None,
            };
            take_load(
                state,
                &turn.screen,
                outcome,
                turn.first_picture_at,
                turn.last_news,
            );
            true
        };
        // Not a save: each new word shortly after one is news.
        let news = |state: &mut LiveState| {
            state.server_heard(Words::New, false);
            state.server_spoke();
        };
        assert!(loads_again(&mut state, 0), "the first time");
        assert!(!loads_again(&mut state, 0), "it was refused at once");
        news(&mut state);
        assert!(loads_again(&mut state, 30));
        assert!(loads_again(&mut state, 30));
        assert!(loads_again(&mut state, 30));
        assert!(!loads_again(&mut state, 30), "not for ever");
        news(&mut state);
        assert!(loads_again(&mut state, 0));
        assert!(!loads_again(&mut state, 0));
    }

    #[test]
    fn a_page_with_a_clock_makes_dui_ask_more_and_more_rarely() {
        let mut state = at_rest();
        state.turns.see_saves();
        let start = Instant::now();
        let looks = (0..3600).filter(|second| {
            let now = start + Duration::from_secs(*second);
            state.turns.drew_by_itself(now);
            let Some(words) = due(&state, now) else {
                return false;
            };
            state.turns.begin_look();
            state.turns.look(words, now);
            true
        });
        let looks = looks.count();
        // Nine until the wait has grown to its limit of 640 seconds, and then one for each of these.
        assert!((5..=14).contains(&looks), "{looks} looks in an hour");
    }

    #[test]
    fn viewers_hear_only_of_what_changes_for_them() {
        let mut state = at_rest();
        state.update(10, |_| {});
        assert_eq!(state.revision, 10, "another screen is open");
        for revision in 11..20 {
            state.update(revision, |state| state.server_heard(Words::Repeated, true));
            state.update(revision, LiveState::server_repeated);
        }
        assert_eq!(state.revision, 10, "words that change no card");
        assert!(
            state
                .turns
                .due(Instant::now() + Duration::from_secs(9), false)
                .is_some()
        );
        state.update(20, |state| {
            let revision = state.revision;
            let loading = Condition::Loading;
            state.screens.set_condition("other", loading, revision);
        });
        assert_eq!(state.revision, 20);
        let told = state.screens.report(Some(10));
        assert_eq!(told.len(), 1);
        assert_eq!(told[0]["screen"], "other");
    }

    #[test]
    fn a_save_while_the_map_fills_reaches_every_screen() {
        for count in [10, 40] {
            for saved_after in [1, count / 2, count - 1] {
                let questions = questions_while_the_map_fills(count, Some(saved_after));
                // The words of the next seconds can be about the save, and `now` stands still here.
                println!("{questions} for {count} screens and a save after {saved_after}");
            }
        }
    }

    #[test]
    fn without_a_watch_for_saves_an_answer_to_dui_can_be_a_save() {
        for sees_saves in [true, false] {
            let mut state = at_rest();
            if sees_saves {
                state.turns.see_saves();
            }
            state.server_heard(Words::Repeated, true);
            state.server_repeated();
            let asked = until_rest(&mut state, Some("broken"), |_| {});
            assert!(asked.looks > 0, "{asked:?}");
            assert_eq!(asked.loads.is_empty(), sees_saves, "{asked:?}");
        }
    }

    /// Such a page tries again for ever.
    #[test]
    fn a_page_that_cannot_connect_gives_nothing_another_turn() {
        let mut state = at_rest();
        let before = state.last_news;
        for end in [LiveState::server_spoke, LiveState::server_repeated] {
            state.server_heard(Words::Nothing, false);
            end(&mut state);
            let asked = until_rest(&mut state, Some("broken"), |_| {});
            assert_eq!(asked, Asked::default());
            assert_eq!(state.last_news, before);
        }
    }

    #[test]
    fn what_the_server_repeats_holds_no_screen_back() {
        let mut state = LiveState::new(vec!["shown".to_owned()], 1);
        state.page = Openness::Listening;
        state.server_heard(Words::New, false);
        state.server_spoke();
        let look = |state: &mut LiveState| {
            let words = state.turns.asked().expect("a new word");
            state.turns.look(words, Instant::now());
        };
        look(&mut state);
        let before = state.last_news;
        for _ in 0..3 {
            state.server_heard(Words::Repeated, false);
            assert!(state.turns.hears_only_repeats());
            state.server_repeated();
            assert!(state.turns.are_free(Instant::now()));
            assert_eq!(state.last_news, before, "it is no save");
        }
        state.server_heard(Words::New, false);
        look(&mut state);
    }

    #[test]
    fn a_load_beside_a_save_is_checked_also_while_a_file_is_broken() {
        let mut state = listening_while_a_file_is_broken();
        let before = state.last_news;
        let loaded = inputs("/slow.js", Some("1"));
        state.server_heard(Words::New, false);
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
        state.server_heard(Words::New, false);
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

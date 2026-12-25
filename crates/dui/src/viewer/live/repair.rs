//! Waits for another version of a page that ended: broken, never at rest, or drawn from files that
//! the server gives without a word about their changes.

use super::{Inner, Outcome, ended};
use crate::served_inputs::{Reach, ServedInput, ServedInputs, ask, digest, reach};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use url::Url;

/// How soon a script that the server refuses is asked for again, or one that broke the page. The
/// pause grows: a server can write the mistake into the developer's terminal for each question.
const REPAIR_CHECK: Duration = Duration::from_millis(250);
const LATEST_REPAIR_CHECK: Duration = Duration::from_secs(1);
/// How often everything that a broken page loaded is asked for at first, and how often a script that
/// broke it after a while.
const WHOLE_CHECK: Duration = Duration::from_secs(2);
/// How often everything is asked for after a while.
const LATE_CHECK: Duration = Duration::from_secs(5);
/// How long to wait for a refused script. The script that names it may be the one that is repaired.
const REPAIR_WAIT: Duration = Duration::from_secs(10);
/// How long a page that ended without a word of what it loaded waits, for a change of what is known
/// of the server. A busy machine can be the reason for such an end.
const UNNAMED_WAIT: Duration = Duration::from_secs(30);
/// How often a server that tells its pages nothing is asked for another version of a drawn one.
const BUILD_CHECK: Duration = Duration::from_secs(1);
/// How many files of a drawn page are asked for in that time. A new build nearly always names its
/// files in a new document, so only that is asked for each time.
const BUILD_FILES: u32 = 8;
/// How many files are asked for often after a page broke that names no script as the reason.
const LIKELY_FILES: usize = 8;

/// Opens a page with `run`, after one with the same files did not come to rest. As soon as the
/// server has another version of a file that the `stuck` one loaded, this ends the opening and
/// gives nothing. `run` gets the flag that ends it, and one to set when the page is at rest.
pub(super) fn unless_repaired<T>(
    inner: &Inner,
    screen: &str,
    stuck: Option<&Ended>,
    cancel: &Arc<AtomicBool>,
    run: impl FnOnce(&Arc<AtomicBool>, &AtomicBool) -> T,
) -> Option<T> {
    let at_rest = AtomicBool::default();
    let Some(stuck) = stuck else {
        return Some(run(cancel, &at_rest));
    };
    let attempt = Arc::<AtomicBool>::default();
    let (repaired, over) = (AtomicBool::default(), AtomicBool::default());
    let goes_on = || !ended(cancel) && !ended(&over);
    let end = thread::scope(|scope| {
        scope.spawn(|| {
            let opens = || goes_on() && !ended(&at_rest);
            if has_changed(inner, screen, stuck, &opens) {
                repaired.store(true, Ordering::SeqCst);
            }
            while goes_on() && !ended(&repaired) {
                thread::sleep(REPAIR_CHECK);
            }
            attempt.store(true, Ordering::SeqCst);
        });
        let end = run(&attempt, &at_rest);
        over.store(true, Ordering::SeqCst);
        end
    });
    (!ended(&repaired)).then_some(end)
}

/// What a page has loaded of `inputs` that its picture does not show yet. It has older files as well,
/// which may have another version for as long as it is open.
pub(super) fn newer_than_pictured(
    inner: &Inner,
    screen: &str,
    mut inputs: ServedInputs,
) -> ServedInputs {
    let pictured = inner.lock().map(|state| state.screens.loaded(screen));
    let pictured = pictured.unwrap_or_default();
    inputs.retain(|input, answer| !input.is_document() && pictured.get(input) != Some(answer));
    inputs
}

/// Waits while a page computes for long over `loaded`, which is newer than its picture. True as soon
/// as the server has another version of that: the page cannot hear of it.
pub(super) fn is_overtaken(
    inner: &Inner,
    screen: &str,
    loaded: ServedInputs,
    computes: &dyn Fn() -> bool,
) -> bool {
    let page = Ended {
        likely: loaded.keys().take(LIKELY_FILES).cloned().collect(),
        loaded,
        is_drawn: false,
    };
    !page.loaded.is_empty() && has_changed(inner, screen, &page, computes)
}

/// Waits until the server answers `script`, for a while.
pub(super) fn wait_for_repair(origin: &Url, script: &ServedInput, cancel: &AtomicBool) {
    let started = Instant::now();
    let mut pause = REPAIR_CHECK;
    while !ended(cancel) && started.elapsed() < REPAIR_WAIT {
        thread::sleep(pause);
        pause = (pause * 2).min(LATEST_REPAIR_CHECK);
        let answers = ask(origin, [script.clone()].into(), |_, _| ());
        if answers.is_some_and(|answers| answers.get(script) == Some(&Some(()))) {
            return;
        }
    }
}

/// What is asked for after a page ended: the same scripts would come to the same again.
pub(super) struct Ended {
    pub(super) loaded: ServedInputs,
    /// What most likely says that the page is another one: the scripts that broke it, or the
    /// document of a drawn page. They are asked for more often than the others: a developer's
    /// server can have a file for each module.
    likely: Vec<ServedInput>,
    is_drawn: bool,
}

impl Ended {
    pub(super) fn of(end: &Outcome) -> Self {
        if end.picture.is_ok() {
            return Self::drawn(end.inputs.clone());
        }
        Self {
            loaded: end.inputs.clone(),
            likely: end.failed.clone(),
            is_drawn: false,
        }
    }

    /// A page with a picture that `loaded` all of this.
    pub(super) fn drawn(loaded: ServedInputs) -> Self {
        let documents = loaded.keys().filter(|it| it.is_document());
        Self {
            likely: documents.cloned().collect(),
            loaded,
            is_drawn: true,
        }
    }

    /// How long to leave the server alone after it was asked for what is likely, or for everything
    /// the page loaded, which took it `round`. The longer an error stands, the longer; the next
    /// build of a page that is drawn can come at any time.
    fn pause_after(&self, is_whole: bool, waited: Duration, round: Duration) -> Duration {
        let pause = match (self.is_drawn, is_whole) {
            (true, false) => return BUILD_CHECK,
            (false, false) => return (waited / 20).clamp(REPAIR_CHECK, WHOLE_CHECK),
            (true, true) => {
                let files = u32::try_from(self.loaded.len()).unwrap_or(u32::MAX);
                let pause = BUILD_CHECK.saturating_mul(files) / BUILD_FILES;
                pause.clamp(BUILD_CHECK, LATE_CHECK)
            }
            (false, true) => (waited / 10).clamp(WHOLE_CHECK, LATE_CHECK),
        };
        pause.max(round * 4)
    }
}

/// Waits until the server has another version of something that the ended `page` loaded. A page that
/// listens to its server stays open and never gets here. False when nothing changed in a page that
/// names nothing it loaded, or when it is not wanted any more.
pub(super) fn has_changed(
    inner: &Inner,
    screen: &str,
    page: &Ended,
    is_wanted: &dyn Fn() -> bool,
) -> bool {
    let is_named = !page.loaded.is_empty();
    let mut likely = page.likely.clone();
    let known = inner.lock().map(|state| {
        let pictured = state.screens.loaded(screen);
        if likely.is_empty() {
            // What came after the last picture is what broke the page.
            let newer = page.loaded.iter();
            let newer = newer.filter(|(input, answer)| pictured.get(input) != Some(answer));
            likely.extend(newer.map(|(input, _)| input.clone()).take(LIKELY_FILES));
        }
        let mut known = [&page.loaded, &pictured, &state.answers].into_iter();
        known
            .find(|inputs| !inputs.is_empty())
            .cloned()
            .unwrap_or_default()
    });
    let known = known.unwrap_or_default();
    let started = Instant::now();
    let mut likely_at = started;
    let mut all_at = started + page.pause_after(true, Duration::ZERO, Duration::ZERO);
    while is_wanted() && (is_named || started.elapsed() < UNNAMED_WAIT) {
        thread::sleep(REPAIR_CHECK);
        let round = Instant::now();
        let is_whole = round >= all_at;
        let wanted: BTreeSet<_> = if is_whole {
            known.keys().cloned().collect()
        } else if round >= likely_at {
            likely.iter().cloned().collect()
        } else {
            BTreeSet::new()
        };
        if wanted.is_empty() {
            continue;
        }
        let now = ask(&inner.common.origin, wanted, |_, body| digest(&body));
        if now.is_some_and(|now| reach(&known, &now) != Reach::Same) {
            return true;
        }
        let next = Instant::now() + page.pause_after(is_whole, started.elapsed(), round.elapsed());
        if is_whole {
            all_at = next;
        } else {
            likely_at = next;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::Ended;
    use crate::served_inputs::{ServedInput, ServedInputs};
    use std::time::Duration;

    fn loaded(files: usize) -> ServedInputs {
        let input = |file| ServedInput {
            url: format!("http://localhost/{file}.js"),
            destination: "script".to_owned(),
        };
        (0..files).map(|file| (input(file), None)).collect()
    }

    #[test]
    fn the_server_is_asked_more_rarely_the_longer_an_error_stands() {
        let page = |is_drawn, files| Ended {
            loaded: loaded(files),
            likely: Vec::new(),
            is_drawn,
        };
        let pauses = |is_drawn, is_whole| {
            [0, 20, 40, 600].map(|waited| {
                let round = Duration::from_millis(100);
                let waited = Duration::from_secs(waited);
                let pause = page(is_drawn, 1).pause_after(is_whole, waited, round);
                pause.as_millis()
            })
        };
        assert_eq!(pauses(false, false), [250, 1000, 2000, 2000]);
        assert_eq!(pauses(false, true), [2000, 2000, 4000, 5000]);
        // The next build can come at any time.
        assert_eq!(pauses(true, true), [1000; 4]);
        assert_eq!(pauses(true, false), [1000; 4]);
        // A site of many files is not fetched as a whole each time.
        let of_site = |files| page(true, files).pause_after(true, Duration::ZERO, Duration::ZERO);
        assert_eq!(
            [1, 8, 20, 60].map(|files| of_site(files).as_millis()),
            [1000, 1000, 2500, 5000]
        );
        // A slow server is left alone for longer.
        let slow = page(false, 1).pause_after(true, Duration::ZERO, Duration::from_secs(3));
        assert_eq!(slow, Duration::from_secs(12));
    }
}

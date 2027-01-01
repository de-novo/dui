//! Waits for another version of a page that ended: broken, never at rest, or drawn from files that
//! the server gives without a word about their changes.

use super::{Inner, Outcome, ended};
use crate::served_inputs::{
    Reach, ServedInput, ServedInputs, ask, ask_some, at_once, digest, reach,
};
use dui_render_browserless::budget::resource_limit_of;
use std::{
    borrow::Cow,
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
    // The broken page may have loaded both the old entry and a hot update
    // under a versioned address. Check what the entry serves *before* opening
    // its replacement. The update that caused the failure is not a repair.
    let mut baseline = Cow::Borrowed(stuck);
    if stuck.is_at_the_limit() {
        baseline.to_mut().limit = Some(inner.save_count());
    }
    let aliases = changed_aliases(&stuck.loaded);
    if !aliases.is_empty() {
        baseline.to_mut().loaded.extend(ask_some(
            &inner.common.origin,
            aliases,
            &at_once,
            |_, body| digest(&body),
        ));
    }
    let attempt = Arc::<AtomicBool>::default();
    let (repaired, over) = (AtomicBool::default(), AtomicBool::default());
    let goes_on = || !ended(cancel) && !ended(&over);
    let end = thread::scope(|scope| {
        scope.spawn(|| {
            let opens = || goes_on() && !ended(&at_rest);
            if has_changed(inner, screen, &baseline, &opens) {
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

fn changed_aliases(loaded: &ServedInputs) -> BTreeSet<ServedInput> {
    loaded
        .iter()
        .filter_map(|(version, answer)| {
            if !version.is_text() || version.is_document() || answer.is_none() {
                return None;
            }
            let (url, _) = version.url.split_once('?')?;
            let entry = ServedInput {
                url: url.to_owned(),
                destination: version.destination.clone(),
            };
            loaded
                .get(&entry)
                .is_some_and(|old| old != answer)
                .then_some(entry)
        })
        .collect()
}

/// Waits while a page computes for long, after a change of what it loaded into `inputs`. Gives the
/// answers of the server as soon as one is another version of what came with that change: the page
/// cannot hear of it.
pub(super) fn is_overtaken(
    inner: &Inner,
    screen: &str,
    inputs: &ServedInputs,
    computes: &(dyn Fn() -> bool + Sync),
) -> Option<ServedInputs> {
    let pictured = inner.lock().map(|state| state.screens.loaded(screen));
    let mut loaded = inputs.clone();
    // The page has older files as well, which may have another version for as long as it is open.
    loaded.retain(|input, answer| {
        !input.is_document() && pictured.as_ref().and_then(|it| it.get(input)) != Some(answer)
    });
    let page = Ended {
        likely: loaded.keys().take(LIKELY_FILES).cloned().collect(),
        loaded,
        is_drawn: false,
        limit: None,
    };
    let is_named = !page.loaded.is_empty();
    is_named.then(|| newer_answers(inner, screen, &page, computes))?
}

/// Waits until the server answers `script`, for a while.
pub(super) fn wait_for_repair(origin: &Url, script: &ServedInput, cancel: &AtomicBool) {
    let started = Instant::now();
    let mut pause = REPAIR_CHECK;
    while !ended(cancel) && started.elapsed() < REPAIR_WAIT {
        thread::sleep(pause);
        pause = (pause * 2).min(LATEST_REPAIR_CHECK);
        let answers = ask(origin, [script.clone()].into(), &at_once, |_, _| ());
        if answers.is_some_and(|answers| answers.get(script) == Some(&Some(()))) {
            return;
        }
    }
}

/// What is asked for after a page ended: the same scripts would come to the same again.
#[derive(Clone)]
pub(super) struct Ended {
    pub(super) loaded: ServedInputs,
    /// What most likely says that the page is another one: the scripts that broke it, or the
    /// document of a drawn page. They are asked for more often than the others: a developer's
    /// server can have a file for each module.
    likely: Vec<ServedInput>,
    is_drawn: bool,
    /// For a page that used up its computing time or its memory: how many saves were seen when it
    /// was opened.
    limit: Option<u64>,
}

impl Ended {
    /// The `end` of a page that was opened after that many `saves`.
    pub(super) fn of(end: &Outcome, saves: u64) -> Self {
        let Err(reason) = &end.picture else {
            return Self::drawn(end.inputs.clone());
        };
        Self {
            loaded: end.inputs.clone(),
            likely: end.failed.clone(),
            is_drawn: false,
            limit: is_limit(reason).then_some(saves),
        }
    }

    pub(super) fn is_at_the_limit(&self) -> bool {
        self.limit.is_some()
    }

    /// A page with a picture that `loaded` all of this.
    pub(super) fn drawn(loaded: ServedInputs) -> Self {
        let documents = loaded.keys().filter(|it| it.is_document());
        Self {
            likely: documents.cloned().collect(),
            loaded,
            is_drawn: true,
            limit: None,
        }
    }

    /// The scripts and stylesheets of a page that `loaded` all of this. A question for a document
    /// can reach the pages that the developer has open, so no clock asks for one.
    pub(super) fn without_documents(mut loaded: ServedInputs) -> Self {
        loaded.retain(|input, _| !input.is_document());
        Self {
            likely: Vec::new(),
            loaded,
            is_drawn: false,
            limit: None,
        }
    }

    /// Keep the repair state of this page while ignoring its changing document.
    pub(super) fn into_subresources(mut self) -> Option<Self> {
        self.loaded.retain(|input, _| !input.is_document());
        self.likely.retain(|input| !input.is_document());
        (!self.loaded.is_empty()).then_some(self)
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

/// Whether a page with this `reason` ended because it computed for too long or took too much memory.
/// The numbers in it differ each time. A machine that makes a process wait is another reason.
fn is_limit(reason: &str) -> bool {
    matches!(resource_limit_of(reason), Some("cpu-time" | "memory"))
}

/// Waits until the server has another version of something that the ended `page` loaded. A page that
/// listens to its server stays open and never gets here. False when nothing changed in a page that
/// names nothing it loaded, or when it is not wanted any more.
///
/// A page at its limit costs that much each time, and a server can write each document anew. So only
/// a save or another version of its scripts and stylesheets counts for one, however long that takes.
pub(super) fn has_changed(
    inner: &Inner,
    screen: &str,
    page: &Ended,
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> bool {
    let Some(saves) = page.limit else {
        return newer_answers(inner, screen, page, is_wanted).is_some();
    };
    let is_saved = || inner.save_count() != saves;
    let waits = || is_wanted() && !is_saved();
    newer_answers(inner, screen, page, &waits).is_some() || is_wanted() && is_saved()
}

/// The answers that showed what [`has_changed`] waits for.
fn newer_answers(
    inner: &Inner,
    screen: &str,
    page: &Ended,
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Option<ServedInputs> {
    let is_patient = !page.loaded.is_empty() || page.is_at_the_limit();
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
    let mut known = known.unwrap_or_default();
    if page.is_at_the_limit() {
        known.retain(|input, _| !input.is_document());
        likely.retain(|input| !input.is_document());
    }
    let started = Instant::now();
    let mut likely_at = started;
    let mut all_at = started + page.pause_after(true, Duration::ZERO, Duration::ZERO);
    while is_wanted() && (is_patient || started.elapsed() < UNNAMED_WAIT) {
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
        let may_ask = || inner.wait_for_quiet(is_wanted);
        let now = ask(&inner.common.origin, wanted, &may_ask, |_, body| {
            digest(&body)
        });
        if let Some(now) = now.filter(|now| reach(&known, now) != Reach::Same) {
            return Some(now);
        }
        let next = Instant::now() + page.pause_after(is_whole, started.elapsed(), round.elapsed());
        if is_whole {
            all_at = next;
        } else {
            likely_at = next;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Ended, changed_aliases, is_limit};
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
    fn ignoring_the_document_keeps_the_failed_script_and_the_save_at_the_limit() {
        let document = ServedInput {
            url: "http://localhost/".into(),
            destination: "document".into(),
        };
        let script = ServedInput {
            url: document.url.clone(),
            destination: "script".into(),
        };
        let page = Ended {
            loaded: [
                (document.clone(), None),
                (script.clone(), Some("broken".into())),
            ]
            .into(),
            likely: vec![document.clone(), script.clone()],
            is_drawn: false,
            limit: Some(7),
        };
        let page = page.into_subresources().expect("script is still watched");
        assert_eq!(page.likely, std::slice::from_ref(&script));
        assert_eq!(page.loaded, [(script, Some("broken".into()))].into());
        assert_eq!(page.limit, Some(7));
        assert!(!page.is_drawn);

        let document_only = Ended::drawn([(document, None)].into());
        assert!(document_only.into_subresources().is_none());
    }

    #[test]
    fn a_limit_is_known_by_its_kind_and_not_by_its_numbers() {
        for reason in [
            "timeout-exceeded: cpu time 10010 ms exceeds the 10000 ms work budget",
            "timeout-exceeded: cpu time 10050 ms exceeds the 10000 ms work budget; the page did not \
             come to rest after a change",
            "memory-cap-exceeded: rss 9 bytes exceeds 8 bytes",
        ] {
            assert!(is_limit(reason), "{reason}");
        }
        for reason in [
            "timeout-exceeded: wall-clock backstop 60000 ms reached with 5 ms cpu time",
            "execution-crashed: worker exited with 1",
            "The server refuses /main.js",
        ] {
            assert!(!is_limit(reason), "{reason}");
        }
    }

    #[test]
    fn only_a_previously_loaded_entry_with_a_different_update_needs_a_fresh_baseline() {
        let script = |name: &str| ServedInput {
            url: format!("http://localhost/{name}"),
            destination: "script".into(),
        };
        let mut inputs = ServedInputs::from([
            (script("entry.js"), Some("previous".into())),
            (script("entry.js?2"), Some("broken".into())),
            (script("other.js"), Some("same".into())),
            (script("other.js?2"), Some("same".into())),
            (script("only.js?2"), Some("new".into())),
            (script("missing.js?2"), None),
            (script("missing.js"), Some("present".into())),
        ]);
        assert_eq!(changed_aliases(&inputs), [script("entry.js")].into());
        inputs.insert(script("entry.js"), Some("broken".into()));
        assert!(changed_aliases(&inputs).is_empty());
    }

    #[test]
    fn the_server_is_asked_more_rarely_the_longer_an_error_stands() {
        let page = |is_drawn, files| Ended {
            loaded: loaded(files),
            likely: Vec::new(),
            is_drawn,
            limit: None,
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

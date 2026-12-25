//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{Condition, Inner, Outcome, ended, screens::Restylable};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::{Reach, ServedInput, ServedInputs, ask, digest, reach},
    served_page::ServedPage,
    viewer::{
        executed_card::{executed_card, expansion_request},
        execution::ExecutionWork,
    },
};
use dui_core::source_model::{SourceModel, share_styles};
use dui_expand::ExpandOptions;
use dui_ports::FollowEnd;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

const RETRY: Duration = Duration::from_secs(1);
/// How often a script that the server refuses is asked for, or one that broke the page.
const REPAIR_CHECK: Duration = Duration::from_millis(250);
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

/// Follows the page of `screen` until `cancel`, over reloads and restarts of the server.
pub(super) fn follow(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) {
    let origin = &inner.common.origin;
    let say = |condition: Condition| {
        inner.change(cancel, |state| {
            let revision = state.revision;
            state.screens.set_condition(screen, condition, revision);
        });
    };
    let folder = tempfile::tempdir().ok();
    let opened_with = folder.map(|folder| (folder.path().join("opened-with"), folder));
    while !ended(cancel) {
        let mut opened = false;
        let mut lost = None;
        // What the page loaded, once it ended.
        let mut last = None;
        let end = inner.source.work(screen, &inner.frame).and_then(|work| {
            let mut page = Page::open(origin, work, cancel)?;
            page.execute.opened_with = opened_with.as_ref().map(|(file, _)| file.clone());
            browserless_expand::served_model(page.model(), &page.request(), &mut |step| {
                let outcome = page.outcome(step);
                if let Some((end, _)) = &outcome {
                    last = Some(Ended::of(end));
                }
                let goes_on = inner.change(cancel, |state| {
                    let revision = state.revision;
                    if let Some((outcome, sheets)) = outcome {
                        let missing = state.screens.finish(screen, outcome, revision);
                        // A page that is open already takes in the repair by itself.
                        lost = missing.filter(|_| !opened);
                        if lost.is_none() {
                            state.sheets = sheets;
                        }
                    }
                    state.server_spoke();
                });
                opened = true;
                goes_on && lost.is_none()
            })
        });
        if let Some(script) = lost {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        match end {
            Ok(FollowEnd::Stopped) => return,
            // The server asked for the whole page again.
            Ok(FollowEnd::Reload) => {
                inner.change(cancel, |state| state.last_word = Some(Instant::now()));
                say(Condition::Loading);
            }
            // The picture is right while a fresh page opens, but not what was wrong before.
            Ok(FollowEnd::Renewed) => {
                inner.change(cancel, |state| {
                    let revision = state.revision;
                    state.screens.forget_failure(screen, revision);
                });
            }
            Ok(FollowEnd::Closed) => match last {
                // The card has the reason already, or the picture of a page that nothing keeps
                // open: a server of built files tells it nothing.
                Some(page) => {
                    if has_changed(inner, screen, &page, cancel) {
                        // What comes next is about the new version, also when that is refused.
                        inner.change(cancel, |state| state.server_spoke());
                        say(Condition::Loading);
                    }
                }
                None => {
                    // Its process ended by itself. An error of the page has an outcome.
                    let reason = "the process that runs the page ended before its first picture";
                    say(Condition::Failed(format!("{reason}; it is started again")));
                    thread::sleep(RETRY);
                }
            },
            Err(reason) => {
                say(Condition::Failed(reason));
                thread::sleep(RETRY);
            }
        }
    }
}

/// Waits until the server answers `script`, for a while.
fn wait_for_repair(origin: &Url, script: &ServedInput, cancel: &AtomicBool) {
    let started = Instant::now();
    while !ended(cancel) && started.elapsed() < REPAIR_WAIT {
        thread::sleep(REPAIR_CHECK);
        let answers = ask(origin, [script.clone()].into(), |_, _| ());
        if answers.is_some_and(|answers| answers.get(script) == Some(&Some(()))) {
            return;
        }
    }
}

/// What is asked for after a page ended: the same scripts would come to the same again.
struct Ended {
    loaded: ServedInputs,
    /// What most likely says that the page is another one: the scripts that broke it, or the
    /// document of a drawn page. They are asked for more often than the others: a developer's
    /// server can have a file for each module.
    likely: Vec<ServedInput>,
    is_drawn: bool,
}

impl Ended {
    fn of(end: &Outcome) -> Self {
        let is_drawn = end.picture.is_ok();
        Self {
            loaded: end.inputs.clone(),
            likely: if is_drawn {
                let loaded = end.inputs.keys();
                loaded.filter(|it| it.is_document()).cloned().collect()
            } else {
                end.failed.clone()
            },
            is_drawn,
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
/// names nothing it loaded.
fn has_changed(inner: &Inner, screen: &str, page: &Ended, cancel: &AtomicBool) -> bool {
    let is_named = !page.loaded.is_empty();
    let known = inner.lock().map(|state| {
        let pictured = state.screens.loaded(screen);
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
    while !ended(cancel) && (is_named || started.elapsed() < UNNAMED_WAIT) {
        thread::sleep(REPAIR_CHECK);
        let round = Instant::now();
        let is_whole = round >= all_at;
        let wanted: BTreeSet<_> = if is_whole {
            known.keys().cloned().collect()
        } else if round >= likely_at {
            page.likely.iter().cloned().collect()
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

/// Loads the page of `screen` once.
pub(super) fn load(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) -> Outcome {
    let mut end = None;
    let loaded = inner.source.work(screen, &inner.frame).and_then(|work| {
        let page = Page::open(&inner.common.origin, work, cancel)?;
        let request = page.request();
        let document = browserless_expand::load_served_model(page.model(), &request, |step| {
            end = page.outcome(step);
        })?;
        Ok(document.map(|document| KeptPage { page, document }))
    });
    let (kept, reason) = match loaded {
        Ok(kept) => (kept, "no picture".to_owned()),
        Err(reason) => (None, reason),
    };
    let mut outcome = end.map_or_else(
        || Outcome {
            picture: Err(reason),
            inputs: ServedInputs::default(),
            refused: Vec::new(),
            failed: Vec::new(),
            kept: None,
        },
        |(outcome, _)| outcome,
    );
    outcome.kept = kept.map(|page| Arc::new(page) as Arc<dyn Restylable>);
    outcome
}

/// A page that was loaded once, to be drawn again with other stylesheets.
struct KeptPage {
    page: Page,
    document: KeptDocument,
}

impl Restylable for KeptPage {
    fn reached_by(&self, restyle: &Restyle) -> bool {
        restyle.change.may_reach(self.document.elements())
    }

    fn is_refuted(&self) -> bool {
        self.document.is_refuted()
    }

    fn restyled(&self, swaps: &SheetSwaps) -> Result<(Arc<[u8]>, Value), String> {
        let request = self.page.request();
        let step = self.document.restyled(self.page.model(), &request, swaps)?;
        let (outcome, _) = self.page.outcome(step).ok_or("no picture")?;
        outcome.picture
    }
}

/// The page that the server has for a screen, with everything that its execution needs.
struct Page {
    work: ExecutionWork,
    model_path: PathBuf,
    inputs: Option<Value>,
    expand: ExpandOptions,
    execute: ExecuteOptions,
    /// The results name files in the folder of the page.
    _served: ServedPage,
}

impl Page {
    fn open(origin: &Url, work: ExecutionWork, cancel: &Arc<AtomicBool>) -> Result<Self, String> {
        let (inputs, expand) = expansion_request(&work)?;
        let served = ServedPage::open(origin, work.route.as_deref().unwrap_or("/"))?;
        let mut execute = ExecuteOptions {
            archive_navigation: true,
            route: work.route.clone(),
            language: expand.values.environment.language.clone(),
            cancellation: Some(Arc::clone(cancel)),
            ..ExecuteOptions::default()
        };
        served.select(&mut execute);
        Ok(Self {
            model_path: work.archive_root.join("source-model.json"),
            work,
            inputs,
            expand,
            execute,
            _served: served,
        })
    }

    fn model(&self) -> &SourceModel {
        self.work.model.source()
    }

    fn request(&self) -> PrepareModelRequest<'_> {
        PrepareModelRequest {
            model_path: &self.model_path,
            component: &self.work.component,
            inputs: self.inputs.as_ref(),
            state: self.work.state.as_deref(),
            width: Some(self.work.width),
            height: self.work.height,
            model_sha256: None,
            options: &self.execute,
            expand_options: Some(&self.expand),
        }
    }

    /// The end of a step and the stylesheets of the document; nothing for a word of the server
    /// that changed nothing.
    fn outcome(&self, step: ServedStep<'_>) -> Option<(Outcome, Vec<Arc<str>>)> {
        let ServedStep::Settled(mut prepared, mut times) = step else {
            return None;
        };
        let served = std::mem::take(&mut prepared.served);
        let picture = match prepared.failure.take() {
            Some(reason) => Err(reason),
            None => {
                let started = Instant::now();
                leave_rules_out(&mut prepared);
                executed_card(
                    *prepared,
                    &self.model_path,
                    &self.work.asset_root,
                    &self.expand,
                )
                .and_then(|card| sent_model(card.model))
                .map(|model| {
                    times["fileMs"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                    times["atMs"] = json!(epoch_ms());
                    times["asked"] = json!(served.asked);
                    (model.into(), times)
                })
            }
        };
        let outcome = Outcome {
            picture,
            inputs: served.inputs,
            refused: served.refused,
            failed: served.failed,
            kept: None,
        };
        Some((outcome, served.sheets))
    }
}

/// The rules of all sheets are what the styles were made of; a picture needs only the styles.
fn leave_rules_out(prepared: &mut ExecutionPreparation<'_>) {
    if let Some(PreparedExpansion::Expanded(expanded)) = &mut prepared.expanded {
        expanded.model.built_css_cascade = None;
    }
}

/// The model as the viewers get it and as it is kept here for each screen.
fn sent_model(mut model: Value) -> Result<Vec<u8>, String> {
    if let Some(fields) = model.as_object_mut() {
        // A model from the cache still has them.
        fields.remove("builtCssCascade");
    }
    serde_json::to_vec(&share_styles(model)).map_err(|error| error.to_string())
}

fn epoch_ms() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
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

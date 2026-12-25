//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{
    Condition, Inner, Openness, Outcome, ended,
    follower::{Broken, Follower},
    kept::Restylable,
};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep, StaysOpen,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::{Reach, ServedFacts, ServedInput, ServedInputs, ask, digest, reach},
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
/// How soon a script that the server refuses is asked for again, or one that broke the page. The
/// pause grows: a server can write the mistake into the developer's terminal for each question.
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

/// What the page of a screen says while it is opened and stays open.
pub(super) enum PageStep {
    Heard,
    Unchanged,
    /// The end of an execution and the stylesheets of the document.
    Settled(Outcome, Vec<Arc<str>>),
    Opened(Option<Box<ServedFacts>>),
    Listens,
}

pub(super) type TakeStep<'t> = &'t mut dyn FnMut(PageStep) -> bool;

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
    let opened_with = opened_with.as_ref().map(|(file, _)| file);
    // A page that was kept for the picture saves the first one of two executions.
    let mut is_kept_right = true;
    let mut missed = ServedInputs::new();
    while !ended(cancel) {
        let mut follower = Follower::new(inner, screen, cancel);
        let stays = StaysOpen {
            cancellation: Arc::clone(cancel),
            opened_with: opened_with.cloned(),
        };
        let kept = is_kept_right.then(|| follower.kept()).flatten();
        let mut take = |step: PageStep| follower.take(step, &missed);
        let end = match kept {
            Some((page, is_drawn)) => page.follow(stays, is_drawn, &mut take),
            None => inner
                .source
                .work(screen, &inner.frame)
                .and_then(|work| Page::open(origin, work, cancel)?.follow(stays, &mut take)),
        };
        let Follower {
            lost,
            broken,
            missed: newly_missed,
            ..
        } = follower;
        is_kept_right = newly_missed.is_some();
        // A page that ended takes nothing in any more.
        inner.change(cancel, |state| {
            state.turns.rest();
            state.page = Openness::Opening;
        });
        if let Some(script) = lost {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        if let Some(newly_missed) = newly_missed {
            missed.extend(newly_missed);
            say(Condition::Loading);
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
            Ok(FollowEnd::Closed) => after_the_end(inner, screen, broken, cancel),
            Err(reason) => {
                say(Condition::Failed(reason));
                thread::sleep(RETRY);
            }
        }
    }
}

/// Waits after a page that ended by itself until it makes sense to open it again.
fn after_the_end(inner: &Inner, screen: &str, broken: Option<Broken>, cancel: &AtomicBool) {
    let say = |condition: Condition| {
        inner.change(cancel, |state| {
            let revision = state.revision;
            state.screens.set_condition(screen, condition, revision);
        });
    };
    match broken {
        // The card has the reason already.
        Some((loaded, scripts)) => {
            if has_changed(inner, screen, (&loaded, &scripts), cancel) {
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
    }
}

/// How long to leave the server alone after it was asked for the scripts that broke a page, or for
/// everything the page loaded, which took it `round`. The longer the error stands, the longer.
fn pause_after(is_whole: bool, waited: Duration, round: Duration) -> Duration {
    if is_whole {
        let pause = (waited / 10).clamp(WHOLE_CHECK, LATE_CHECK);
        pause.max(round * 4)
    } else {
        (waited / 20).clamp(REPAIR_CHECK, WHOLE_CHECK)
    }
}

/// Waits until the server answers `script`, for a while.
fn wait_for_repair(origin: &Url, script: &ServedInput, cancel: &AtomicBool) {
    let started = Instant::now();
    let mut pause = REPAIR_CHECK;
    while !ended(cancel) && started.elapsed() < REPAIR_WAIT {
        thread::sleep(pause);
        pause = (pause * 2).min(RETRY);
        let answers = ask(origin, [script.clone()].into(), |_, _| ());
        if answers.is_some_and(|answers| answers.get(script) == Some(&Some(()))) {
            return;
        }
    }
}

/// Waits until the server has another version of something that the failed page `loaded`: the same
/// scripts would fail again. A page that listens to its server stays open and never gets here. The
/// repair is most likely in one of the `broken` scripts, so they are asked for more often than the
/// others: a developer's server can have a file for each module. False when nothing changed in a page
/// that names nothing it loaded.
fn has_changed(
    inner: &Inner,
    screen: &str,
    (loaded, broken): (&ServedInputs, &[ServedInput]),
    cancel: &AtomicBool,
) -> bool {
    let is_named = !loaded.is_empty();
    let known = inner.lock().map(|state| {
        let pictured = state.screens.loaded(screen);
        let mut known = [loaded, &pictured, &state.answers].into_iter();
        known
            .find(|inputs| !inputs.is_empty())
            .cloned()
            .unwrap_or_default()
    });
    let known = known.unwrap_or_default();
    let started = Instant::now();
    let mut broken_at = started;
    let mut all_at = started + WHOLE_CHECK;
    while !ended(cancel) && (is_named || started.elapsed() < UNNAMED_WAIT) {
        thread::sleep(REPAIR_CHECK);
        let round = Instant::now();
        let is_whole = round >= all_at;
        let wanted: BTreeSet<_> = if is_whole {
            known.keys().cloned().collect()
        } else if round >= broken_at {
            broken.iter().cloned().collect()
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
        let next = Instant::now() + pause_after(is_whole, started.elapsed(), round.elapsed());
        if is_whole {
            all_at = next;
        } else {
            broken_at = next;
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

    fn follow(
        &self,
        stays: StaysOpen,
        is_drawn: bool,
        take: TakeStep<'_>,
    ) -> Result<FollowEnd, String> {
        let page = &self.page;
        let mut take = |step: ServedStep<'_>| take(page.step(step));
        let document = &self.document;
        document.follow(page.model(), &page.request(), stays, is_drawn, &mut take)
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

    /// Opens the page, draws it, and keeps it open.
    fn follow(mut self, stays: StaysOpen, take: TakeStep<'_>) -> Result<FollowEnd, String> {
        self.execute.opened_with = stays.opened_with;
        let mut take = |step: ServedStep<'_>| take(self.step(step));
        browserless_expand::served_model(self.model(), &self.request(), &mut take)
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

    fn step(&self, step: ServedStep<'_>) -> PageStep {
        match step {
            ServedStep::Heard => PageStep::Heard,
            ServedStep::Listens => PageStep::Listens,
            ServedStep::Opened(facts) => PageStep::Opened(facts),
            ServedStep::Unchanged => PageStep::Unchanged,
            step @ ServedStep::Settled(..) => self
                .outcome(step)
                .map_or(PageStep::Unchanged, |(outcome, sheets)| {
                    PageStep::Settled(outcome, sheets)
                }),
        }
    }

    /// The end of a step and the stylesheets of the document; nothing for a step that ends no
    /// execution.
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
    use super::pause_after;
    use std::time::Duration;

    #[test]
    fn the_server_is_asked_more_rarely_the_longer_an_error_stands() {
        let pauses = |is_whole| {
            [0, 20, 40, 600].map(|waited| {
                let round = Duration::from_millis(100);
                pause_after(is_whole, Duration::from_secs(waited), round).as_millis()
            })
        };
        assert_eq!(pauses(false), [250, 1000, 2000, 2000]);
        assert_eq!(pauses(true), [2000, 2000, 4000, 5000]);
        // A slow server is left alone for longer.
        let slow = pause_after(true, Duration::ZERO, Duration::from_secs(3));
        assert_eq!(slow, Duration::from_secs(12));
    }
}

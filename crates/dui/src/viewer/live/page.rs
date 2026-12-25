//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{
    Condition, Inner, Outcome, ended,
    repair::{Ended, has_changed, is_overtaken, unless_repaired, wait_for_repair},
    screens::Restylable,
};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::ServedInputs,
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
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

const RETRY: Duration = Duration::from_secs(1);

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
    // The page that did not come to rest before this one.
    let mut stuck: Option<Ended> = None;
    while !ended(cancel) {
        let mut opened = false;
        let mut lost = None;
        let mut overtaken = false;
        // What the page loaded, once it ended.
        let mut last = None;
        let before = stuck.take();
        let run = |attempt: &Arc<AtomicBool>, at_rest: &AtomicBool| {
            let work = inner.source.work(screen, &inner.frame)?;
            let mut page = Page::open(origin, work, attempt)?;
            page.execute.opened_with = opened_with.as_ref().map(|(file, _)| file.clone());
            browserless_expand::served_model(page.model(), &page.request(), &mut |step| {
                if let ServedStep::Computing { inputs, over } = &step {
                    let goes_on = || !ended(attempt) && !ended(over);
                    overtaken = is_overtaken(inner, screen, inputs, &goes_on);
                    return !overtaken;
                }
                let outcome = page.outcome(step);
                if let Some((end, _)) = &outcome {
                    last = Some(Ended::of(end));
                }
                at_rest.store(opened, Ordering::SeqCst);
                let goes_on = inner.change(attempt, |state| {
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
        };
        let Some(end) = unless_repaired(inner, screen, before.as_ref(), cancel, run) else {
            continue;
        };
        if let Some(script) = lost {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        if overtaken {
            inner.change(cancel, |state| state.server_spoke());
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
            Ok(FollowEnd::Closed) => match last {
                // The card has the reason already, or the picture of a page that nothing keeps
                // open: a server of built files tells it nothing.
                Some(page) => {
                    if has_changed(inner, screen, &page, &|| !ended(cancel)) {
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
            // A new page may do better, but not twice with the same files.
            Ok(FollowEnd::Stuck) => {
                let same = |page: &Ended| before.is_some_and(|it| it.loaded == page.loaded);
                stuck = last.filter(|page| {
                    !same(page) || !has_changed(inner, screen, page, &|| !ended(cancel))
                });
            }
            Err(reason) => {
                say(Condition::Failed(reason));
                thread::sleep(RETRY);
            }
        }
    }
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

//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{
    Condition, Inner, Openness, Outcome, ended,
    follower::{Follower, Found},
    kept::Restylable,
    repair::{Ended, has_changed, unless_repaired, wait_for_repair},
};
use crate::{
    browserless_expand::{
        self, ExecuteOptions, ExecutionPreparation, KeptDocument, PrepareModelRequest,
        PreparedExpansion, ServedStep, StaysOpen,
    },
    restyle::{Restyle, SheetSwaps},
    served_inputs::{ServedFacts, ServedInputs},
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
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

const RETRY: Duration = Duration::from_secs(1);
/// What the page of a screen says while it is opened and stays open.
pub(super) enum PageStep {
    Heard,
    Unchanged,
    /// The end of an execution and the stylesheets of the document.
    Settled(Outcome, Vec<Arc<str>>),
    Opened(Option<Box<ServedFacts>>),
    Listens,
    /// It has loaded `inputs`, computes for long already and takes in nothing more until `over` is
    /// set. It has come to nothing yet.
    Computing {
        inputs: ServedInputs,
        over: Arc<AtomicBool>,
    },
}

pub(super) type TakeStep<'t> = &'t mut dyn FnMut(PageStep) -> bool;

/// Follows the page of `screen` until `cancel`, over reloads and restarts of the server.
pub(super) fn follow(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) {
    let origin = &inner.common.origin;
    let say = |condition: Condition| say(inner, screen, condition, cancel);
    let folder = tempfile::tempdir().ok();
    let opened_with = folder.map(|folder| (folder.path().join("opened-with"), folder));
    let opened_with = opened_with.as_ref().map(|(file, _)| file.as_path());
    // A page that was kept for the picture saves the first one of two executions.
    let mut is_kept_right = true;
    let mut missed = ServedInputs::new();
    // The page that did not come to rest before this one.
    let mut stuck: Option<Ended> = None;
    while !ended(cancel) {
        inner.change(cancel, |state| state.page = Openness::Opening);
        let before = stuck.take();
        let opening = Opening {
            opened_with,
            is_kept_right,
            known: &missed,
        };
        let run = |attempt: &Arc<AtomicBool>, at_rest: &AtomicBool| {
            open(inner, screen, opening, attempt, at_rest)
        };
        let end = unless_repaired(inner, screen, before.as_ref(), cancel, run);
        is_kept_right = false;
        // A page that ended takes nothing in any more.
        let mut took_in = false;
        inner.change(cancel, |state| took_in = state.page_ended());
        let Some((found, end)) = end else {
            continue;
        };
        if let Some(script) = found.lost {
            wait_for_repair(origin, &script, cancel);
            continue;
        }
        if found.is_overtaken {
            // In this order the old picture is at no time called current.
            say(Condition::Loading);
            inner.change(cancel, |state| state.server_spoke());
            continue;
        }
        if let Some(newly_missed) = found.missed {
            is_kept_right = true;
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
            Ok(FollowEnd::Closed) => {
                let last = found.last.filter(|_| !took_in);
                after_the_end(inner, screen, last, cancel);
            }
            // A new page may do better, but not twice with the same files.
            Ok(FollowEnd::Stuck) => {
                let same = |page: &Ended| before.is_some_and(|it| it.loaded == page.loaded);
                stuck = found.last.filter(|page| {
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

fn say(inner: &Inner, screen: &str, condition: Condition, cancel: &AtomicBool) {
    inner.change(cancel, |state| {
        let revision = state.revision;
        state.screens.set_condition(screen, condition, revision);
    });
}

/// What the page of a screen is opened with.
#[derive(Clone, Copy)]
struct Opening<'a> {
    /// Where it writes what it had at its start, for a later page in its place.
    opened_with: Option<&'a Path>,
    /// The page that was kept for the picture can be opened again.
    is_kept_right: bool,
    /// The answers that pages before it missed.
    known: &'a ServedInputs,
}

/// Opens the page of `screen` and keeps it open until `cancel` or until it ends. Sets `at_rest` as
/// soon as it is open.
fn open(
    inner: &Inner,
    screen: &str,
    opening: Opening<'_>,
    cancel: &Arc<AtomicBool>,
    at_rest: &AtomicBool,
) -> (Found, Result<FollowEnd, String>) {
    let mut follower = Follower::new(inner, screen, cancel, at_rest);
    let stays = StaysOpen {
        cancellation: Arc::clone(cancel),
        opened_with: opening.opened_with.map(Path::to_owned),
    };
    let kept = opening.is_kept_right.then(|| follower.kept()).flatten();
    let mut take = |step: PageStep| follower.take(step, opening.known);
    let end = match kept {
        Some((page, is_drawn)) => page.follow(stays, is_drawn, &mut take),
        None => inner.source.work(screen, &inner.frame).and_then(|work| {
            Page::open(&inner.common.origin, work, cancel)?.follow(stays, &mut take)
        }),
    };
    (follower.found, end)
}

/// Waits after a page that ended by itself until it makes sense to open it again.
fn after_the_end(inner: &Inner, screen: &str, last: Option<Ended>, cancel: &AtomicBool) {
    match last {
        // The card has the reason already, or the picture of a page that nothing keeps open: a
        // server of built files tells it nothing.
        Some(page) => {
            if has_changed(inner, screen, &page, &|| !ended(cancel)) {
                // What comes next is about the new version, also when that is refused.
                inner.change(cancel, |state| state.server_spoke());
                say(inner, screen, Condition::Loading, cancel);
            }
        }
        None => {
            // Its process ended by itself. An error of the page has an outcome.
            let reason = "the process that runs the page ended before the page was at rest";
            let reason = Condition::Failed(format!("{reason}; it is started again"));
            say(inner, screen, reason, cancel);
            thread::sleep(RETRY);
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
            ServedStep::Computing { inputs, over } => PageStep::Computing { inputs, over },
            step @ ServedStep::Settled(..) => self
                .outcome(step)
                .map_or(PageStep::Unchanged, |(outcome, sheets)| {
                    PageStep::Settled(outcome, sheets)
                }),
        }
    }

    /// Prototype: the layout of the picture as a viewer makes it, to send it along.
    fn finished_layout(
        &self,
        model: &Value,
        fonts: std::collections::BTreeMap<String, Vec<u8>>,
    ) -> Result<dui_layout::FinishedLayout, String> {
        use serde::Deserialize as _;
        let source = SourceModel::deserialize(model).map_err(|error| error.to_string())?;
        let screen = source.components.first().ok_or("no component")?;
        let input = dui_layout::LayoutInput {
            component: screen.id.clone(),
            width: self.work.width,
            height: self.work.height.ok_or("no height")?,
            root_font_size: Some(16.0),
            font_scale: Some(1.0),
            zoom: None,
            color_scheme: Some("light".to_owned()),
        };
        let mut session = crate::archive_text::FontSession::executing(&self.model_path);
        session.set_runtime_fonts(fonts);
        let mut measurer = crate::archive_text::ArchiveText::new(&source, &mut session);
        dui_layout::turns::finish(dui_layout::FinishedLayout::of(
            &source,
            input,
            &mut measurer,
        ))
        .map_err(|error| error.to_string())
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
                let fonts = prepared.runtime_fonts.clone();
                executed_card(
                    *prepared,
                    &self.model_path,
                    &self.work.asset_root,
                    &self.expand,
                )
                .and_then(|card| {
                    let laid_out = Instant::now();
                    let layout = self.finished_layout(&card.model, fonts);
                    times["geometryMs"] = json!(laid_out.elapsed().as_secs_f64() * 1000.0);
                    let mut text = sent_model(card.model)?;
                    match layout.and_then(|l| serde_json::to_vec(&l).map_err(|e| e.to_string())) {
                        Ok(layout) => {
                            times["geometryBytes"] = json!(layout.len());
                            text.push(b'\n');
                            text.extend(layout);
                        }
                        Err(reason) => times["geometryError"] = json!(reason),
                    }
                    Ok(text)
                })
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

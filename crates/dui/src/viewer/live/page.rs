//! Executes the page that the server has for a screen, once or as long as the screen is shown.

use super::{Condition, Frame, Inner, Outcome, ScreenSource, ended};
use crate::{
    browserless_expand::{self, ExecuteOptions, PrepareModelRequest, ServedStep},
    served_inputs::ServedInputs,
    served_page::ServedPage,
    viewer::{
        executed_card::{executed_card, expansion_request},
        execution::ExecutionWork,
    },
};
use dui_ports::FollowEnd;
use serde_json::json;
use std::{
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

const RETRY: Duration = Duration::from_secs(1);

/// Follows the page of `screen` until `cancel`, over reloads and restarts of the server.
pub(super) fn follow(
    inner: &Inner,
    source: &ScreenSource,
    frame: &Frame,
    screen: &str,
    cancel: &Arc<AtomicBool>,
) {
    let say = |condition: Condition| {
        inner.change(cancel, |state| {
            let revision = state.revision;
            state.screens.set_condition(screen, condition, revision);
        });
    };
    while !ended(cancel) {
        let end = source.work(screen, frame).and_then(|work| {
            run(&inner.origin, &work, cancel, true, &mut |outcome| {
                inner.change(cancel, |state| {
                    let revision = state.revision;
                    if let Some(outcome) = outcome {
                        state.screens.finish(screen, outcome, revision);
                    }
                    state.server_spoke();
                })
            })
        });
        match end {
            Ok(FollowEnd::Stopped) => return,
            // The server asked for the whole page again.
            Ok(FollowEnd::Reload) => {
                inner.change(cancel, |state| state.last_word = Some(Instant::now()));
                say(Condition::Loading);
            }
            // The picture is right while a fresh page opens.
            Ok(FollowEnd::Renewed) => {}
            Ok(FollowEnd::Closed) => {
                say(Condition::Failed("the page ended".to_owned()));
                thread::sleep(RETRY);
            }
            Err(reason) => {
                say(Condition::Failed(reason));
                thread::sleep(RETRY);
            }
        }
    }
}

/// Loads the page of `screen` once.
pub(super) fn load(
    origin: &Url,
    source: &ScreenSource,
    frame: &Frame,
    screen: &str,
    cancel: &Arc<AtomicBool>,
) -> Outcome {
    let mut end = None;
    let run = source.work(screen, frame).and_then(|work| {
        run(origin, &work, cancel, false, &mut |outcome| {
            end = outcome;
            true
        })
    });
    end.unwrap_or_else(|| Outcome {
        picture: Err(run.err().unwrap_or_else(|| "no picture".to_owned())),
        inputs: ServedInputs::default(),
    })
}

/// Opens the page afresh and gives every state it settles in; nothing for a word of the server
/// that changed nothing.
fn run(
    origin: &Url,
    work: &ExecutionWork,
    cancel: &Arc<AtomicBool>,
    stays_open: bool,
    take: &mut dyn FnMut(Option<Outcome>) -> bool,
) -> Result<FollowEnd, String> {
    let (inputs, expand_options) = expansion_request(work)?;
    let page = ServedPage::open(origin, work.route.as_deref().unwrap_or("/"))?;
    let mut execute = ExecuteOptions {
        route: work.route.clone(),
        language: expand_options.values.environment.language.clone(),
        cancellation: Some(Arc::clone(cancel)),
        ..ExecuteOptions::default()
    };
    page.select(&mut execute);
    let model_path = work.archive_root.join("source-model.json");
    let request = PrepareModelRequest {
        model_path: &model_path,
        component: &work.component,
        inputs: inputs.as_ref(),
        state: work.state.as_deref(),
        width: Some(work.width),
        height: work.height,
        model_sha256: None,
        options: &execute,
        expand_options: Some(&expand_options),
    };
    browserless_expand::served_model(work.model.source(), &request, stays_open, &mut |step| {
        let ServedStep::Settled(mut prepared, mut times) = step else {
            return take(None);
        };
        let served = std::mem::take(&mut prepared.served);
        let picture = match prepared.failure.take() {
            Some(reason) => Err(reason),
            None => {
                let started = Instant::now();
                executed_card(*prepared, &model_path, &work.asset_root, &expand_options)
                    .and_then(|card| {
                        serde_json::to_vec(&card.model).map_err(|error| error.to_string())
                    })
                    .map(|model| {
                        times["fileMs"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                        times["atMs"] = json!(epoch_ms());
                        times["asked"] = json!(served.asked);
                        (model.into(), times)
                    })
            }
        };
        take(Some(Outcome {
            picture,
            inputs: served.inputs,
        }))
    })
}

fn epoch_ms() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
}

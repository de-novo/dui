//! Follows the screen that the viewer shows in the developer's running local server. The page
//! stays open in dui's runtime, and every settled change becomes the next picture's model.

use super::{
    executed_card::{executed_card, expansion_request},
    execution::ExecutionWork,
};
use crate::{browserless_expand, served_page::ServedPage};
use dui_ports::FollowEnd;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use url::Url;

const LONG_POLL: Duration = Duration::from_secs(8);
const RETRY: Duration = Duration::from_secs(1);

/// The screen of a run that the viewer shows, at the size it shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct View {
    pub(super) run: String,
    pub(super) screen: String,
    pub(super) width: f64,
    pub(super) height: f64,
}

#[derive(Clone)]
pub(crate) struct LiveServer {
    inner: Arc<Inner>,
}

struct Inner {
    origin: Url,
    state: Mutex<LiveState>,
    changed: Condvar,
}

#[derive(Default)]
struct LiveState {
    /// Counts every change that a waiting viewer has to hear about.
    revision: u64,
    shown: Option<Shown>,
}

struct Shown {
    view: View,
    cancel: Arc<AtomicBool>,
    condition: Condition,
    picture: Option<Picture>,
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Whether the picture is what the server has now.
enum Condition {
    Loading,
    Current,
    /// The last picture stays, and is not what the source says.
    Failed(String),
}

struct Picture {
    number: u64,
    model: Arc<[u8]>,
    times: Value,
}

impl LiveServer {
    pub(super) fn new(origin: Url) -> Self {
        Self {
            inner: Arc::new(Inner {
                origin,
                state: Mutex::default(),
                changed: Condvar::new(),
            }),
        }
    }

    /// Whether `view` is the screen that is followed already.
    pub(super) fn shows(&self, view: &View) -> bool {
        self.inner.state.lock().is_ok_and(|state| {
            state
                .shown
                .as_ref()
                .is_some_and(|shown| shown.view == *view)
        })
    }

    /// Follows `view` from now on, and nothing else.
    pub(super) fn show(&self, view: View, work: ExecutionWork) {
        let cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut state) = self.inner.state.lock() {
            state.revision += 1;
            state.shown = Some(Shown {
                view,
                cancel: Arc::clone(&cancel),
                condition: Condition::Loading,
                picture: None,
            });
        }
        let inner = Arc::clone(&self.inner);
        thread::spawn(move || inner.follow(&work, &cancel));
    }

    /// What is known about the followed screen, as soon as it is newer than `since`.
    pub(super) fn wait(&self, since: Option<u64>) -> Option<Value> {
        let deadline = Instant::now() + LONG_POLL;
        let mut state = self.inner.state.lock().ok()?;
        while since == Some(state.revision) {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            state = self.inner.changed.wait_timeout(state, remaining).ok()?.0;
        }
        let shown = state.shown.as_ref()?;
        let (condition, reason) = match &shown.condition {
            Condition::Loading => ("loading", None),
            Condition::Current => ("current", None),
            Condition::Failed(reason) => ("failed", Some(reason)),
        };
        Some(json!({
            "status": "ok",
            "revision": state.revision,
            "screen": shown.view.screen,
            "condition": condition,
            "reason": reason,
            "picture": shown.picture.as_ref().map(|picture| json!({
                "number": picture.number,
                "times": picture.times,
            })),
        }))
    }

    /// The model of picture `number`, unless a newer one took its place.
    pub(super) fn model(&self, number: u64) -> Option<Arc<[u8]>> {
        let state = self.inner.state.lock().ok()?;
        let picture = state.shown.as_ref()?.picture.as_ref()?;
        (picture.number == number).then(|| Arc::clone(&picture.model))
    }
}

impl Inner {
    fn follow(&self, work: &ExecutionWork, cancel: &Arc<AtomicBool>) {
        while !cancel.load(Ordering::SeqCst) {
            let failure = match self.follow_page(work, cancel) {
                Ok(FollowEnd::Stopped) => return,
                // The server asked for the whole page again.
                Ok(FollowEnd::Reload) => {
                    self.publish(cancel, |shown, _| shown.condition = Condition::Loading);
                    continue;
                }
                Ok(FollowEnd::Closed) => "the page of the server ended".to_owned(),
                Err(reason) => reason,
            };
            self.publish(cancel, |shown, _| {
                shown.condition = Condition::Failed(failure);
            });
            thread::sleep(RETRY);
        }
    }

    /// Opens the page afresh and publishes every state it settles in.
    fn follow_page(
        &self,
        work: &ExecutionWork,
        cancel: &Arc<AtomicBool>,
    ) -> Result<FollowEnd, String> {
        let (inputs, expand_options) = expansion_request(work)?;
        let page = ServedPage::open(&self.origin, work.route.as_deref().unwrap_or("/"))?;
        let mut execute = browserless_expand::ExecuteOptions {
            route: work.route.clone(),
            language: expand_options.values.environment.language.clone(),
            cancellation: Some(Arc::clone(cancel)),
            ..browserless_expand::ExecuteOptions::default()
        };
        page.select(&mut execute);
        let model_path = work.archive_root.join("source-model.json");
        let request = browserless_expand::PrepareModelRequest {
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
        browserless_expand::follow_model(
            work.model.source(),
            &request,
            &mut |mut prepared, mut times| {
                if let Some(reason) = prepared.failure.take() {
                    return self.publish(cancel, |shown, _| {
                        shown.condition = Condition::Failed(reason);
                    });
                }
                let started = Instant::now();
                let card = executed_card(prepared, &model_path, &work.asset_root, &expand_options)
                    .and_then(|card| {
                        serde_json::to_vec(&card.model).map_err(|error| error.to_string())
                    });
                times["fileMs"] = json!(started.elapsed().as_secs_f64() * 1000.0);
                times["atMs"] = json!(epoch_ms());
                self.publish(cancel, |shown, number| match card {
                    Ok(model) => {
                        shown.condition = Condition::Current;
                        shown.picture = Some(Picture {
                            number,
                            model: model.into(),
                            times,
                        });
                    }
                    Err(reason) => shown.condition = Condition::Failed(reason),
                })
            },
        )
    }

    /// Changes what is known about the followed screen; false when it is not followed any more.
    fn publish(&self, cancel: &AtomicBool, change: impl FnOnce(&mut Shown, u64)) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        // A new screen cancels the old one under this lock, so a late result cannot reach it.
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        state.revision += 1;
        let number = state.revision;
        if let Some(shown) = &mut state.shown {
            change(shown, number);
        }
        self.changed.notify_all();
        true
    }
}

fn epoch_ms() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0.0, |time| time.as_secs_f64() * 1000.0)
}

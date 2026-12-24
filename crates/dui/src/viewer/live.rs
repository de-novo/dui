//! Shows a run as the developer's running server has it. The page of the shown screen stays open
//! in dui's runtime; the other screens that a change reaches are loaded afresh, one after another.

mod page;
mod rest;
mod saves;
mod screens;

pub(super) use screens::ScreenSource;

use crate::served_inputs::{ServedInput, ServedInputs};
use screens::{Restylable, Screens};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use url::Url;

const LONG_POLL: Duration = Duration::from_secs(8);

/// The run and the size that the viewer shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) run: String,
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
    screens: Screens,
    /// Counts what the server said, and what else asks for a look at all screens.
    words: u64,
    /// When the shown page took in something from the server last.
    last_word: Option<Instant>,
    /// The shown screen, and what to say about a saved file that the server is silent about.
    silence: Option<(String, String)>,
    /// What the server answered when all screens were looked at last.
    answers: ServedInputs,
    /// The stylesheets of the shown page.
    sheets: Vec<Arc<str>>,
}

/// What is followed now; everything that works for it ends with it.
struct Shown {
    frame: Frame,
    source: Arc<ScreenSource>,
    screen: String,
    page: Cancel,
    #[expect(dead_code, reason = "ends the loading of the other screens with this")]
    rest: Cancel,
}

/// Ends what holds a copy of its flag.
struct Cancel(Arc<AtomicBool>);

impl Cancel {
    fn new() -> Self {
        Self(Arc::default())
    }
}

impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn ended(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::SeqCst)
}

/// Whether a picture is what the server has now.
#[derive(Clone, Debug, PartialEq)]
enum Condition {
    Loading,
    Current,
    /// The last picture stays, and is not what the source says.
    Failed(String),
}

/// What an execution of a screen ended with.
struct Outcome {
    /// The model, and how long its steps took.
    picture: Result<(Arc<[u8]>, Value), String>,
    inputs: ServedInputs,
    /// The scripts that the server refused.
    refused: Vec<ServedInput>,
    /// The page, when it was loaded once and closed.
    kept: Option<Arc<dyn Restylable>>,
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

    /// Whether `frame` is what the screens are drawn for already.
    pub(super) fn draws(&self, frame: &Frame) -> bool {
        self.inner.lock().is_some_and(|state| {
            state
                .shown
                .as_ref()
                .is_some_and(|shown| shown.frame == *frame)
        })
    }

    /// Draws the screens of `source` in `frame` from now on, and nothing else.
    pub(super) fn draw(&self, frame: Frame, source: ScreenSource, screen: &str) {
        let source = Arc::new(source);
        let rest = Cancel::new();
        let flag = Arc::clone(&rest.0);
        if let Some(mut state) = self.inner.lock() {
            state.revision += 1;
            state.screens = Screens::new(source.names(), state.revision);
            state.answers = ServedInputs::default();
            state.sheets.clear();
            state.last_word = None;
            state.silence = None;
            state.shown = Some(Shown {
                frame,
                source: Arc::clone(&source),
                screen: String::new(),
                page: Cancel::new(),
                rest,
            });
        }
        rest::start(&self.inner, &flag);
        saves::start(&self.inner, &source, &flag);
        self.show(screen);
    }

    /// Keeps the page of `screen` open from now on, and no other.
    pub(super) fn show(&self, screen: &str) {
        let Some(mut state) = self.inner.lock() else {
            return;
        };
        let Some(shown) = &mut state.shown else {
            return;
        };
        if shown.screen == screen {
            return;
        }
        shown.screen = screen.to_owned();
        // The old page ends here; its screen is one of the others now.
        shown.page = Cancel::new();
        let (cancel, frame) = (Arc::clone(&shown.page.0), shown.frame.clone());
        let source = Arc::clone(&shown.source);
        state.words += 1;
        drop(state);
        self.inner.changed.notify_all();
        let (inner, screen) = (Arc::clone(&self.inner), screen.to_owned());
        thread::spawn(move || page::follow(&inner, &source, &frame, &screen, &cancel));
    }

    /// The screens that are newer than `since`, as soon as there is one.
    pub(super) fn wait(&self, since: Option<u64>) -> Option<Value> {
        let deadline = Instant::now() + LONG_POLL;
        let mut state = self.inner.lock()?;
        while since == Some(state.revision) {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            state = self.inner.changed.wait_timeout(state, remaining).ok()?.0;
        }
        let shown = &state.shown.as_ref()?.screen;
        Some(json!({
            "status": "ok",
            "revision": state.revision,
            "shown": shown,
            "screens": state.screens.report(since),
        }))
    }

    /// The model of picture `number`, unless a newer one took its place.
    pub(super) fn model(&self, number: u64) -> Option<Arc<[u8]>> {
        self.inner.lock()?.screens.model(number)
    }
}

impl LiveState {
    fn server_spoke(&mut self) {
        self.words += 1;
        self.last_word = Some(Instant::now());
    }
}

impl Inner {
    fn lock(&self) -> Option<MutexGuard<'_, LiveState>> {
        self.state.lock().ok()
    }

    /// Says from now on that the server is silent. Only something else is news for the viewer.
    fn note(&self, cancel: &AtomicBool, silence: Option<(String, String)>) {
        if self.lock().is_some_and(|state| state.silence != silence) {
            self.change(cancel, |state| {
                state.screens.note(silence.as_ref(), state.revision);
                state.silence = silence;
            });
        }
    }

    /// Changes what is known, unless `cancel` ended the work that found it out. A newer order
    /// cancels under this lock, so a late result cannot reach it.
    fn change(&self, cancel: &AtomicBool, change: impl FnOnce(&mut LiveState)) -> bool {
        let Some(mut state) = self.lock() else {
            return false;
        };
        if ended(cancel) {
            return false;
        }
        state.revision += 1;
        change(&mut state);
        self.changed.notify_all();
        true
    }
}

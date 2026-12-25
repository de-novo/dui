//! Shows a run as the developer's running server has it. The page of the shown screen stays open
//! in dui's runtime; the other screens that a change reaches are loaded afresh, one after another.

mod page;
mod repair;
mod rest;
mod saves;
mod screens;
mod views;

pub(super) use screens::ScreenSource;

use crate::served_inputs::{ServedInput, ServedInputs};
use screens::{Restylable, Screens};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use url::Url;
use views::Views;

const LONG_POLL: Duration = Duration::from_secs(8);
/// How often to look whether a viewer is still there.
const VIEWER_CHECK: Duration = Duration::from_secs(10);

/// The run and the size that a viewer shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) run: String,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// The developer's running server, drawn in each size that a viewer shows.
#[derive(Clone)]
pub(crate) struct LiveServer {
    views: Arc<Mutex<Views<Drawn>>>,
    common: Arc<Common>,
}

/// What the sizes share.
struct Common {
    origin: Url,
    /// The last revision of any size, so that none has the number of a picture of another.
    revision: AtomicU64,
    /// How many sizes there are.
    sizes: AtomicUsize,
}

/// The screens in one size. All that works for them ends with this.
struct Drawn {
    inner: Arc<Inner>,
    /// Keeps the page of the shown screen open.
    page: Cancel,
    #[expect(dead_code, reason = "ends the loading of the other screens with this")]
    rest: Cancel,
}

struct Inner {
    common: Arc<Common>,
    frame: Frame,
    source: ScreenSource,
    state: Mutex<LiveState>,
    changed: Condvar,
}

struct LiveState {
    /// Changes with everything that a waiting viewer has to hear about.
    revision: u64,
    /// The screen whose page stays open.
    shown: String,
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
    /// The scripts that its errors came from.
    failed: Vec<ServedInput>,
    /// The page, when it was loaded once and closed.
    kept: Option<Arc<dyn Restylable>>,
}

/// The answer to a viewer that asks for one more size than can be drawn at once.
pub(super) struct TooManySizes;

impl LiveServer {
    pub(super) fn new(origin: Url) -> Self {
        Self {
            views: Arc::default(),
            common: Arc::new(Common {
                origin,
                revision: AtomicU64::new(0),
                sizes: AtomicUsize::new(0),
            }),
        }
    }

    /// Keeps the page of `screen` open in `frame` from now on, and no other of that size. False
    /// when the screens are not drawn in this size yet.
    pub(super) fn show(&self, frame: &Frame, screen: &str) -> bool {
        let Ok(mut views) = self.views.lock() else {
            return false;
        };
        let known = views.ask(frame, Instant::now()).map(|drawn| {
            drawn.show(screen);
        });
        self.common.sizes.store(views.len(), Ordering::SeqCst);
        known.is_some()
    }

    /// Draws the screens of `source` in `frame` from now on, beside those of the other sizes.
    pub(super) fn draw(
        &self,
        frame: Frame,
        source: ScreenSource,
        screen: &str,
    ) -> Result<(), TooManySizes> {
        // Another request may have started the same.
        if self.show(&frame, screen) {
            return Ok(());
        }
        let Ok(mut views) = self.views.lock() else {
            return Ok(());
        };
        let now = Instant::now();
        if !views.make_room(now) {
            return Err(TooManySizes);
        }
        let mut drawn = Drawn::new(&self.common, frame.clone(), source);
        drawn.show(screen);
        let is_first = views.len() == 0;
        views.add(frame, now, drawn);
        self.common.sizes.store(views.len(), Ordering::SeqCst);
        if is_first {
            let live = self.clone();
            thread::spawn(move || live.end_after_the_last_viewer());
        }
        Ok(())
    }

    /// Nobody asks any more once the last viewer is closed, and what is drawn must end all the
    /// same. The next viewer has everything drawn again.
    fn end_after_the_last_viewer(&self) {
        loop {
            thread::sleep(VIEWER_CHECK);
            let Ok(mut views) = self.views.lock() else {
                return;
            };
            if !views.end_unasked(Instant::now()) {
                self.common.sizes.store(0, Ordering::SeqCst);
                return;
            }
        }
    }

    /// The screens in `frame` that are newer than `since`, as soon as there is one.
    pub(super) fn wait(&self, frame: &Frame, since: Option<u64>) -> Option<Value> {
        let inner = {
            let mut views = self.views.lock().ok()?;
            Arc::clone(&views.ask(frame, Instant::now())?.inner)
        };
        inner.wait(since)
    }

    /// The model of picture `number`, unless a newer one took its place.
    pub(super) fn model(&self, number: u64) -> Option<Arc<[u8]>> {
        let mut views = self.views.lock().ok()?;
        views.find(Instant::now(), |drawn| {
            drawn.inner.lock()?.screens.model(number)
        })
    }
}

impl Drawn {
    fn new(common: &Arc<Common>, frame: Frame, source: ScreenSource) -> Self {
        let revision = common.next_revision();
        let state = LiveState {
            revision,
            shown: String::new(),
            screens: Screens::new(source.names(), revision),
            words: 0,
            last_word: None,
            silence: None,
            answers: ServedInputs::default(),
            sheets: Vec::new(),
        };
        let inner = Arc::new(Inner {
            common: Arc::clone(common),
            frame,
            source,
            state: Mutex::new(state),
            changed: Condvar::new(),
        });
        let rest = Cancel::new();
        rest::start(&inner, &rest.0);
        saves::start(&inner, &rest.0);
        let page = Cancel::new();
        Self { inner, page, rest }
    }

    fn show(&mut self, screen: &str) {
        let Some(mut state) = self.inner.lock() else {
            return;
        };
        if state.shown == screen {
            return;
        }
        state.shown = screen.to_owned();
        state.words += 1;
        // The old page ends here; its screen is one of the others now.
        self.page = Cancel::new();
        let cancel = Arc::clone(&self.page.0);
        drop(state);
        self.inner.changed.notify_all();
        let (inner, screen) = (Arc::clone(&self.inner), screen.to_owned());
        thread::spawn(move || page::follow(&inner, &screen, &cancel));
    }
}

impl Common {
    fn next_revision(&self) -> u64 {
        self.revision.fetch_add(1, Ordering::SeqCst) + 1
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

    /// The screens that are newer than `since`, as soon as there is one.
    fn wait(&self, since: Option<u64>) -> Option<Value> {
        let deadline = Instant::now() + LONG_POLL;
        let mut state = self.lock()?;
        while since == Some(state.revision) {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            state = self.changed.wait_timeout(state, remaining).ok()?.0;
        }
        Some(json!({
            "status": "ok",
            "revision": state.revision,
            "shown": state.shown,
            "screens": state.screens.report(since),
        }))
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
        state.revision = self.common.next_revision();
        change(&mut state);
        self.changed.notify_all();
        true
    }
}

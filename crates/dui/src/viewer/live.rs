//! Shows a run as the developer's running server has it. The page of the shown screen stays open
//! in dui's runtime; the other screens that a change reaches are loaded afresh, one after another.

mod asking;
mod dev_elements;
mod follower;
mod kept;
mod linked;
mod map;
mod missed;
mod page;
mod quiet;
mod refused;
mod repair;
mod rest;
mod same_end;
mod same_time;
mod saves;
mod screens;
mod selections;
mod sources;
mod turns;
mod undrawn;
mod views;

pub(super) use page::sent_model;
pub(super) use screens::ScreenSource;
pub(super) use undrawn::undrawn;

use crate::{
    served_changes::SharedTexts,
    served_inputs::{ServedInput, ServedInputs},
    served_texts::PackedText,
    silent_save::Saved,
};
use asking::Asking;
use dui_ports::Words;
use kept::Restylable;
use map::Map;
use quiet::Quiet;
use screens::{Note, Screens};
use selections::Selections;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard, Weak,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use turns::Turns;
use url::Url;
use views::Views;

const LONG_POLL: Duration = Duration::from_secs(8);
/// How often to look whether a viewer is still there.
const VIEWER_CHECK: Duration = Duration::from_secs(10);

/// How often to look whether a document may be asked for.
const QUIET_CHECK: Duration = Duration::from_millis(100);

/// The run and the size that a viewer shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) run: String,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// What a viewer shows, and which of the open viewers it is.
pub(super) struct Shown {
    pub(super) frame: Frame,
    pub(super) screen: String,
    pub(super) viewer: String,
    /// How often that viewer asked for another try of a screen.
    pub(super) tries: u64,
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
    /// Sizes whose windows still need the background loaders.
    sizes: AtomicUsize,
    /// Whether dui asks the server for much at once, in any size: the others hear it as well.
    asking: Asking,
    /// How often the open page of any size heard something new that dui did not ask for.
    news: AtomicU64,
    /// How often it heard something new while dui asked. That can be an answer, or a change after it.
    unsure: AtomicU64,
    /// How often it heard what the server had said before.
    repeated: AtomicU64,
    /// The last complete, self-contained cascade. Each page still runs its own scripts.
    stylesheets: Arc<crate::browserless_expand::KnownStylesheets>,
}

/// The screens in one size. All that works for them ends with this.
struct Drawn {
    inner: Arc<Inner>,
    selections: Selections,
    /// Keeps the page of the shown screen open.
    page: Cancel,
    rest: Cancel,
}

struct Inner {
    common: Arc<Common>,
    frame: Frame,
    source: ScreenSource,
    state: Mutex<LiveState>,
    changed: Condvar,
    /// What the server gave before.
    texts: SharedTexts,
    quiet: Quiet,
}

struct LiveState {
    /// Changes with everything that a waiting viewer has to hear about.
    revision: u64,
    /// The screen whose page stays open.
    shown: String,
    /// The one that the viewers heard of last.
    told_shown: String,
    /// The selected page may still be running while its size is paused.
    foreground: Weak<AtomicBool>,
    screens: Screens,
    /// The viewer can switch back to a size and find its pictures again.
    paused: bool,
    checking_routes: bool,
    taken: rest::Taken,
    first_pictures: bool,
    map: Map,
    /// Why the list of the routes may be old.
    routes: Option<Value>,
    turns: Turns,
    looks: rest::Looks,
    /// How far the page of the shown screen is.
    page: Openness,
    /// When the shown page took in something from the server last, or had everything of it.
    last_word: Option<Instant>,
    /// The same without the echoes, which are answers to dui's own questions and no save.
    last_news: Option<Instant>,
    /// When the open page began to listen. That counts as news for loads that began before it, but
    /// nobody was asked for anything then.
    listens_since: Option<Instant>,
    /// The same without all that the server said while dui asked it something.
    unasked_news: Option<Instant>,
    /// How often saved source files were heard of.
    saves: u64,
    /// How many saves were seen, each counted once: by the look at the files, or where that sees none,
    /// by the analysis of the sources.
    save_count: u64,
    /// Everything that the picture of the shown screen is made of was read after this.
    read_after: Option<Instant>,
    /// The shown screen, and what to say about a saved file that its page did not hear of.
    silence: Option<(String, Note)>,
    /// What the server answered when all screens were looked at last.
    answers: ServedInputs,
    /// The stylesheets of the shown page.
    sheets: Vec<Arc<str>>,
}

/// Whether the page of the shown screen can take in what the server says.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Openness {
    /// It loads what the server has now.
    Opening,
    /// It has loaded that. A page without a connection to the server stays like this.
    Open,
    Listening,
}

/// The last news that is no answer of the server to dui, and how often saved source files were heard of.
type News = (Option<Instant>, u64);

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
    /// The document that it was made of, by its digest.
    document: Option<(String, PackedText)>,
    /// The server was asked for all of it after this.
    began: Instant,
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
                stylesheets: Arc::default(),
                asking: Asking::default(),
                news: AtomicU64::new(0),
                unsure: AtomicU64::new(0),
                repeated: AtomicU64::new(0),
            }),
        }
    }

    /// Keeps the page of the selected screen open from now on, and no other of that size. False
    /// when the screens are not drawn in this size yet.
    pub(super) fn show(&self, shown: &Shown) -> bool {
        self.views
            .lock()
            .is_ok_and(|mut views| self.show_in(&mut views, shown))
    }

    fn show_in(&self, views: &mut Views<Drawn>, shown: &Shown) -> bool {
        let now = Instant::now();
        let Some(drawn) = views.ask(&shown.frame, now) else {
            return false;
        };
        let show = drawn.selections.ask(&shown.viewer, &shown.screen, now);
        let again = drawn.selections.tries_again(&shown.viewer, shown.tries);
        let mut active = 0;
        for (frame, size) in views.sizes() {
            if *frame != shown.frame && size.selections.leave(&shown.viewer) {
                size.pause();
            }
            active += usize::from(size.selections.has_viewer());
        }
        self.common.sizes.store(active, Ordering::SeqCst);
        if (show || again)
            && let Some(drawn) = views.ask(&shown.frame, now)
        {
            drawn.show(&shown.screen, again);
        }
        true
    }

    /// Draws the screens of `source` from now on, beside those of the other sizes.
    pub(super) fn draw(&self, shown: &Shown, source: ScreenSource) -> Result<(), TooManySizes> {
        let Ok(mut views) = self.views.lock() else {
            return Ok(());
        };
        // Another request may have started the same.
        if self.show_in(&mut views, shown) {
            return Ok(());
        }
        let now = Instant::now();
        if !views.make_room(now) {
            return Err(TooManySizes);
        }
        let drawn = Drawn::new(&self.common, shown.frame.clone(), source);
        let is_first = views.len() == 0;
        views.add(shown.frame.clone(), now, drawn);
        self.show_in(&mut views, shown);
        // Only now is it known which screen has a page of its own. Before, that one could be loaded
        // beside it as one of the others.
        if let Some(drawn) = views.ask(&shown.frame, now) {
            rest::start(&drawn.inner, &drawn.rest.0);
        }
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
        let state = match source.session.execution_snapshot() {
            Some((_, model, _)) => {
                let names = model
                    .source()
                    .screens
                    .iter()
                    .map(|s| s.id.clone())
                    .collect();
                let mut state = LiveState::new(names, revision);
                state.screens.templates_of(model.source());
                state
            }
            None => LiveState::new(Vec::new(), revision),
        };
        let session = &source.session;
        let quiet = Quiet::expecting(session.project(), &session.source_root());
        let inner = Arc::new(Inner {
            quiet,
            common: Arc::clone(common),
            frame,
            source,
            state: Mutex::new(state),
            changed: Condvar::new(),
            texts: SharedTexts::default(),
        });
        let rest = Cancel::new();
        sources::start(&inner);
        saves::start(&inner, &rest.0);
        let page = Cancel::new();
        Self {
            inner,
            selections: Selections::default(),
            page,
            rest,
        }
    }

    // Keep the open page and the cached cards for the ordinary grace period.
    // The last window moved away, so stop starting other pages for this size.
    fn pause(&self) {
        if let Some(mut state) = self.inner.lock() {
            state.paused = true;
            state.taken.clear();
            self.inner.changed.notify_all();
        }
    }

    /// Opens the page of `screen`, also when it is the shown one if that can do better at another time
    /// and somebody wants to try `again`.
    fn show(&mut self, screen: &str, again: bool) {
        let Some(mut state) = self.inner.lock() else {
            return;
        };
        if state.paused {
            state.paused = false;
            state.turns.ask();
            self.inner.changed.notify_all();
        }
        // The viewer can keep the last id in the query while the map has
        // no routes. Cancel its page and remain subscribed to source edits.
        let can_try = state.screens.can_try_again(screen);
        if !state.screens.contains(screen) || state.shown == screen && !(again && can_try) {
            return;
        }
        state.begin_selection(screen);
        // The old page ends here; its screen is one of the others now.
        self.page = Cancel::new();
        let cancel = Arc::clone(&self.page.0);
        state.foreground = Arc::downgrade(&cancel);
        if can_try {
            self.inner.commit(&mut state, |state| {
                state.screens.forget_failure(screen, state.revision);
            });
        }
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
    fn new(screens: Vec<String>, revision: u64) -> Self {
        Self {
            revision,
            shown: String::new(),
            told_shown: String::new(),
            foreground: Weak::new(),
            screens: Screens::new(screens, revision),
            paused: false,
            checking_routes: false,
            taken: rest::Taken::default(),
            first_pictures: false,
            map: Map::default(),
            routes: None,
            turns: Turns::default(),
            looks: rest::Looks::default(),
            page: Openness::Opening,
            last_word: None,
            last_news: None,
            listens_since: None,
            unasked_news: None,
            saves: 0,
            save_count: 0,
            read_after: None,
            silence: None,
            answers: ServedInputs::default(),
            sheets: Vec::new(),
        }
    }

    /// Makes a `change` at `revision`. When a viewer would hear nothing new about it, such as a word of
    /// the server that the page takes in, the revision stays and no viewer is answered: a busy
    /// server says many each second.
    fn update(&mut self, revision: u64, change: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.revision, revision);
        let routes = self.routes.clone();
        change(self);
        let is_told = self.screens.changed_at(revision)
            || self.map.changed_at(revision)
            || self.routes != routes
            || self.shown != self.told_shown;
        if is_told {
            self.told_shown.clone_from(&self.shown);
        } else {
            self.revision = before;
        }
    }

    /// Source notifications reach paused views too. Retire the selection
    /// under the publication lock, even if nobody polls between two saves.
    fn retire_missing_page(&mut self) {
        if self.shown.is_empty() || self.screens.contains(&self.shown) {
            return;
        }
        if let Some(flag) = std::mem::take(&mut self.foreground).upgrade() {
            flag.store(true, Ordering::SeqCst);
        }
        self.shown.clear();
        self.turns.end_selection();
        self.turns.rest();
        self.last_word = None;
        self.last_news = None;
        self.unasked_news = None;
        self.read_after = None;
        self.silence = None;
        self.sheets.clear();
        self.page = Openness::Opening;
    }

    fn begin_selection(&mut self, screen: &str) {
        let reading = self.looks.is_reading() && !self.shown.is_empty() && self.shown != screen;
        self.shown = screen.to_owned();
        self.turns.select(Instant::now(), reading);
        self.stop_hearing();
        let revision = self.revision;
        self.screens.set_computing(None, revision);
        self.page = Openness::Opening;
        self.read_after = None;
    }

    /// The shown page heard the server. What that changes is known when it took it in, and what it
    /// means for the other screens is looked at after that.
    fn server_heard(&mut self, words: Words, dui_asks: bool) {
        let now = Instant::now();
        if words == Words::Nothing {
            self.turns.hear_nothing(now);
            return;
        }
        let is_repeated = words == Words::Repeated;
        let can_be_echo = is_repeated || self.screens.can_echo();
        self.turns.hear(now, can_be_echo, is_repeated, dui_asks);
        let is_news = !can_be_echo && !self.turns.waits_for_one_look();
        self.take_as_word(now, is_news, self.turns.hears_only_answers());
    }

    /// A word of the server can mean a change for any screen. What it only says again does not:
    /// each question for a broken file makes it say the same to every open page.
    fn server_spoke(&mut self) {
        let now = Instant::now();
        self.screens.set_computing(None, self.revision);
        let is_echo = self.screens.take_echo() || self.turns.waits_for_one_look();
        let is_answer = self.turns.hears_only_answers();
        if self.turns.hears_nothing() {
            self.turns.rest();
            return;
        }
        if is_echo {
            self.turns.end_echo(now);
        } else {
            // Queue the comparison before ending the page update. The
            // other screens have had no chance to load between the two.
            self.turns.ask();
            self.turns.rest();
        }
        self.take_as_word(now, !is_echo, is_answer);
    }

    /// The shown page came to its end for now, with or without a word of the server. When it opens or
    /// draws by itself, the others are looked at once later, unless it loaded something newer.
    fn page_settled(&mut self, is_newer: bool) {
        let now = Instant::now();
        if !is_newer && self.turns.drew_by_itself(now) {
            self.screens.set_computing(None, self.revision);
            self.screens.take_echo();
            self.take_as_word(now, false, false);
        } else {
            self.server_spoke();
        }
    }

    /// A local font can change the opening picture without changing any HTTP
    /// input. The reader must see the new picture and its wait under one lock.
    fn opening_settled(&mut self, is_newer: bool) {
        self.page_settled(is_newer);
        self.turns.wait_for_files(Instant::now());
    }

    /// The server said only what it had said before, and the page is the same. The next question to
    /// the server would make it say that again, so this asks for no other one at once.
    fn server_repeated(&mut self) {
        let now = Instant::now();
        self.screens.set_computing(None, self.revision);
        if self.turns.hears_nothing() {
            self.turns.rest();
            return;
        }
        self.turns.end_echo(now);
        self.take_as_word(now, false, false);
    }

    /// A file was `saved`. When the server says something new about that, all screens are looked at
    /// for it. Otherwise they are looked at for the save itself: the server can have repeated
    /// something, or tell nobody. The word of the server can have come before.
    fn file_saved(&mut self, saved: Saved) {
        self.save_count += 1;
        let is_word = |news: &Instant| *news >= saved.after && self.listens_since != Some(*news);
        let news = self.last_news.filter(is_word);
        if let Some(answered) = self.turns.save(saved, news.is_some()) {
            self.last_news = Some(answered);
        }
        self.screens.saved(&self.shown, saved, news, self.revision);
    }

    /// The page of the shown screen takes nothing in any more. One that was open has everything
    /// that it loaded, and it is looked after whether the server has something else. Whether it
    /// was taking something in.
    fn page_ended(&mut self) -> bool {
        self.turns.end_selection();
        let took_in = self.stop_hearing();
        if self.page == Openness::Listening {
            self.page = Openness::Open;
        }
        took_in
    }

    /// The shown page tells no more what it heard last. When that is not clear, it counts as news.
    fn stop_hearing(&mut self) -> bool {
        if self.hears_something_unclear() {
            let now = Some(Instant::now());
            self.last_news = now;
            if !self.turns.hears_only_answers() {
                self.unasked_news = now;
            }
        }
        self.turns.rest()
    }

    /// What a page says before it listens is no answer to a save.
    fn take_as_word(&mut self, now: Instant, is_news: bool, is_answer: bool) {
        if self.page == Openness::Listening {
            self.last_word = Some(now);
            if is_news {
                self.last_news = Some(now);
                if !is_answer {
                    self.unasked_news = Some(now);
                }
                self.screens.server_answered(now);
            }
        }
    }

    /// The page listens from now on, or opens again for a save. What was saved before that, nobody
    /// may have heard.
    fn listen_afresh(&mut self) {
        self.turns.end_selection();
        let now = Instant::now();
        self.turns.wait_for_files(now);
        let now = Some(now);
        self.last_word = now;
        self.last_news = now;
        self.listens_since = now;
        self.unasked_news = now;
    }

    fn news(&self) -> News {
        (self.unasked_news, self.saves)
    }

    /// Whether there can have been a save since the last news was `last_news`. What the shown page
    /// takes in now can be one, also when it can be an echo.
    fn may_have_saved_since(&self, last_news: Option<Instant>) -> bool {
        self.hears_something_unclear() || self.last_news != last_news
    }

    fn hears_something_unclear(&self) -> bool {
        self.page == Openness::Listening && self.turns.hears_a_possible_echo()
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
            "map": state.map.report(since),
            "routes": state.routes,
        }))
    }

    /// Takes in what a page `loaded`, for what it says about the server.
    fn learn(&self, loaded: &ServedInputs) {
        let session = &self.source.session;
        self.quiet
            .learn(loaded, || session.source_root().into_boxed_path());
    }

    /// Waits until a document may be asked for. False when that is not wanted any more.
    fn wait_for_quiet(&self, is_wanted: &dyn Fn() -> bool) -> bool {
        while is_wanted() {
            if self.quiet.may_ask() {
                return true;
            }
            thread::sleep(QUIET_CHECK);
        }
        false
    }

    /// Says from now on what the shown page did not hear. Only something else is news for the
    /// viewer.
    fn note(&self, cancel: &AtomicBool, silence: Option<(String, Note)>, since: Instant) {
        if self.lock().is_some_and(|mut state| {
            if state.turns.checked_files(since) {
                self.changed.notify_all();
            }
            state.silence != silence
        }) {
            self.change(cancel, |state| {
                state.screens.note(silence.as_ref(), state.revision);
                state.silence = silence;
            });
        }
    }

    /// How many saves were seen so far. Only another number says something.
    fn save_count(&self) -> u64 {
        self.lock().map_or(0, |state| state.save_count)
    }

    fn news(&self) -> News {
        self.lock().map(|state| state.news()).unwrap_or_default()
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
        self.commit(&mut state, change);
        true
    }

    /// The caller holds the viewer lock and has checked cancellation and any worker receipt.
    fn commit(&self, state: &mut LiveState, change: impl FnOnce(&mut LiveState)) {
        state.update(self.common.next_revision(), change);
        if state.screens.take_need() {
            self.source.session.need_sources();
        }
        self.changed.notify_all();
    }
}

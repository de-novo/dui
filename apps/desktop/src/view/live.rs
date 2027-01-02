//! The screens of the followed run as the developer's running server has them.
use super::DuiDesktopView;
use crate::layout::viewport_height;
use crate::{
    live::Desk,
    model_card::{self, BegunCard, CardModel, ModelLoad, PaintedCard, RunModel},
    options::ViewMode,
    store::{RunItem, ScreenItem},
};
use dui_render_gpui::viewer::{
    ProjectEntry,
    live::{self, Drawing, LiveNews, LiveNotice, LivePicture, LiveQuery, LiveScreens, LiveView},
    rest::a_while,
};
use gpui_kit::{AnyElement, Context, TaskExt, WeakEntity, Window};
use serde_json::Value;
use std::collections::BTreeMap;

/// What the server showed of the followed run, at one width.
pub(super) struct Live {
    entry: ProjectEntry,
    width: u32,
    screens: LiveScreens,
    /// How often somebody wanted another try of a screen that used up its processor time.
    tries: u64,
    /// By the name of the screen in the model.
    pictures: BTreeMap<String, Picture>,
    /// The newest picture, while it is being drawn. Until then its screen shows the one before.
    begun: Option<Begun>,
    /// Whether the picture of a screen that somebody sees is on its way.
    awaited: bool,
    /// Only the selected card can report a completed paint in this window.
    visible: std::cell::RefCell<Option<VisibleCard>>,
}

/// A new layout can reuse a screen name and picture number. Keep the
/// identity of the card that painted, without keeping the old layout alive.
struct VisibleCard {
    screen: String,
    card: std::rc::Weak<PaintedCard>,
}

/// A model of the server's page, and its cards by height, laid out once.
struct Picture {
    owner: WeakEntity<DuiDesktopView>,
    model: RunModel,
    cards: BTreeMap<u32, CardModel>,
}

/// A picture of a screen that is drawn in short steps between the frames.
struct Begun {
    screen: String,
    height: u32,
    model: RunModel,
    card: BegunCard,
}

impl Live {
    pub(super) fn new(entry: ProjectEntry) -> Self {
        Self {
            entry,
            width: 0,
            screens: LiveScreens::default(),
            tries: 0,
            pictures: BTreeMap::new(),
            begun: None,
            awaited: false,
            visible: Default::default(),
        }
    }

    /// Lays every card out again when the window is on a screen with other pixels.
    pub(super) fn forget_cards(&mut self) {
        if let Some(shown) = self.visible.take() {
            self.screens.painted(&shown.screen, None);
        }
        for picture in self.pictures.values_mut() {
            picture.cards.clear();
        }
        // It is begun again with the new pixels.
        self.begun = None;
    }

    fn is_for(&self, run: &RunItem) -> bool {
        self.entry.version.as_deref() == Some(run.id.as_str())
    }
}

/// The name that the archived models give a screen.
fn model_name(models: &RunModel, screen: &ScreenItem) -> Option<String> {
    let name = |load: &ModelLoad| match load {
        ModelLoad::Loaded(model) => {
            let screen = model_card::find_model_screen(model, &screen.id, &screen.path)?;
            Some(screen.id.clone())
        }
        ModelLoad::Missing | ModelLoad::Invalid(_) => None,
    };
    name(&models.expanded).or_else(|| {
        let known = !models.source.lacks(&screen.id, &screen.path);
        known.then(|| name(models.source.load())).flatten()
    })
}

impl DuiDesktopView {
    /// Follows the server behind `port` as long as the window is open.
    pub(super) fn follow_server(port: u16, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |view, cx| {
            let found = async {
                let desk = Desk::new(port)?;
                let entry = desk.followed().await?;
                Ok::<_, String>((desk, entry))
            };
            let found = found.await;
            view.update_in(cx, |view, window, cx| {
                match found {
                    Ok((desk, entry)) => {
                        view.live = Some(Live::new(entry));
                        live::follow(desk, window, cx);
                    }
                    Err(reason) => view.error_message = Some(reason),
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }

    /// Whether the pages of `run` come from the developer's own server.
    pub(super) fn has_server(&self, run: &RunItem) -> bool {
        let live = self.live.as_ref().filter(|live| live.is_for(run));
        live.is_some_and(|live| live.entry.has_server())
    }

    /// What the server has for a screen at a width, and the screen's name in the model.
    fn live_screen(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
    ) -> Option<(&Live, String)> {
        let live = self.live.as_ref()?;
        if !live.is_for(run) || live.width != width {
            return None;
        }
        let name = model_name(self.run_models.get(&run.id)?, screen)?;
        Some((live, name))
    }

    /// Whether the saved cards wait, so that the picture of a save is there sooner.
    pub(super) fn awaits_live(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.awaited)
    }

    /// The server's card for a screen at a viewport, if it has shown the screen.
    pub(super) fn live_card(
        &mut self,
        run: &RunItem,
        screen: &ScreenItem,
        (width, height): (u32, u32),
    ) -> Option<CardModel> {
        let (_, name) = self.live_screen(run, screen, width)?;
        let (scale, text) = (self.card_scale, self.card_text.clone());
        let Picture { model, cards, .. } = self.live.as_mut()?.pictures.get_mut(&name)?;
        let card = cards.entry(height).or_insert_with(|| {
            model_card::card_for_screen(model, &name, "", (width, height), scale, text)
        });
        Some(card.clone())
    }

    /// The cards of what the server showed for a screen, at any height.
    pub(super) fn live_cards(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
    ) -> impl Iterator<Item = &CardModel> {
        let picture = self
            .live_screen(run, screen, width)
            .and_then(|(live, name)| live.pictures.get(&name));
        picture
            .into_iter()
            .flat_map(|picture| picture.cards.values())
    }

    /// The card must still belong to this window's selected execution at paint
    /// time. A later run or a rebuilt card can reuse a screen name and number.
    fn selected_picture(
        &self,
        card: &std::rc::Rc<PaintedCard>,
    ) -> Option<(&Live, &Picture, String)> {
        if self.show_capture_evidence
            || self.canvas_diff_enabled
            || self.view_mode == ViewMode::Diff
        {
            return None;
        }
        let live = self.live.as_ref()?;
        let query = self.live_query()?;
        // A new save can be computing while the last good card reaches the window.
        // Its paint belongs to that installed card regardless of the server's condition.
        if query.viewport.0 != live.width {
            return None;
        }
        let picture = live.pictures.get(&query.screen)?;
        let CardModel::Painted(installed) = picture.cards.get(&query.viewport.1)? else {
            return None;
        };
        std::rc::Rc::ptr_eq(installed, card).then_some((live, picture, query.screen))
    }

    /// A clipped or hidden card has no paint callback. After this frame, retire
    /// the previous receipt unless that same screen actually painted again.
    pub(super) fn begin_live_frame(&self, cx: &mut Context<Self>) {
        let Some(previous) = self.live.as_ref().and_then(|live| live.visible.take()) else {
            return;
        };
        let view = cx.weak_entity();
        cx.defer(move |cx| {
            let Some(view) = view.upgrade() else { return };
            let Some(live) = &view.read(cx).live else {
                return;
            };
            if !live
                .visible
                .borrow()
                .as_ref()
                .is_some_and(|shown| shown.screen == previous.screen)
            {
                live.screens.painted(&previous.screen, None);
            }
        });
    }

    pub(super) fn visible_picture(&self, card: &std::rc::Rc<PaintedCard>) -> AnyElement {
        let Some((_, picture, _)) = self.selected_picture(card) else {
            return card.card.clone().element();
        };
        let owner = picture.owner.clone();
        let drawn = card.clone();
        card.card.clone().element_with_paint(move |cx| {
            let Some(view) = owner.upgrade() else { return };
            let Some((live, _, name)) = view.read(cx).selected_picture(&drawn) else {
                return;
            };
            let notice = live.screens.notice(&name);
            live.screens.painted(&name, Some(true));
            // Only a paint that ended or changed what is said of the picture before needs another
            // frame.
            let dismissed = live.screens.notice(&name) != notice;
            live.visible.replace(Some(VisibleCard {
                screen: name,
                card: std::rc::Rc::downgrade(&drawn),
            }));
            if dismissed {
                cx.notify(view.entity_id());
            }
        })
    }

    /// That the followed server has no page at the address of the screen.
    pub(super) fn not_found(&self, run: &RunItem, screen: &ScreenItem, width: u32) -> Option<&str> {
        let (live, name) = self.live_screen(run, screen, width)?;
        let cards = live.pictures.get(&name)?.cards.values();
        cards.into_iter().find_map(|card| match card {
            CardModel::Painted(painted) => painted.not_found.as_deref(),
            CardModel::Unrenderable(_) => None,
        })
    }

    pub(super) fn live_notice(
        &self,
        run: &RunItem,
        screen: &ScreenItem,
        width: u32,
    ) -> Option<LiveNotice> {
        let live = self.live.as_ref().filter(|live| live.is_for(run))?;
        if let Some(reason) = &live.entry.cannot_follow {
            return Some(LiveNotice::cannot_follow(reason));
        }
        let (live, name) = self.live_screen(run, screen, width)?;
        live.screens.notice(&name)
    }

    pub(super) fn can_try_again(&self, run: &RunItem, screen: &ScreenItem, width: u32) -> bool {
        let live = self.live_screen(run, screen, width);
        live.is_some_and(|(live, name)| live.screens.can_try_again(&name))
    }

    pub(super) fn try_again(&mut self) {
        if let Some(live) = &mut self.live {
            live.tries += 1;
        }
    }

    /// What the server showed at the size of the shown screen, which it forgets at another width.
    fn live_at_its_size(&mut self) -> Option<(&mut Live, (u32, u32))> {
        let size = self.live_query()?.viewport;
        let live = self.live.as_mut()?;
        if live.width != size.0 {
            live.width = size.0;
            live.screens.clear();
            live.pictures.clear();
            live.begun = None;
            live.visible.take();
        }
        Some((live, size))
    }

    pub fn error(&self) -> Option<String> {
        self.error_message.clone()
    }

    pub fn live_report(&self) -> Value {
        let live = self.live.as_ref();
        live.map_or(Value::Null, |live| live.screens.report())
    }

    /// The renderer's report for the completed paint in the snapshot frame.
    /// The saved run's summary can still describe the earlier preview.
    pub fn live_card_report(&self, rows: &Value) -> Option<Value> {
        let visible = self.live.as_ref()?.visible.borrow();
        let shown = visible.as_ref()?;
        let card = shown.card.upgrade()?;
        let (live, _, name) = self.selected_picture(&card)?;
        if shown.screen != name {
            return None;
        }
        let (number, _) = live.screens.settled(&name)?;
        let row = rows.as_array()?.iter().find(|row| {
            row["screen"] == name && row["number"] == number && row["painted"] == number
        })?;
        let report = card.card.known_report()?;
        let mut entry =
            super::summary::card_report(&name, self.live_query()?.viewport, &card, &report);
        entry["number"] = Value::from(number);
        entry["condition"] = row["condition"].clone();
        entry["paintSequence"] = row["paintSequence"].clone();
        Some(entry)
    }

    /// The number of the shown screen's picture and whether it is what the server has, unless a
    /// change is on its way.
    pub fn settled_picture(&self) -> Option<(u64, bool)> {
        let (run, screen) = (self.active_run()?, self.active_screen()?);
        let (live, name) = self.live_screen(run, screen, self.card_viewport_width(screen))?;
        live.screens.settled(&name)
    }

    /// A local build can finish at a labelled static preview without ever
    /// publishing a numbered picture. A server that cannot be followed gives none.
    pub fn preview_only(&self) -> bool {
        let (Some(run), Some(screen)) = (self.active_run(), self.active_screen()) else {
            return false;
        };
        let live = self.live.as_ref().filter(|live| live.is_for(run));
        if live.is_some_and(|live| live.entry.cannot_follow.is_some()) {
            return true;
        }
        self.live_screen(run, screen, self.card_viewport_width(screen))
            .is_some_and(|(live, name)| {
                live.entry.built_execution && live.screens.preview_only(&name)
            })
    }
}

impl LiveView for DuiDesktopView {
    type Picture = RunModel;

    /// The selected screen of the followed run.
    fn live_query(&self) -> Option<LiveQuery> {
        let live = self.live.as_ref()?;
        if live.entry.cannot_follow.is_some() {
            return None;
        }
        let run = self.active_run().filter(|run| live.is_for(run))?;
        let screen = self.active_screen()?;
        let width = self.card_viewport_width(screen);
        Some(LiveQuery {
            entry: live.entry.clone(),
            state: None,
            selection: live.tries,
            viewport: (width, viewport_height(width)),
            screen: model_name(self.run_models.get(&run.id)?, screen)?,
        })
    }

    /// Each screen has its own window here, so only the shown one is seen.
    fn live_in_view(&self) -> Vec<String> {
        let shown = self.live_query().map(|query| query.screen);
        shown.into_iter().collect()
    }

    fn hear_live(&mut self, news: Vec<LiveNews>, cx: &mut Context<Self>) {
        if let Some((live, _)) = self.live_at_its_size() {
            let changed = if live.entry.built_execution {
                live.screens.hear_built(news, |screen| {
                    live.pictures.remove(screen);
                    live.begun.take_if(|begun| begun.screen == screen);
                })
            } else {
                live.screens.hear(news)
            };
            live::name_previews_in_time(cx, |view: &Self| Some(&view.live.as_ref()?.screens));
            // A frame of a full map takes long.
            if changed {
                cx.notify();
            }
        }
    }

    /// The map, its selection and its place stay as they are.
    fn draw_live(
        &mut self,
        picture: LivePicture<RunModel>,
        now_ms: fn() -> f64,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawing {
        let (scale, text, lang) = (self.card_scale, self.card_text.clone(), self.lang);
        let Some((live, (width, height))) = self.live_at_its_size() else {
            return Drawing::Done;
        };
        live.begun = None;
        let screen = picture.screen.clone();
        if let Some(model) = live.screens.begin(picture, now_ms) {
            match model_card::read_screen(&model, &screen, "") {
                Ok(read) => {
                    live.begun = Some(Begun {
                        screen,
                        height,
                        model,
                        card: BegunCard::new(read, (width, height), scale, text),
                    });
                    return Drawing::Unfinished;
                }
                Err(reason) => {
                    let reason = lang.unpainted(&reason);
                    live.screens.end(&screen, Err(reason), now_ms);
                }
            }
        }
        cx.notify();
        Drawing::Done
    }

    fn go_on_live(
        &mut self,
        screen: &str,
        now_ms: fn() -> f64,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawing {
        let lang = self.lang;
        let Some((live, _)) = self.live_at_its_size() else {
            return Drawing::Nothing;
        };
        let Some(mut begun) = live.begun.take_if(|begun| begun.screen == screen) else {
            return Drawing::Nothing;
        };
        let Some(card) = begun.card.go_on(a_while()) else {
            live.begun = Some(begun);
            return Drawing::Unfinished;
        };
        let drawn = match &card {
            CardModel::Unrenderable(reason) => Err(lang.unpainted(reason)),
            CardModel::Painted(_) => {
                let picture = Picture {
                    owner: cx.weak_entity(),
                    model: begun.model,
                    cards: BTreeMap::from([(begun.height, card)]),
                };
                live.pictures.insert(begun.screen, picture);
                Ok(())
            }
        };
        live.screens.end(screen, drawn, now_ms);
        cx.notify();
        Drawing::Done
    }

    fn await_live(&mut self, awaited: bool, _: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            live.awaited = awaited;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{options::LaunchOptions, snapshot};
    use dui_render_gpui::viewer::{ProjectManifest, live::LiveSource};
    use gpui_kit::{
        AnyWindowHandle, AppContext, Entity, HeadlessAppContext,
        test::{TestQueryExt, TestWindowExt},
    };
    use serde_json::json;
    use std::{
        cell::RefCell,
        collections::VecDeque,
        fs, future,
        path::Path,
        rc::Rc,
        task::{Poll, Waker},
        time::Duration,
    };

    /// A model whose one screen says `words`.
    fn model(words: &str) -> Value {
        let at = json!({"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
        json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0"},
            "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [{
                "id": "screen-home", "name": "Home", "route": "/", "component": "Home",
                "origin": "syntax", "location": at,
            }],
            "components": [{"id": "Home", "name": "Home", "location": at, "root": {
                "kind": "element", "id": "root", "tag": "p", "style": [], "location": at,
                "children": [{
                    "kind": "text", "id": "words", "location": at,
                    "parts": [{"kind": "literal", "value": words}],
                }],
            }}],
        })
    }

    /// The number of a picture that never comes.
    const STUCK: u64 = 7;
    /// The number of a picture that the server answers with an error each time.
    const LOST: u64 = 6;

    /// Gives its answers one after another, an error for `null`, then waits for more.
    #[derive(Clone)]
    struct Script {
        answers: Rc<RefCell<VecDeque<Value>>>,
        waits: Rc<RefCell<Option<Waker>>>,
        asked: Rc<RefCell<Vec<String>>>,
        loaded: Rc<RefCell<Vec<String>>>,
    }

    impl LiveSource for Script {
        type Picture = RunModel;

        async fn text(&self, path: &str) -> Result<String, String> {
            if let Some(number) = path.strip_prefix("/api/live/model?number=") {
                self.loaded.borrow_mut().push(number.to_owned());
                if number == STUCK.to_string() {
                    return future::pending().await;
                }
                if number == LOST.to_string() {
                    return Err("the server has ended".to_owned());
                }
                let mut live = model(&format!("picture {number}"));
                live["documentStyle"] = json!({
                    "rootFontSize": {"value": 19, "unit": "px"}, "colorScheme": "light"
                });
                return Ok(live.to_string());
            }
            self.asked.borrow_mut().push(path.to_owned());
            let next = future::poll_fn(|cx| match self.answers.borrow_mut().pop_front() {
                Some(answer) => Poll::Ready(answer),
                None => {
                    *self.waits.borrow_mut() = Some(cx.waker().clone());
                    Poll::Pending
                }
            });
            match next.await {
                Value::Null => Err("no server".to_owned()),
                answer => Ok(answer.to_string()),
            }
        }

        async fn picture(&self, _: &LiveQuery, model: &str) -> Result<RunModel, String> {
            if model.contains("picture 9") {
                return Err("too many styles".to_owned());
            }
            Ok(RunModel {
                expanded: model_card::read_model(model),
                ..RunModel::missing()
            })
        }

        fn now_ms() -> f64 {
            std::thread_local! {
                static TICK: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
            }
            TICK.with(|tick| {
                tick.set(tick.get() + 1);
                f64::from(tick.get())
            })
        }
    }

    fn saved_run(dir: &Path) -> RunItem {
        fs::write(dir.join("source-model.json"), model("archived").to_string()).expect("model");
        RunItem {
            id: "run-1".into(),
            project_id: "shop".into(),
            project_name: "shop".into(),
            branch: None,
            project_path: None,
            run_dir: Some(dir.to_owned()),
            created_at_ms: 1,
            screens: vec![ScreenItem {
                id: "/".into(),
                path: "/".into(),
                native_source: None,
                cells: Vec::new(),
                outgoing: Vec::new(),
            }],
        }
    }

    /// What a hidden window over a saved run does with the answers of the server.
    struct Followed {
        cx: HeadlessAppContext,
        handle: AnyWindowHandle,
        view: Entity<DuiDesktopView>,
        script: Script,
        _home: tempfile::TempDir,
    }

    fn follow(answers: impl Into<VecDeque<Value>>) -> Followed {
        follow_with_build(answers, false)
    }

    fn follow_with_build(answers: impl Into<VecDeque<Value>>, built_execution: bool) -> Followed {
        follow_run(
            answers,
            &json!([{"key": "k", "version": "run-1", "followsServer": true,
                "builtExecution": built_execution}]),
        )
    }

    fn follow_run(answers: impl Into<VecDeque<Value>>, runs: &Value) -> Followed {
        let home = tempfile::tempdir().expect("home");
        let mut cx = snapshot::undrawn_app();
        let opts = LaunchOptions {
            dui_home: home.path().join("nothing"),
            ..LaunchOptions::default()
        };
        let (handle, view) = snapshot::open_offscreen(&mut cx, opts).expect("window");
        let script = Script {
            answers: Rc::new(RefCell::new(answers.into())),
            waits: Rc::default(),
            asked: Rc::default(),
            loaded: Rc::default(),
        };
        let mut runs = ProjectManifest::from_value(runs).expect("runs").projects;
        let source = script.clone();
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.workspace.runs = vec![saved_run(home.path())];
                view.live = Some(Live::new(runs.remove(0)));
                live::follow(source, window, cx);
            });
        })
        .expect("window");
        // The archived models name the screen.
        snapshot::settle(&mut cx, handle, &view).expect("cards");
        cx.advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        Followed {
            cx,
            handle,
            view,
            script,
            _home: home,
        }
    }

    impl Followed {
        fn shown_card(&self) -> Value {
            self.cx.read_entity(&self.view, |view, _| {
                view.live_card_report(&view.live_report())
                    .unwrap_or(Value::Null)
            })
        }

        fn frame(&mut self, change: impl FnOnce(&mut DuiDesktopView)) -> Value {
            self.cx
                .update_window(self.handle, |_, window, cx| {
                    self.view.update(cx, |view, cx| {
                        change(view);
                        cx.notify();
                    });
                    window.render_frame(cx);
                })
                .expect("draw native card");
            report(self)
        }

        /// The server says one more thing after all that it said before was taken in.
        fn hear(&mut self, answer: Value) {
            self.script.answers.borrow_mut().push_back(answer);
            if let Some(waker) = self.script.waits.borrow_mut().take() {
                waker.wake();
            }
            self.cx.run_until_parked();
        }
    }

    fn screen(name: &str, condition: &str, number: u64) -> Value {
        json!({
            "screen": name, "condition": condition, "reason": "missing bracket",
            "picture": {"number": number, "times": {}},
        })
    }

    fn has_home_card(followed: &mut Followed) -> bool {
        followed.cx.read_entity(&followed.view, |view, _| {
            let live = view.live.as_ref().expect("following");
            live.pictures
                .get("screen-home")
                .is_some_and(|picture| picture.cards.contains_key(&800))
        })
    }

    #[test]
    fn a_server_that_cannot_be_followed_is_not_asked_and_the_card_says_why() {
        let runs = json!([{"key": "k", "version": "run-1", "liveAvailable": false,
            "cannotFollow": "The server cannot be followed:\nno entry file found"}]);
        let mut followed = follow_run([Value::Null], &runs);
        assert_eq!(*followed.script.asked.borrow(), Vec::<String>::new());
        followed.cx.read_entity(&followed.view, |view, _| {
            assert!(view.preview_only());
        });
        followed
            .cx
            .update_window(followed.handle, |_, window, cx| {
                window.render_frame(cx);
                for words in ["Current page not drawn", "no entry file found"] {
                    let mut elements = window.elements().into_iter();
                    assert!(
                        elements.any(|e| e.value().or(e.label()).is_some_and(|s| s == words)),
                        "{words}"
                    );
                }
            })
            .expect("frame");
    }

    /// Whether a new frame says `words`.
    fn says(followed: &mut Followed, words: &str) -> bool {
        followed
            .cx
            .update_window(followed.handle, |_, window, cx| {
                window.render_frame(cx);
                let mut elements = window.elements().into_iter();
                elements.any(|e| e.value().or(e.label()).is_some_and(|said| said == words))
            })
            .expect("frame")
    }

    #[test]
    fn the_saved_preview_is_named_until_the_first_picture_of_the_server() {
        for built in [false, true] {
            let mut followed = follow_with_build([], built);
            let news = |condition: &str| json!({"screen": "screen-home", "condition": condition});
            followed.hear(json!({"revision": 1, "screens": [news("loading")]}));
            // The words come after a while of the real clock.
            std::thread::sleep(Duration::from_millis(300));
            assert!(says(&mut followed, "Saved preview"), "built: {built}");
            assert_eq!(report(&mut followed)[0]["condition"], "loading");
            followed.hear(json!({"revision": 2, "screens": [{
                "screen": "screen-home", "condition": "current",
                "picture": {"number": 1, "modelRevision": 2, "times": {}},
            }]}));
            assert!(has_home_card(&mut followed));
            // The first frame puts the picture on the window.
            says(&mut followed, "");
            assert!(!says(&mut followed, "Saved preview"), "built: {built}");
        }
    }

    #[test]
    fn a_detached_build_loses_the_last_number_even_if_the_archive_is_current() {
        let mut followed = follow_with_build(
            [json!({"revision": 1, "screens": [{
                "screen": "screen-home", "condition": "current",
                "picture": {"number": 1, "modelRevision": 1, "times": {}}
            }]})],
            true,
        );
        assert_eq!(report(&mut followed)[0]["number"], 1);
        assert!(has_home_card(&mut followed));
        followed.hear(json!({"revision": 2, "screens": [{
            "screen": "screen-home", "condition": "current"
        }]}));
        let status = report(&mut followed);
        assert!(status[0]["number"].is_null(), "{status}");
        assert_eq!(status[0]["condition"], "failed");
        assert!(!has_home_card(&mut followed));
    }

    #[test]
    fn a_local_build_returns_to_the_saved_preview_until_the_next_picture() {
        let current = |revision: u64, number: u64| {
            json!({"revision": revision, "screens": [{
                "screen": "screen-home", "condition": "current",
                "picture": {"number": number, "modelRevision": revision, "times": {}},
            }]})
        };
        for condition in ["unbuilt", "failed"] {
            let mut followed = follow_with_build([current(1, 1)], true);
            assert_eq!(report(&mut followed)[0]["number"], 1);
            assert!(has_home_card(&mut followed));

            followed.hear(json!({"revision": 2, "screens": [{
                "screen": "screen-home", "condition": condition, "reason": "missing bracket",
            }]}));
            let status = report(&mut followed);
            assert_eq!(status[0]["condition"], condition);
            assert_eq!(status[0]["reason"], "missing bracket");
            assert!(status[0]["number"].is_null(), "{status}");
            assert!(!has_home_card(&mut followed));
            assert!(followed.shown_card().is_null());
            followed.cx.read_entity(&followed.view, |view, _| {
                assert_eq!(view.settled_picture(), None);
                assert!(view.preview_only());
            });
            followed
                .cx
                .update_window(followed.handle, |_, window, cx| {
                    window.render_frame(cx);
                    assert!(window.elements().iter().any(|element| {
                        element
                            .value()
                            .or(element.label())
                            .is_some_and(|s| s == "missing bracket")
                    }));
                })
                .expect("preview frame");

            followed.hear(current(3, 2));
            assert_eq!(*followed.script.loaded.borrow(), ["1", "2"]);
            let recovered = report(&mut followed);
            assert_eq!(recovered[0]["condition"], "current");
            assert_eq!(recovered[0]["number"], 2);
            assert!(has_home_card(&mut followed));
        }
    }

    #[test]
    fn the_report_belongs_to_the_drawn_card_and_leaves_the_archive_alone() {
        let news = |revision: u64, condition: &str, number| json!({"revision": revision, "screens": [screen("screen-home", condition, number)]});
        let mut followed = follow([news(1, "current", 1)]);
        let saved = followed
            .cx
            .read_entity(&followed.view, |view, _| view.summary());
        let archived = &saved["modelCards"]["cards"][0];
        assert_eq!(archived["model"], "source", "{saved}");
        followed.frame(|_| {});
        let shown = followed.shown_card();
        assert_eq!(shown["screen"], "screen-home", "{shown}");
        assert_eq!(shown["model"], "expanded");
        assert_eq!(shown["viewport"], json!([1280, 800]));
        assert_eq!(shown["number"], 1);
        assert_eq!(shown["paintSequence"], 1);
        assert_eq!(shown["condition"], "current");
        assert!(shown["report"]["unresolved"].is_array());
        assert!(shown["report"]["unrenderable"].is_array());
        let has_root_gap = |entry: &Value| {
            entry["report"]["unresolved"]
                .as_array()
                .expect("issues")
                .iter()
                .any(|issue| issue["property"] == "rootFontSize")
        };
        assert!(has_root_gap(archived), "{archived}");
        assert!(!has_root_gap(&shown), "{shown}");
        assert_ne!(archived["unverified"], shown["unverified"]);

        followed.hear(news(2, "computing", 1));
        followed.frame(|_| {});
        assert!(followed.shown_card().is_null());
        followed.hear(news(3, "failed", 1));
        followed.frame(|_| {});
        let old = followed.shown_card();
        assert_eq!(old["condition"], "failed");
        assert_eq!(old["number"], 1);
        assert_eq!(old["report"], shown["report"]);
        followed.hear(news(4, "current", 2));
        followed.frame(|_| {});
        let next = followed.shown_card();
        assert_eq!(next["number"], 2);
        assert_eq!(next["paintSequence"], 2);
        followed.cx.read_entity(&followed.view, |view, _| {
            assert_eq!(view.summary(), saved);
            assert!(view.live_card_report(&json!([])).is_none());
            let mut earlier = view.live_report();
            earlier[0]["painted"] = json!(1);
            assert!(view.live_card_report(&earlier).is_none());
        });
    }

    #[test]
    fn a_hidden_snapshot_does_not_keep_the_last_paint() {
        let mut followed = follow([json!({
            "revision": 1, "screens": [screen("screen-home", "current", 1)]
        })]);
        assert_eq!(followed.frame(|_| {})[0]["painted"], 1);
        followed
            .cx
            .update_window(followed.handle, |_, _, cx| {
                followed.view.update(cx, |view, cx| {
                    view.show_capture_evidence = true;
                    cx.notify();
                });
            })
            .expect("hide card");
        snapshot::render_frame(&mut followed.cx, followed.handle).expect("hidden frame");
        followed.cx.read_entity(&followed.view, |view, _| {
            let rows = view.live_report();
            assert!(view.live_card_report(&rows).is_none());
            assert!(rows[0]["painted"].is_null(), "{rows}");
            assert!(rows[0]["paintedAtMs"].is_null());
            assert_eq!(rows[0]["paintSequence"], 1);
        });
    }

    #[test]
    fn another_viewport_cannot_use_the_last_frames_report() {
        let mut followed = follow([json!({
            "revision": 1, "screens": [screen("screen-home", "current", 1)]
        })]);
        followed.frame(|_| {});
        assert_eq!(followed.shown_card()["viewport"], json!([1280, 800]));
        followed.frame(|view| {
            view.selected_width = 390;
            assert!(view.live_card_report(&view.live_report()).is_none());
        });
        assert!(followed.shown_card().is_null());
    }

    #[test]
    fn a_retired_card_cannot_claim_a_newer_picture() {
        let current = |n| json!({"revision": n, "screens": [screen("screen-home", "current", n)]});
        let mut followed = follow([current(1)]);
        let old = followed.cx.read_entity(&followed.view, |view, _| {
            let live = view.live.as_ref().expect("live");
            let CardModel::Painted(card) = &live.pictures["screen-home"].cards[&800] else {
                panic!("paintable model");
            };
            assert!(view.selected_picture(card).is_some());
            card.clone()
        });
        followed.hear(current(2));
        followed.cx.read_entity(&followed.view, |view, _| {
            assert!(view.selected_picture(&old).is_none());
            let live = view.live.as_ref().expect("live");
            let CardModel::Painted(new) = &live.pictures["screen-home"].cards[&800] else {
                panic!("new card");
            };
            assert!(!Rc::ptr_eq(&old, new));
            assert!(view.selected_picture(new).is_some());
        });
        followed
            .cx
            .update_window(followed.handle, |_, _, cx| {
                followed.view.update(cx, |view, _| {
                    let live = view.live.as_mut().expect("live");
                    let CardModel::Painted(new) = live.pictures["screen-home"].cards[&800].clone()
                    else {
                        panic!("new card");
                    };
                    // Clearing the card cache may retain the same execution number.
                    live.forget_cards();
                    assert!(live.screens.report()[0]["painted"].is_null());
                    assert!(view.selected_picture(&new).is_none());
                });
            })
            .expect("reset cache");
    }

    #[test]
    fn a_desktop_picture_is_numbered_as_painted_only_by_its_visible_card() {
        let current = |n| json!({"revision": n, "screens": [screen("screen-home", "current", n)]});
        let mut followed = follow([current(1)]);
        assert_eq!(report(&mut followed)[0]["number"], 1);
        let first = followed.frame(|_| {});
        assert_eq!(first[0]["painted"], 1, "{first}");
        assert_eq!(first[0]["paintSequence"], 1);
        assert!(first[0]["paintedAtMs"].is_number());
        followed.hear(current(2));
        let second = followed.frame(|_| {});
        assert_eq!(second[0]["painted"], 2, "{second}");
        assert_eq!(second[0]["paintSequence"], 2);
        followed.hear(current(3));
        let third = followed.frame(|_| {});
        assert_eq!(third[0]["number"], 3);
        assert_eq!(third[0]["painted"], 3, "{third}");
        assert_eq!(third[0]["paintSequence"], 3);
        assert_eq!(
            followed.frame(|_| {})[0]["paintedAtMs"],
            third[0]["paintedAtMs"]
        );

        // Let the server and layout finish both calls, but keep their card hidden.
        followed.frame(|view| view.show_capture_evidence = true);
        followed.hear(current(4));
        followed.hear(current(5));
        let hidden = followed.frame(|_| {});
        assert_eq!(hidden[0]["number"], 5);
        assert!(hidden[0]["painted"].is_null());
        assert_eq!(hidden[0]["paintSequence"], 3);
        let visible = followed.frame(|view| view.show_capture_evidence = false);
        assert_eq!(visible[0]["painted"], 5);
        assert_eq!(visible[0]["paintSequence"], 4);
    }

    #[test]
    fn a_completed_card_is_counted_even_when_the_next_save_is_computing() {
        let news = |revision: u64, condition: &str, number| json!({"revision": revision, "screens": [screen("screen-home", condition, number)]});
        let mut followed = follow([news(1, "current", 1)]);
        assert_eq!(followed.frame(|_| {})[0]["painted"], 1);
        // Delay the second card's first visible frame until after the following save.
        followed.frame(|view| view.show_capture_evidence = true);
        followed.hear(news(2, "current", 2));
        followed.hear(news(3, "computing", 2));
        let during = followed.frame(|view| view.show_capture_evidence = false);
        assert_eq!(during[0]["condition"], "computing");
        assert_eq!(during[0]["number"], 2);
        assert_eq!(during[0]["painted"], 2);
        assert_eq!(during[0]["paintSequence"], 2);
        followed.hear(news(4, "current", 3));
        let last = followed.frame(|_| {});
        assert_eq!(last[0]["painted"], 3);
        assert_eq!(last[0]["paintSequence"], 3);
        followed.hear(news(5, "failed", 3));
        let old = followed.frame(|_| {});
        assert_eq!(old[0]["condition"], "failed");
        assert_eq!(old[0]["painted"], 3);
        assert_eq!(old[0]["paintSequence"], 3);
    }

    #[test]
    fn the_same_picture_needs_a_new_paint_after_being_hidden_or_rebuilt() {
        let mut followed = follow([json!({
            "revision": 1, "screens": [screen("screen-home", "current", 1)]
        })]);
        let mut visible = followed.frame(|_| {});
        let mut pan = 0.;
        for hide in 0..4 {
            let hidden = followed.frame(|view| match hide {
                0 => view.show_capture_evidence = true,
                1 => view.canvas_diff_enabled = true,
                2 => {
                    view.auto_fit = false;
                    pan = std::mem::replace(&mut view.pan_x, -100_000.);
                }
                _ => {
                    let live = view.live.as_mut().expect("live");
                    live.forget_cards();
                    assert!(live.screens.report()[0]["painted"].is_null());
                    view.show_capture_evidence = true;
                }
            });
            assert_eq!(hidden[0]["number"], 1);
            assert!(hidden[0]["painted"].is_null(), "{hide}: {hidden}");
            assert!(followed.shown_card().is_null(), "{hide}");
            assert!(hidden[0]["paintedAtMs"].is_null());
            let again = followed.frame(|view| {
                view.show_capture_evidence = false;
                view.canvas_diff_enabled = false;
                if hide == 2 {
                    view.pan_x = pan;
                }
            });
            assert_eq!(again[0]["painted"], 1, "{hide}: {again}");
            assert_eq!(followed.shown_card()["number"], 1, "{hide}");
            assert_eq!(again[0]["paintSequence"], 1);
            assert!(
                again[0]["paintedAtMs"].as_f64().expect("new paint")
                    > visible[0]["paintedAtMs"].as_f64().expect("old paint")
            );
            visible = again;
        }
    }

    #[test]
    fn a_save_takes_the_place_of_the_archived_picture_and_an_error_leaves_it() {
        let mut followed = follow([
            json!({"revision": 1, "screens": [screen("screen-home", "current", 1)]}),
            json!({"revision": 2, "screens": [screen("screen-home", "failed", 1)]}),
        ]);
        let asked = followed.script.asked.borrow().clone();
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(asked[0].starts_with("/api/live?run=k&screen=screen-home&width=1280&height=800"));
        assert!(asked[2].ends_with("&since=2"));
        let report = followed
            .cx
            .read_entity(&followed.view, |view, _| view.live_report());
        assert_eq!(report[0]["number"], 1, "{report}");
        assert_eq!(report[0]["condition"], "failed");
        assert!(has_home_card(&mut followed));
        assert!(
            !followed
                .cx
                .read_entity(&followed.view, |view, _| view.preview_only())
        );
        let seen = followed
            .cx
            .update_window(followed.handle, |_, window, cx| {
                window.render_frame(cx);
                let elements = window.elements();
                elements
                    .iter()
                    .filter_map(|element| element.value().or(element.label()))
                    .map(|words| words.to_string())
                    .collect::<Vec<_>>()
            })
            .expect("frame");
        assert!(
            seen.iter().any(|words| words == "missing bracket"),
            "{seen:?}"
        );
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_asked_for_once_and_says_why() {
        let current = |revision: u64, number: u64| json!({"revision": revision, "screens": [screen("screen-home", "current", number)]});
        let mut followed = follow([current(1, 1)]);
        followed.hear(current(2, 9));
        followed.hear(current(3, 9));
        assert_eq!(*followed.script.loaded.borrow(), ["1", "9"]);
        let report = followed
            .cx
            .read_entity(&followed.view, |view, _| view.live_report());
        assert_eq!(report[0]["number"], 1, "{report}");
        assert_eq!(report[0]["condition"], "failed");
        assert_eq!(report[0]["reason"], "too many styles");
    }

    fn report(followed: &mut Followed) -> Value {
        followed
            .cx
            .read_entity(&followed.view, |view, _| view.live_report())
    }

    #[test]
    fn an_error_is_said_while_the_picture_of_another_screen_loads() {
        let mut followed = follow([
            json!({"revision": 1, "screens": [
                screen("a", "current", STUCK), screen("screen-home", "current", 1),
            ]}),
            json!({"revision": 2, "screens": [screen("screen-home", "failed", 1)]}),
        ]);
        assert_eq!(*followed.script.loaded.borrow(), ["1", "7"]);
        let report = report(&mut followed);
        let home = &report[1];
        assert_eq!(home["condition"], "failed", "{report}");
        assert_eq!(home["reason"], "missing bracket");
        assert_eq!(home["number"], 1);
    }

    /// A page that takes longer than one step to lay out.
    fn large_page(number: u64) -> LivePicture<RunModel> {
        let mut page = model(&format!("picture {number}"));
        let root = &mut page["components"][0]["root"];
        let mut row = root.clone();
        row["children"][0]["parts"][0]["value"] = json!("a row with a few words");
        let children = root["children"].as_array_mut().expect("children");
        children.extend((0..3000).map(|place| {
            row["id"] = json!(format!("row{place}"));
            row["children"][0]["id"] = json!(format!("words{place}"));
            row.clone()
        }));
        LivePicture {
            screen: "screen-home".to_owned(),
            number,
            picture: Ok(RunModel {
                expanded: model_card::read_model(&page.to_string()),
                ..RunModel::missing()
            }),
            times: json!({}),
        }
    }

    impl Followed {
        fn turn<R>(
            &mut self,
            turn: impl FnOnce(&mut DuiDesktopView, &mut Window, &mut Context<DuiDesktopView>) -> R,
        ) -> R {
            self.cx
                .update_window(self.handle, |_, window, cx| {
                    self.view.update(cx, |view, cx| turn(view, window, cx))
                })
                .expect("turn")
        }

        fn go_on(&mut self) -> Drawing {
            self.turn(|view, window, cx| view.go_on_live("screen-home", Script::now_ms, window, cx))
        }
    }

    #[test]
    fn a_picture_of_the_server_is_drawn_in_steps_and_the_newest_one_wins() {
        let mut followed = follow([json!({
            "revision": 1, "screens": [screen("screen-home", "current", 1)]
        })]);
        let begin = |followed: &mut Followed, number| {
            let picture = large_page(number);
            followed.turn(|view, window, cx| view.draw_live(picture, Script::now_ms, window, cx))
        };
        assert_eq!(begin(&mut followed, 2), Drawing::Unfinished);
        assert_eq!(followed.go_on(), Drawing::Unfinished);
        // The picture before stays.
        assert_eq!(followed.frame(|_| {})[0]["painted"], 1);
        assert_eq!(begin(&mut followed, 3), Drawing::Unfinished);
        let mut steps = 1;
        while followed.go_on() == Drawing::Unfinished {
            steps += 1;
            assert_eq!(report(&mut followed)[0]["number"], 1);
        }
        assert!(steps > 1, "{steps}");
        assert_eq!(followed.frame(|_| {})[0]["painted"], 3);
        assert_eq!(followed.go_on(), Drawing::Nothing);
        // A window with other pixels cannot use what was begun for the old ones.
        assert_eq!(begin(&mut followed, 4), Drawing::Unfinished);
        followed.turn(|view, _, _| view.live.as_mut().expect("live").forget_cards());
        assert_eq!(followed.go_on(), Drawing::Nothing);
    }

    #[test]
    fn the_saved_cards_are_drawn_when_a_picture_of_the_server_never_comes() {
        for number in [STUCK, LOST] {
            let mut followed = follow([json!({
                "revision": 1, "screens": [screen("screen-home", "current", number)]
            })]);
            assert_eq!(followed.script.loaded.borrow()[0], number.to_string());
            followed.turn(|view, _, cx| {
                view.model_cards.clear();
                cx.notify();
            });
            let Followed {
                cx, handle, view, ..
            } = &mut followed;
            let drawn = snapshot::settle_within(cx, *handle, view, Duration::from_secs(10));
            assert_eq!(drawn, Ok(()), "picture {number}");
        }
    }

    #[test]
    fn news_that_changes_nothing_on_the_screen_gives_no_frame() {
        let news = |revision: u64, condition: &str| json!({"revision": revision, "screens": [screen("screen-home", condition, 1)]});
        let mut followed = follow([news(1, "current")]);
        followed.frame(|_| {});
        let frames = Rc::new(std::cell::Cell::new(0));
        let (counted, view) = (frames.clone(), followed.view.clone());
        let _counting = followed
            .cx
            .update(|cx| cx.observe(&view, move |_, _| counted.set(counted.get() + 1)));
        followed.hear(news(2, "current"));
        // The saved picture stands there, and nothing is said over it.
        followed.hear(json!({"revision": 3, "screens": [
            screen("screen-home", "current", 1), {"screen": "other", "condition": "loading"},
        ]}));
        assert_eq!(frames.get(), 0);
        assert_eq!(followed.script.asked.borrow().len(), 4);
        followed.hear(news(4, "computing"));
        assert_eq!(frames.get(), 1);
        followed.hear(news(5, "computing"));
        assert_eq!(frames.get(), 1);
        followed.hear(news(6, "failed"));
        assert_eq!(frames.get(), 2);
        assert_eq!(report(&mut followed)[1]["condition"], "failed");
    }

    #[test]
    fn a_picture_is_called_old_from_the_news_of_the_next_one() {
        let new = |number: u64| json!({"revision": number, "screens": [screen("screen-home", "current", number)]});
        let mut followed = follow([new(1)]);
        followed.hear(new(STUCK));
        let report = report(&mut followed);
        assert_eq!(report[0]["number"], 1, "{report}");
        assert_eq!(report[0]["condition"], "loading");
    }

    #[test]
    fn the_shown_screen_never_waits_for_the_rest_of_the_map() {
        // A save arrives while the picture of another screen is on its way.
        let followed = follow([
            json!({"revision": STUCK, "screens": [
                screen("a", "current", STUCK), screen("screen-home", "current", 1),
            ]}),
            json!({"revision": 8, "screens": [screen("screen-home", "current", 8)]}),
        ]);
        let asked = followed.script.asked.borrow().clone();
        assert!(asked[1].ends_with("&since=7"), "{asked:?}");
        assert!(asked[2].ends_with("&since=8"), "{asked:?}");
        let loaded = followed.script.loaded.borrow().clone();
        assert!(loaded.contains(&"8".to_owned()), "{loaded:?}");
        assert_eq!(loaded.last().map(String::as_str), Some("7"), "{loaded:?}");
    }

    #[test]
    fn a_screen_shown_again_is_followed_once() {
        // Each error makes the one who asked wait a second, so the first is still there when the
        // screen comes back.
        let mut followed = follow([Value::Null, Value::Null, Value::Null, Value::Null]);
        let left = followed
            .view
            .update(&mut followed.cx, |view, _| view.live.take());
        followed.cx.advance_clock(Duration::from_millis(200));
        followed.cx.run_until_parked();
        followed
            .view
            .update(&mut followed.cx, |view, _| view.live = left);
        for _ in 0..30 {
            followed.cx.advance_clock(Duration::from_millis(200));
            followed.cx.run_until_parked();
        }
        // Four errors, and one that waits for an answer.
        assert_eq!(followed.script.asked.borrow().len(), 5);
    }

    #[test]
    fn a_screen_that_left_only_between_two_looks_is_still_followed() {
        let current = json!({"revision": 1, "screens": [screen("screen-home", "current", 1)]});
        let mut followed = follow([Value::Null, current]);
        // The error came at once, so it is tried again after a second. The selection is looked at
        // every 150 ms, so not in the 60 ms after 950 ms.
        for _ in 0..5 {
            followed.cx.advance_clock(Duration::from_millis(150));
            followed.cx.run_until_parked();
        }
        assert_eq!(followed.script.asked.borrow().len(), 1);
        let left = followed
            .view
            .update(&mut followed.cx, |view, _| view.live.take());
        followed.cx.advance_clock(Duration::from_millis(60));
        followed.cx.run_until_parked();
        followed
            .view
            .update(&mut followed.cx, |view, _| view.live = left);
        for _ in 0..4 {
            followed.cx.advance_clock(Duration::from_millis(150));
            followed.cx.run_until_parked();
        }
        assert_eq!(*followed.script.loaded.borrow(), ["1"]);
    }
}

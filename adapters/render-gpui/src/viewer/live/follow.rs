//! Follows the server behind `dui open` for the shown run. What it says about the screens is
//! told at once. New routes can fetch their first picture beside a save on the selected screen.

use super::{LiveCondition, LiveNews, LivePicture, LiveQuery, LiveRoutes};
use crate::viewer::{archive::Drawing, rest::idle};
use gpui::{AsyncWindowContext, Context, Task, WeakEntity, Window};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    future::Future,
    rc::{Rc, Weak},
    time::Duration,
};

/// How soon another selected screen is followed instead.
const SELECTION_CHECK: Duration = Duration::from_millis(150);
/// How long a server that does not answer is left alone.
const RETRY: Duration = Duration::from_secs(1);
/// How long other work waits for the download of a picture. The server is on this computer: about
/// 0.3 s were measured on a slow one. A picture that takes much longer may never come.
const DOWNLOAD: Duration = Duration::from_secs(1);

/// A view that shows the screens of a run as the running server has them.
pub trait LiveView: Sized + 'static {
    /// What the view draws a screen from.
    type Picture: 'static;

    /// What to follow now, if anything.
    fn live_query(&self) -> Option<LiveQuery>;

    /// The screens that somebody sees, the most important one first.
    fn live_in_view(&self) -> Vec<String>;

    /// The screens and links that the app has by now, before what is said about them.
    fn follow_map(&mut self, _map: &Value, _window: &mut Window, _cx: &mut Context<Self>) {}

    /// Map viewers can also retire routes absent from a newer snapshot and
    /// tell the loader which screens have no archived picture to stand in.
    fn follow_routes(
        &mut self,
        map: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> LiveRoutes {
        self.follow_map(map, window, cx);
        let removed = map["gone"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        LiveRoutes {
            arrived: Vec::new(),
            removed,
        }
    }

    /// Why the list of the screens may be older than the sources. Null when it is not.
    fn hear_routes_note(&mut self, _note: &Value, _cx: &mut Context<Self>) {}

    /// Shows what the server said. Whoever saves a file waits for it, so this takes no time.
    fn hear_live(&mut self, news: Vec<LiveNews>, cx: &mut Context<Self>);

    /// Shows a picture that the server has now, or begins to: [`Self::go_on_live`] draws the
    /// rest of an unfinished one.
    fn draw_live(
        &mut self,
        picture: LivePicture<Self::Picture>,
        now_ms: fn() -> f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawing;

    /// Goes on for a short time with the picture of `screen` that [`Self::draw_live`] began.
    /// `Drawing::Nothing` when it is not being drawn any more.
    fn go_on_live(
        &mut self,
        _screen: &str,
        _now_ms: fn() -> f64,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Drawing {
        Drawing::Done
    }

    /// Whether the picture of a screen that somebody sees is on its way. Other work that takes
    /// long can wait for it.
    fn await_live(&mut self, _awaited: bool, _cx: &mut Context<Self>) {}
}

/// How a view reaches `dui open`.
pub trait LiveSource: 'static {
    type Picture;

    /// The answer for an absolute path with its query.
    fn text(&self, path: &str) -> impl Future<Output = Result<String, String>>;

    /// Reads a model, with the images and fonts it names, for the run of `query`.
    fn picture(
        &self,
        query: &LiveQuery,
        model: &str,
    ) -> impl Future<Output = Result<Self::Picture, String>>;

    /// The wall clock, in milliseconds since 1970.
    fn now_ms() -> f64;
}

/// Follows the shown run as long as the view lives.
pub fn follow<V: LiveView, S: LiveSource<Picture = V::Picture>>(
    source: S,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let source = Rc::new(source);
    // Two windows do not open in the same moment.
    let viewer: Rc<str> = S::now_ms().to_string().into();
    cx.spawn_in(window, async move |view, cx| {
        let mut followed: Option<LiveQuery> = None;
        let mut run: Option<Rc<Run<V, S>>> = None;
        // Ends when another one takes its place.
        let mut _asking: Option<Task<()>> = None;
        while let Ok(query) = view.update(cx, |view, _| view.live_query()) {
            if query != followed {
                _asking = None;
                run = query.as_ref().map(|query| {
                    let same = run.take().filter(|run| run.shows(query));
                    same.unwrap_or_else(|| Rc::new(Run::new(&view, &source, &viewer, query)))
                });
                let _ = view.update(cx, |view, cx| view.await_live(false, cx));
                if let (Some(run), Some(query)) = (&run, &query) {
                    let (run, query) = (Rc::clone(run), query.clone());
                    _asking = Some(cx.spawn(async move |cx| run.ask(&query, cx).await));
                }
                followed = query;
            }
            cx.background_executor().timer(SELECTION_CHECK).await;
        }
    })
    .detach();
}

/// A run at one size, over the change of the shown screen.
struct Run<V, S> {
    view: WeakEntity<V>,
    source: Rc<S>,
    /// Which of the open viewers this is: `dui open` keeps the page open that was selected last.
    viewer: Rc<str>,
    /// Server pages share a run. A built picture belongs to one selection.
    query: LiveQuery,
    heard: RefCell<Heard>,
}

/// What the server said, and what became of it.
#[derive(Default)]
struct Heard {
    revision: Option<u64>,
    /// The number of the drawn picture, by screen.
    drawn: BTreeMap<String, u64>,
    /// The pictures that are not drawn yet, by screen.
    awaited: BTreeMap<String, Awaited>,
    /// A newly added route has no archived picture while it waits.
    arrivals: BTreeSet<String>,
    first: Loader,
    ordinary: Loader,
    drawing: Option<Queue>,
    waiting: Option<Queue>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Queue {
    First,
    Ordinary,
}

#[derive(Default)]
struct Loader {
    loading: Option<(String, u64)>,
    /// Nobody waits for this download any more: it failed or takes long.
    late: bool,
    /// Replacing a pending download of the same screen does not restart its wait.
    limit: Option<Task<()>>,
    task: Option<Task<()>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Awaited {
    number: u64,
    times: Value,
}

impl Heard {
    fn routes(&mut self, changes: LiveRoutes) {
        for name in changes.removed {
            self.drawn.remove(&name);
            self.awaited.remove(&name);
            self.arrivals.remove(&name);
        }
        self.arrivals.extend(changes.arrived);
    }

    fn loader(&self, queue: Queue) -> &Loader {
        match queue {
            Queue::First => &self.first,
            Queue::Ordinary => &self.ordinary,
        }
    }

    fn loader_mut(&mut self, queue: Queue) -> &mut Loader {
        match queue {
            Queue::First => &mut self.first,
            Queue::Ordinary => &mut self.ordinary,
        }
    }

    /// Takes an answer in and gives what there is to say about it.
    fn take(&mut self, answer: &Value, built_screen: Option<&str>) -> Vec<LiveNews> {
        self.revision = answer["revision"].as_u64();
        let screens = answer["screens"].as_array().into_iter().flatten();
        let news = screens.filter_map(|screen| {
            let name = screen["screen"].as_str()?.to_owned();
            let mut condition = LiveCondition::parse(screen)?;
            let number = screen["picture"]["number"].as_u64();
            // The archive can still be current after its local project is
            // detached. Only the requested screen owes us a built picture.
            if built_screen == Some(name.as_str())
                && number.is_none()
                && condition == LiveCondition::Current
            {
                condition = LiveCondition::Failed("Local execution unavailable".to_owned());
            }
            // Restoring the same files may revive the same execution number.
            // A preview displayed in between retired the old picture.
            if built_screen.is_some() && number.is_none() {
                self.drawn.remove(&name);
            }
            let new = number.filter(|new| self.drawn.get(&name) != Some(new));
            match new {
                Some(number) => {
                    let times = screen["picture"]["times"].clone();
                    self.awaited.insert(name.clone(), Awaited { number, times });
                }
                None => {
                    self.awaited.remove(&name);
                }
            }
            Some(LiveNews {
                screen: name,
                condition,
                awaited: new.is_some(),
                place: screen["place"].as_str().map(str::to_owned),
            })
        });
        news.collect()
    }

    /// The awaited picture that matters most, when these screens are in view.
    fn next(&self, queue: Queue, in_view: &[String]) -> Option<(String, u64)> {
        // Viewport and selection changes reorder ordinary work. Once a first
        // picture starts, only its own replacement or deletion can stop it.
        if queue == Queue::First {
            if self.arrivals.is_empty() {
                return None;
            }
            if let Some(loading) = &self.first.loading
                && self.awaits(loading)
            {
                return Some(loading.clone());
            }
        }
        let first = queue == Queue::First;
        let mut names = in_view
            .iter()
            .chain(self.awaited.keys())
            .filter(|name| self.arrivals.contains(*name) == first);
        names.find_map(|name| Some((name.clone(), self.awaited.get(name)?.number)))
    }

    /// A new task replaces the old one only when the wanted picture changes.
    fn schedule(&mut self, queue: Queue, in_view: &[String]) -> bool {
        let next = self.next(queue, in_view);
        let loader = self.loader_mut(queue);
        if loader.loading == next {
            return false;
        }
        let replaces_pending = loader.limit.is_some()
            && matches!(
                (&loader.loading, &next),
                (Some((old, _)), Some((new, _))) if old == new
            );
        if !replaces_pending {
            loader.limit = None;
            loader.late = false;
        }
        loader.loading = next;
        self.release(queue);
        true
    }

    /// The archive can resume just one unfinished layout. The other loader
    /// may finish its download but must wait before it starts drawing.
    fn begin_drawing(&mut self, queue: Queue) -> bool {
        if self.drawing.is_some_and(|other| other != queue) {
            self.waiting = Some(queue);
            return false;
        }
        self.drawing = Some(queue);
        true
    }

    /// Hand off to a ready picture before a burst of saves can claim the next turn.
    fn release(&mut self, queue: Queue) {
        if self.drawing == Some(queue) {
            self.drawing = self.waiting.take();
        } else if self.waiting == Some(queue) {
            self.waiting = None;
        }
    }

    fn finish(&mut self, (screen, number): (String, u64)) {
        self.awaited.remove(&screen);
        self.arrivals.remove(&screen);
        self.drawn.insert(screen, number);
    }

    fn awaits(&self, (name, number): &(String, u64)) -> bool {
        self.awaited
            .get(name)
            .is_some_and(|awaited| awaited.number == *number)
    }
}

impl<V: LiveView, S: LiveSource<Picture = V::Picture>> Run<V, S> {
    fn new(view: &WeakEntity<V>, source: &Rc<S>, viewer: &Rc<str>, query: &LiveQuery) -> Self {
        Self {
            view: view.clone(),
            source: Rc::clone(source),
            viewer: Rc::clone(viewer),
            query: query.clone(),
            heard: RefCell::default(),
        }
    }

    fn shows(&self, query: &LiveQuery) -> bool {
        self.query.same_run(query)
    }

    /// Asks for what is new, one long request after another.
    async fn ask(self: Rc<Self>, query: &LiveQuery, cx: &mut AsyncWindowContext) {
        self.load_next(cx);
        while self.view.upgrade().is_some() {
            // A run that is not shown now may be back before the next look at the selection,
            // which then finds nothing new.
            if !self.is_shown(cx) {
                cx.background_executor().timer(SELECTION_CHECK).await;
                continue;
            }
            let since = self.heard.borrow().revision;
            let answer = self.source.text(&address(query, &self.viewer, since)).await;
            let answer = answer.and_then(|answer| {
                serde_json::from_str::<Value>(&answer).map_err(|error| error.to_string())
            });
            let Ok(answer) = answer else {
                cx.background_executor().timer(RETRY).await;
                continue;
            };
            // The server says the same again when the run is back.
            if !self.is_shown(cx) {
                continue;
            }
            if !agrees(query, &answer) {
                cx.background_executor().timer(RETRY).await;
                continue;
            }
            let built_screen = query.entry.built_execution.then_some(query.screen.as_str());
            if built_screen.is_none() && answer["map"].is_object() {
                let map = &answer["map"];
                let changes = self
                    .view
                    .update_in(cx, |view, window, cx| view.follow_routes(map, window, cx));
                if let Ok(changes) = changes {
                    self.heard.borrow_mut().routes(changes);
                }
            }
            let news = self.heard.borrow_mut().take(&answer, built_screen);
            let _ = self.view.update(cx, |view, cx| {
                view.hear_routes_note(&answer["routes"], cx);
                view.hear_live(news, cx);
            });
            self.load_next(cx);
        }
    }

    fn is_shown(&self, cx: &mut AsyncWindowContext) -> bool {
        let shown = self.view.update(cx, |view, _| view.live_query());
        shown.is_ok_and(|shown| shown.is_some_and(|shown| self.shows(&shown)))
    }

    /// Keep one download for new routes and one for ordinary updates. A
    /// loader must never keep its owning run alive across an await.
    fn load_next(self: &Rc<Self>, cx: &mut AsyncWindowContext) {
        let Ok(in_view) = self.view.update(cx, |view, _| view.live_in_view()) else {
            return;
        };
        for queue in [Queue::First, Queue::Ordinary] {
            if !self.heard.borrow_mut().schedule(queue, &in_view) {
                continue;
            }
            let run = Rc::downgrade(self);
            let loading = self.heard.borrow().loader(queue).loading.is_some();
            let task =
                loading.then(|| cx.spawn(async move |cx| Self::load_all(run, queue, cx).await));
            self.heard.borrow_mut().loader_mut(queue).task = task;
        }
        self.tell_whether_awaited(&in_view, cx);
    }

    async fn load_all(run: Weak<Self>, queue: Queue, cx: &mut AsyncWindowContext) {
        while let Some(current) = run.upgrade() {
            let Some((screen, number)) = current.heard.borrow().loader(queue).loading.clone()
            else {
                return;
            };
            let (query, source) = (current.query.clone(), Rc::clone(&current.source));
            let times = current.heard.borrow().awaited[&screen].times.clone();
            if current.heard.borrow().loader(queue).limit.is_none() {
                let late = run.clone();
                let limit = cx.spawn(async move |cx| {
                    cx.background_executor().timer(DOWNLOAD).await;
                    let download = late
                        .upgrade()
                        .and_then(|run| run.heard.borrow().loader(queue).loading.clone());
                    if let Some(download) = download {
                        Self::wait_no_longer(&late, queue, &download, cx);
                    }
                });
                current.heard.borrow_mut().loader_mut(queue).limit = Some(limit);
            }
            drop(current);
            let loaded = load(&*source, &query, number, times).await;
            let Some(current) = run.upgrade() else {
                return;
            };
            current.heard.borrow_mut().loader_mut(queue).limit = None;
            let shown = current.is_shown(cx);
            drop(current);
            match loaded {
                Ok(_) if !shown => {
                    cx.background_executor().timer(SELECTION_CHECK).await;
                }
                Ok((picture, times)) => {
                    let picture = LivePicture {
                        screen,
                        number,
                        picture,
                        times,
                    };
                    Self::draw(run.clone(), queue, picture, cx).await;
                }
                // A newer picture may have taken its place; the next answer names it.
                Err(_) => {
                    Self::wait_no_longer(&run, queue, &(screen, number), cx);
                    cx.background_executor().timer(RETRY).await;
                }
            }
            let Some(run) = run.upgrade() else {
                return;
            };
            let Ok(in_view) = run.view.update(cx, |view, _| view.live_in_view()) else {
                return;
            };
            let mut heard = run.heard.borrow_mut();
            heard.release(queue);
            heard.schedule(queue, &in_view);
            drop(heard);
            run.tell_whether_awaited(&in_view, cx);
        }
    }

    /// Lets other work go on while `download` is still tried. Its drawing makes that wait again.
    fn wait_no_longer(
        run: &Weak<Self>,
        queue: Queue,
        download: &(String, u64),
        cx: &mut AsyncWindowContext,
    ) {
        let Some(run) = run.upgrade() else {
            return;
        };
        let Ok(in_view) = run.view.update(cx, |view, _| view.live_in_view()) else {
            return;
        };
        let mut heard = run.heard.borrow_mut();
        let loader = heard.loader_mut(queue);
        if loader.loading.as_ref() != Some(download) {
            return;
        }
        loader.late = true;
        drop(heard);
        run.tell_whether_awaited(&in_view, cx);
    }

    fn tell_whether_awaited(&self, in_view: &[String], cx: &mut AsyncWindowContext) {
        let heard = self.heard.borrow();
        let awaited = heard.drawing.is_some()
            || [&heard.first, &heard.ordinary].iter().any(|loader| {
                loader
                    .loading
                    .as_ref()
                    .is_some_and(|(name, _)| !loader.late && in_view.contains(name))
            });
        drop(heard);
        let _ = self
            .view
            .update(cx, |view, cx| view.await_live(awaited, cx));
    }

    /// Shows a picture, unless the server has a newer one of the same screen. What the server
    /// says meanwhile passes between the parts of the drawing.
    async fn draw(
        run: Weak<Self>,
        queue: Queue,
        picture: LivePicture<V::Picture>,
        cx: &mut AsyncWindowContext,
    ) {
        let loaded = (picture.screen.clone(), picture.number);
        let mut picture = Some(picture);
        loop {
            // The one who draws must not keep the run that owns it.
            let Some(run) = run.upgrade() else {
                return;
            };
            if !run.heard.borrow().awaits(&loaded) || !run.is_shown(cx) {
                return;
            }
            if !run.heard.borrow_mut().begin_drawing(queue) {
                drop(run);
                idle(cx).await;
                continue;
            }
            let drawing = run.view.update_in(cx, |view, window, cx| {
                let drawing = match picture.take() {
                    Some(picture) => view.draw_live(picture, S::now_ms, window, cx),
                    None => view.go_on_live(&loaded.0, S::now_ms, window, cx),
                };
                if drawing == Drawing::Unfinished {
                    view.await_live(true, cx);
                }
                drawing
            });
            match drawing {
                Ok(Drawing::Unfinished) => {}
                Ok(Drawing::Done) => {
                    // One that cannot be read or drawn stays so; asking for it again would not
                    // help.
                    run.heard.borrow_mut().finish(loaded);
                    return;
                }
                Ok(Drawing::Nothing) | Err(_) => return,
            }
            drop(run);
            idle(cx).await;
        }
    }
}

/// The numbered picture, or why it cannot be read, and how long its steps took. An error when
/// the server did not give its model.
async fn load<S: LiveSource>(
    source: &S,
    query: &LiveQuery,
    number: u64,
    mut times: Value,
) -> Result<(Result<S::Picture, String>, Value), String> {
    let started = S::now_ms();
    let text = source
        .text(&format!("/api/live/model?number={number}"))
        .await?;
    let fetched = S::now_ms();
    let picture = source.picture(query, &text).await;
    times["viewport"] = json!(query.viewport);
    times["heardAtMs"] = json!(started);
    times["fetchMs"] = json!(fetched - started);
    times["readMs"] = json!(S::now_ms() - fetched);
    Ok((picture, times))
}

fn agrees(query: &LiveQuery, answer: &Value) -> bool {
    !query.entry.built_execution
        || answer["screens"].as_array().is_some_and(|screens| {
            screens.iter().all(|screen| {
                let picture = &screen["picture"];
                picture.is_null()
                    || (screen["screen"] == query.screen
                        && (screen["condition"] == "current"
                            || screen["condition"] == "incomplete")
                        && picture["modelRevision"].is_u64()
                        && picture["number"].is_u64()
                        && picture["state"].as_str() == query.state.as_deref())
            })
        })
}

fn address(query: &LiveQuery, viewer: &str, since: Option<u64>) -> String {
    let (width, height) = query.viewport;
    let viewer = if query.entry.built_execution {
        String::new()
    } else {
        let tries = Some(query.selection).filter(|tries| *tries > 0);
        let tries = tries.map(|tries| format!("&tries={tries}"));
        format!("&viewer={}{}", encoded(viewer), tries.unwrap_or_default())
    };
    let since = since.map(|since| format!("&since={since}"));
    let state = query
        .state
        .as_deref()
        .filter(|_| query.entry.built_execution)
        .map(|name| format!("&state={}", encoded(name)));
    format!(
        "/api/live?run={}&screen={}&width={width}&height={height}{viewer}{}{}",
        encoded(&query.entry.key),
        encoded(&query.screen),
        state.unwrap_or_default(),
        since.unwrap_or_default()
    )
}

/// Percent-encodes everything but the unreserved characters of RFC 3986.
fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_built_picture_belongs_to_one_selected_state_and_viewport() {
        let runs =
            json!([{"key":"r", "version":"one", "followsServer":true, "builtExecution":true}]);
        let mut query = LiveQuery {
            entry: crate::viewer::ProjectManifest::from_value(&runs)
                .expect("runs")
                .projects
                .remove(0),
            screen: "route:/".into(),
            viewport: (390, 844),
            state: Some("guest & café".into()),
            selection: 2,
        };
        assert_eq!(
            address(&query, "window", Some(8)),
            "/api/live?run=r&screen=route%3A%2F&width=390&height=844&state=guest%20%26%20caf%C3%A9&since=8"
        );
        let reply = json!({"screens":[{"screen":"route:/", "condition":"current",
            "picture":{"number":3, "modelRevision":7, "state":"guest & café"}}]});
        assert!(agrees(&query, &reply));
        assert!(agrees(&query, &json!({"screens":[]})));
        let mut next = query.clone();
        next.selection += 2;
        assert!(!query.same_run(&next));
        next = query.clone();
        next.state = Some("member".into());
        assert!(!agrees(&next, &reply));
        assert!(!query.same_run(&next));
        next = query.clone();
        next.viewport = (1440, 920);
        assert!(!query.same_run(&next));
        next = query.clone();
        next.screen = "other".into();
        assert!(!agrees(&next, &reply));
        assert!(!query.same_run(&next));
        query.entry.built_execution = false;
        next.entry.built_execution = false;
        assert!(query.same_run(&next));
        query.selection = 0;
        let url = address(&query, "view & 1", None);
        assert!(!url.contains("&state="));
        assert!(url.ends_with("&viewer=view%20%26%201"));
        query.selection = 1;
        assert_eq!(address(&query, "view & 1", None), format!("{url}&tries=1"));
    }

    fn answer(revision: u64, screens: &[(&str, &str, u64)]) -> Value {
        let screens: Vec<_> = screens
            .iter()
            .map(|(screen, condition, number)| {
                json!({"screen": screen, "condition": condition, "reason": "missing bracket",
                    "picture": {"number": number, "times": {}}})
            })
            .collect();
        json!({"revision": revision, "screens": screens})
    }

    #[test]
    fn a_removed_route_cancels_its_download_and_can_be_drawn_again() {
        let mut heard = Heard::default();
        let available = answer(
            3,
            &[
                ("a", "current", 1),
                ("b", "current", 2),
                ("c", "current", 3),
            ],
        );
        heard.take(&available, None);
        heard.drawn.insert("a".to_owned(), 1);
        heard.routes(LiveRoutes {
            arrived: Vec::new(),
            removed: vec!["a".into(), "b".into()],
        });
        heard.take(
            &json!({"revision":4,"map":{"gone":["a","b"]},"screens":[]}),
            None,
        );
        assert_eq!(heard.next(Queue::Ordinary, &[]), Some(("c".to_owned(), 3)));
        assert!(!heard.awaits(&("b".to_owned(), 2)));
        let news = heard.take(&available, None);
        assert!(news.iter().all(|row| row.awaited));
    }

    #[test]
    fn a_new_route_draws_beside_a_stalled_download_and_repeated_saves() {
        struct Source;
        impl LiveSource for Source {
            type Picture = String;

            async fn text(&self, path: &str) -> Result<String, String> {
                if path == "/api/live/model?number=1" {
                    return std::future::pending().await;
                }
                Ok(path.to_owned())
            }

            async fn picture(&self, _: &LiveQuery, model: &str) -> Result<String, String> {
                Ok(model.to_owned())
            }

            fn now_ms() -> f64 {
                0.
            }
        }

        let runs = json!([{"key":"r","version":"one","followsServer":true}]);
        let query = LiveQuery {
            entry: crate::viewer::ProjectManifest::from_value(&runs)
                .expect("runs")
                .projects
                .remove(0),
            screen: "selected".into(),
            viewport: (390, 844),
            state: None,
            selection: 0,
        };
        let mut heard = Heard::default();
        let shown = ["selected", "earlier", "new"].map(str::to_owned);
        heard.take(&answer(1, &[("earlier", "current", 1)]), None);
        assert!(heard.schedule(Queue::Ordinary, &shown));
        let earlier = heard.ordinary.loading.clone().expect("earlier download");
        let mut stalled = std::pin::pin!(load(&Source, &query, earlier.1, json!({})));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(stalled.as_mut().poll(&mut cx).is_pending());

        heard.routes(LiveRoutes {
            arrived: vec!["new".into()],
            removed: vec![],
        });
        let mut screens = crate::viewer::live::LiveScreens::default();
        screens.hear(heard.take(&answer(2, &[("new", "current", 2)]), None));
        assert!(heard.schedule(Queue::First, &shown));
        assert!(!heard.schedule(Queue::Ordinary, &shown));
        let first = heard.first.loading.clone().expect("independent download");
        let loaded = gpui::block_on(load(&Source, &query, first.1, json!({}))).expect("download");
        assert_eq!(loaded.0.as_deref(), Ok("/api/live/model?number=2"));
        assert!(stalled.as_mut().poll(&mut cx).is_pending());

        for number in 3..20 {
            heard.take(&answer(number, &[("selected", "current", number)]), None);
            assert!(heard.schedule(Queue::Ordinary, &shown));
            assert_eq!(heard.ordinary.loading, Some(("selected".into(), number)));
            assert!(!heard.schedule(Queue::First, &shown));
            assert_eq!(heard.first.loading.as_ref(), Some(&first));
            if number == 3 {
                assert!(heard.begin_drawing(Queue::Ordinary));
                assert!(!heard.begin_drawing(Queue::First));
            } else {
                assert!(!heard.begin_drawing(Queue::Ordinary));
                assert!(heard.begin_drawing(Queue::First));
            }
        }
        screens.take(
            LivePicture {
                screen: first.0.clone(),
                number: first.1,
                picture: loaded.0,
                times: loaded.1,
            },
            Source::now_ms,
            |_, _| Ok(()),
        );
        heard.finish(first);
        screens.painted("new", Some(true));
        let report = screens.report();
        assert_eq!(report[0]["painted"], 2);
        assert_eq!(report[0]["times"]["viewport"], json!([390, 844]));
        assert!(heard.schedule(Queue::First, &shown));
        assert!(heard.first.loading.is_none());
        assert_eq!(heard.drawn.get("new"), Some(&2));
        assert!(heard.begin_drawing(Queue::Ordinary));
    }

    #[test]
    fn a_first_download_rejects_older_revisions_and_restarts_after_readdition() {
        let mut heard = Heard::default();
        let add = || LiveRoutes {
            arrived: vec!["x".into()],
            removed: vec![],
        };
        heard.routes(add());
        heard.take(&answer(1, &[("x", "current", 1)]), None);
        assert!(heard.schedule(Queue::First, &[]));
        heard.take(&answer(2, &[("x", "current", 2)]), None);
        assert!(heard.schedule(Queue::First, &[]));
        assert!(!heard.awaits(&("x".into(), 1)));
        assert_eq!(heard.first.loading, Some(("x".into(), 2)));
        assert!(heard.begin_drawing(Queue::First));
        heard.routes(LiveRoutes {
            arrived: vec![],
            removed: vec!["x".into()],
        });
        assert!(heard.schedule(Queue::First, &[]));
        assert!(heard.first.loading.is_none() && heard.drawing.is_none());
        assert!(heard.arrivals.is_empty() && heard.awaited.is_empty());
        heard.routes(add());
        heard.take(&answer(4, &[("x", "current", 2)]), None);
        assert!(heard.schedule(Queue::First, &[]));
        assert_eq!(heard.first.loading, Some(("x".into(), 2)));
    }

    #[test]
    fn the_screens_that_somebody_sees_are_loaded_before_the_rest() {
        let mut heard = Heard::default();
        let all = [
            ("a", "current", 1),
            ("b", "current", 2),
            ("c", "current", 3),
        ];
        let news = heard.take(&answer(3, &all), None);
        assert!(news.iter().all(|news| news.awaited));
        let in_view = ["c", "other", "b"].map(str::to_owned);
        let mut order = Vec::new();
        while let Some((name, number)) = heard.next(Queue::Ordinary, &in_view) {
            heard.awaited.remove(&name);
            heard.drawn.insert(name.clone(), number);
            order.push(name);
        }
        assert_eq!(order, ["c", "b", "a"]);
    }

    #[test]
    fn a_cached_build_can_replace_the_preview_again_after_an_interrupted_write() {
        let mut heard = Heard::default();
        heard.drawn.insert("a".into(), 3);
        let failed = json!({"revision": 7, "screens": [
            {"screen":"a", "condition":"failed", "reason":"invalid inputs"}
        ]});
        heard.take(&failed, Some("a"));
        assert!(heard.next(Queue::Ordinary, &[]).is_none());
        let news = heard.take(&answer(8, &[("a", "current", 3)]), Some("a"));
        assert!(news[0].awaited);
        assert_eq!(heard.next(Queue::Ordinary, &[]), Some(("a".into(), 3)));
    }

    #[test]
    fn only_the_selected_local_screen_needs_a_number_with_current() {
        let mut heard = Heard::default();
        let answer = json!({"revision":7,"screens":[
            {"screen":"a", "condition":"current"},
            {"screen":"b", "condition":"current"}
        ]});
        let news = heard.take(&answer, Some("a"));
        assert!(matches!(news[0].condition, LiveCondition::Failed(_)));
        assert_eq!(news[1].condition, LiveCondition::Current);
        let ordinary = heard.take(&answer, None);
        assert_eq!(ordinary[0].condition, LiveCondition::Current);
        assert_eq!(ordinary[1].condition, LiveCondition::Current);
    }

    #[test]
    fn a_newer_picture_takes_the_place_of_the_awaited_one() {
        let mut heard = Heard::default();
        heard.take(&answer(1, &[("a", "current", 1)]), None);
        heard.take(&answer(2, &[("a", "current", 2)]), None);
        assert_eq!(heard.revision, Some(2));
        let picture = |number| ("a".to_owned(), number);
        assert!(!heard.awaits(&picture(1)) && heard.awaits(&picture(2)));
        heard.awaited.clear();
        heard.drawn.insert("a".to_owned(), 2);
        // An error names the last good picture, which is drawn already.
        let news = heard.take(&answer(3, &[("a", "failed", 2)]), None);
        assert!(!news[0].awaited && heard.next(Queue::Ordinary, &[]).is_none());
        assert_eq!(
            news[0].condition,
            LiveCondition::Failed("missing bracket".to_owned())
        );
    }
}

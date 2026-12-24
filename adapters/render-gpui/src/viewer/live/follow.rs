//! Asks `dui open` for the changes of the shown run, one long request after another.

use super::{LiveAnswer, LiveCondition, LiveQuery, ProjectEntry};
use gpui::{AsyncWindowContext, Context, WeakEntity, Window};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::Future,
    rc::Rc,
    time::Duration,
};

/// How soon another selected screen is followed instead.
const SELECTION_CHECK: Duration = Duration::from_millis(150);
/// How long a server that does not answer is left alone.
const RETRY: Duration = Duration::from_secs(1);

/// A view that shows the screens of a run as the running server has them.
pub trait LiveView: Sized + 'static {
    /// What the view draws a screen from.
    type Picture: 'static;

    /// What to follow now, if anything.
    fn live_query(&self) -> Option<LiveQuery>;

    /// Shows what the server said.
    fn apply_live(
        &mut self,
        answer: LiveAnswer<Self::Picture>,
        now_ms: fn() -> f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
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

/// What the viewer knows already, over the change of the shown screen.
#[derive(Default)]
struct Heard {
    run: Option<(ProjectEntry, (u32, u32))>,
    revision: Option<u64>,
    /// The number of the drawn picture, by screen.
    drawn: BTreeMap<String, u64>,
}

/// Follows the shown run as long as the view lives.
pub fn follow<V: LiveView, S: LiveSource<Picture = V::Picture>>(
    source: S,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let source = Rc::new(source);
    cx.spawn_in(window, async move |view, cx| {
        let heard = Rc::new(RefCell::new(Heard::default()));
        let latest = Rc::new(Cell::new(0));
        let mut followed: Option<LiveQuery> = None;
        while let Ok(query) = view.update(cx, |view, _| view.live_query()) {
            if query != followed
                && let Some(query) = query.clone()
            {
                let run = Some((query.entry.clone(), query.viewport));
                if heard.borrow().run != run {
                    *heard.borrow_mut() = Heard {
                        run,
                        ..Heard::default()
                    };
                }
                latest.set(latest.get() + 1);
                let shown = Shown {
                    turn: latest.get(),
                    latest: Rc::clone(&latest),
                    view: view.clone(),
                    source: Rc::clone(&source),
                    query,
                    heard: Rc::clone(&heard),
                };
                cx.spawn(async move |cx| shown.follow(cx).await).detach();
            }
            followed = query;
            cx.background_executor().timer(SELECTION_CHECK).await;
        }
    })
    .detach();
}

/// One screen while the view shows it.
struct Shown<V, S> {
    /// The number of this one and of the latest. When the view comes back to a screen, the one
    /// that followed it before may still wait for an answer.
    turn: u64,
    latest: Rc<Cell<u64>>,
    view: WeakEntity<V>,
    source: Rc<S>,
    query: LiveQuery,
    heard: Rc<RefCell<Heard>>,
}

impl<V: LiveView, S: LiveSource<Picture = V::Picture>> Shown<V, S> {
    /// Ends when another one follows the view; what it did not take in then is asked for again.
    /// Only [`follow`] decides that. A screen that is not shown now may be back before the next
    /// look at the selection, which then finds nothing new and starts nobody.
    async fn follow(&self, cx: &mut AsyncWindowContext) {
        while self.turn == self.latest.get() && self.view.upgrade().is_some() {
            if !self.is_shown(cx) {
                cx.background_executor().timer(SELECTION_CHECK).await;
                continue;
            }
            let since = self.heard.borrow().revision;
            let Ok(answer) = self.ask(since).await else {
                cx.background_executor().timer(RETRY).await;
                continue;
            };
            if self.hear_all(&answer, cx).await {
                self.heard.borrow_mut().revision = answer["revision"].as_u64();
            }
        }
    }

    /// Takes in what is known of all screens, the shown one first, and at most one picture of
    /// another screen: a new picture of the shown one never waits for the rest of the map.
    /// Whether nothing is left.
    async fn hear_all(&self, answer: &Value, cx: &mut AsyncWindowContext) -> bool {
        let mut screens: Vec<&Value> = answer["screens"].as_array().into_iter().flatten().collect();
        screens.sort_by_key(|screen| screen["screen"] != self.query.screen);
        let mut others = 0;
        for screen in screens {
            if !self.is_shown(cx) {
                return false;
            }
            if screen["screen"] != self.query.screen && self.new_picture(screen).is_some() {
                others += 1;
                if others > 1 {
                    continue;
                }
            }
            self.hear(screen, cx).await;
        }
        others <= 1 && self.is_shown(cx)
    }

    /// The number of a picture that is not drawn yet.
    fn new_picture(&self, screen: &Value) -> Option<u64> {
        let number = screen["picture"]["number"].as_u64();
        let drawn = screen["screen"]
            .as_str()
            .and_then(|name| self.heard.borrow().drawn.get(name).copied());
        number.filter(|_| number != drawn)
    }

    fn is_shown(&self, cx: &mut AsyncWindowContext) -> bool {
        let shown = self.view.update(cx, |view, _| view.live_query());
        self.turn == self.latest.get()
            && shown.is_ok_and(|shown| shown.as_ref() == Some(&self.query))
    }

    /// Takes in what the server says about one screen.
    async fn hear(&self, screen: &Value, cx: &mut AsyncWindowContext) {
        let (Some(name), Some(condition)) =
            (screen["screen"].as_str(), LiveCondition::parse(screen))
        else {
            return;
        };
        let mut picture = None;
        if let Some(new) = self.new_picture(screen) {
            // A newer picture may have replaced this one meanwhile; the next answer names it.
            let Ok((read, times)) = self.load(new, screen).await else {
                return;
            };
            // One that cannot be read stays so; asking for it again would not help.
            if !self.is_shown(cx) {
                return;
            }
            self.heard.borrow_mut().drawn.insert(name.to_owned(), new);
            picture = Some((new, read, times));
        }
        let answer = LiveAnswer {
            screen: name.to_owned(),
            condition,
            picture,
        };
        let _ = self.view.update_in(cx, |view, window, cx| {
            view.apply_live(answer, S::now_ms, window, cx);
        });
    }

    async fn ask(&self, since: Option<u64>) -> Result<Value, String> {
        let text = self.source.text(&address(&self.query, since)).await?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    }

    /// The numbered picture, or why it cannot be read, and how long its steps took. An error when
    /// the server did not give its model.
    async fn load(
        &self,
        number: u64,
        screen: &Value,
    ) -> Result<(Result<V::Picture, String>, Value), String> {
        let mut times = screen["picture"]["times"].clone();
        let started = S::now_ms();
        let path = format!("/api/live/model?number={number}");
        let text = self.source.text(&path).await?;
        let fetched = S::now_ms();
        let picture = self.source.picture(&self.query, &text).await;
        times["heardAtMs"] = json!(started);
        times["fetchMs"] = json!(fetched - started);
        times["readMs"] = json!(S::now_ms() - fetched);
        Ok((picture, times))
    }
}

fn address(query: &LiveQuery, since: Option<u64>) -> String {
    let (width, height) = query.viewport;
    let since = since.map(|since| format!("&since={since}"));
    format!(
        "/api/live?run={}&screen={}&width={width}&height={height}{}",
        encoded(&query.entry.key),
        encoded(&query.screen),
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

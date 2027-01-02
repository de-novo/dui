//! The screens as the developer's running server has them: what a viewer asks `dui open` for, and
//! how the answers take the place of the archived pictures. The map viewer and the desktop app
//! follow the server through here.

mod follow;
mod screens;

pub use super::archive::Drawing;
pub use follow::{LiveSource, LiveView, follow};
pub use screens::{LiveNotice, LiveScreens, StandIn};

use super::{Archive, ProjectEntry, Viewer, archive::Card, rest::a_while};
use gpui::{Context, Window};
use serde_json::Value;

/// The run whose changes a viewer shows, and the screen that it shows most of all.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveQuery {
    pub entry: ProjectEntry,
    pub viewport: (u32, u32),
    pub screen: String,
    /// Only local execution reads the declared state. Server pages share a run.
    pub state: Option<String>,
    /// Counts the selections of a built picture, or how often somebody wanted another try of a
    /// screen of the server.
    pub selection: u64,
}

impl LiveQuery {
    fn same_run(&self, other: &Self) -> bool {
        self.entry == other.entry
            && self.viewport == other.viewport
            && (!self.entry.built_execution || self == other)
    }
}

/// What the server said about a screen.
pub struct LiveNews {
    pub screen: String,
    pub condition: LiveCondition,
    /// The server has a picture that is not drawn yet.
    pub awaited: bool,
    /// Where the sources have the screen by now, without a line when nobody knows it.
    pub place: Option<String>,
}

/// The routes that changed when the viewer accepted a map snapshot.
#[derive(Default)]
pub struct LiveRoutes {
    pub arrived: Vec<String>,
    pub removed: Vec<String>,
}

/// A picture of a screen or why it cannot be read, with its number and how long its steps took.
pub struct LivePicture<Picture> {
    pub screen: String,
    pub number: u64,
    pub picture: Result<Picture, String>,
    pub times: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum LiveCondition {
    #[default]
    Loading,
    Current,
    /// The picture is what the server has, without the content of some elements.
    Incomplete(String),
    /// The page of the screen is still being opened, and a file was saved since.
    Opening(String),
    /// The page took in a change and computes for long already.
    Computing,
    /// The picture is what the server has, but the server is silent about a saved file.
    Silent(String),
    /// The shown picture is not what the source says, and why.
    Failed(String),
    /// The same, because the server did not give the page. It can do so at another time.
    Refused(String),
    /// The same, because the page used up its processor time.
    TimeLimit {
        seconds: u64,
        reason: String,
    },
    /// Nothing runs the app, and its sources or its build are newer than the picture.
    Unbuilt(String),
}

impl LiveCondition {
    pub fn parse(answer: &Value) -> Option<Self> {
        let reason = || answer["reason"].as_str().unwrap_or("unknown").to_owned();
        match answer["condition"].as_str()? {
            "loading" => Some(Self::Loading),
            "current" => Some(Self::Current),
            "incomplete" => Some(Self::Incomplete(reason())),
            "opening" => Some(Self::Opening(reason())),
            "computing" => Some(Self::Computing),
            "silent" => Some(Self::Silent(reason())),
            "failed" => Some(match answer["timeLimitMs"].as_u64() {
                Some(limit) => Self::TimeLimit {
                    seconds: limit.div_ceil(1000),
                    reason: reason(),
                },
                None if answer["refused"] == true => Self::Refused(reason()),
                None => Self::Failed(reason()),
            }),
            "unbuilt" => Some(Self::Unbuilt(reason())),
            _ => None,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Current => "current",
            Self::Incomplete(_) => "incomplete",
            Self::Opening(_) => "opening",
            Self::Computing => "computing",
            Self::Silent(_) => "silent",
            Self::Failed(_) | Self::Refused(_) | Self::TimeLimit { .. } => "failed",
            Self::Unbuilt(_) => "unbuilt",
        }
    }
}

/// Why the list of the screens may be older than the sources of the app. The pictures of the
/// screens have their own notices.
#[derive(Clone, Debug, PartialEq)]
pub enum RoutesNote {
    /// The routes are those of the saved map, and the router did not run since.
    Unconfirmed,
    /// Something was saved after the router ran.
    Old,
    /// The router ran again without success, and why.
    Failed(String),
    /// A limit ended the router, and which. The next save alone brings no new run.
    Limited(String),
    /// The routes come from the page files, and these settings of the app can change them.
    SettingsUnread(String),
}

impl RoutesNote {
    pub fn parse(note: &Value) -> Option<Self> {
        let reason = || note["reason"].as_str().unwrap_or("unknown").to_owned();
        match note["status"].as_str()? {
            "unconfirmed" => Some(Self::Unconfirmed),
            "old" => Some(Self::Old),
            "failed" => Some(Self::Failed(reason())),
            "limited" => Some(Self::Limited(reason())),
            "settings-unread" => Some(Self::SettingsUnread(reason())),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Unconfirmed => "Routes from the saved map".to_owned(),
            Self::Old => "Routes may be old: a file changed".to_owned(),
            Self::SettingsUnread(names) => format!("Not read, may change routes: {names}"),
            Self::Limited(reason) => {
                let line = reason.lines().next().unwrap_or("");
                let line: String = line.chars().take(120).collect();
                format!(
                    "Routes may be old: the router reached a limit ({line}). dui tries again when a \
                     route file changes or you open the viewer again"
                )
            }
            Self::Failed(reason)
                if reason.starts_with("executed router modules did not declare routes: probe ") =>
            {
                "Routes may be old. The router returned no routes.".to_owned()
            }
            Self::Failed(reason) => {
                // A build can answer with pages of text, and warnings can come before its error.
                let is_error = |line: &&str| {
                    line.to_lowercase().contains("error:") && !line.trim_end().ends_with(':')
                };
                let line = (reason.lines().find(is_error)).or_else(|| reason.lines().next());
                let line: String = line.unwrap_or("").trim().chars().take(120).collect();
                format!("Routes may be old: the router failed ({line})")
            }
        }
    }
}

impl Viewer {
    /// What there is to say about the routes: from the server, or else from the saved map.
    pub(super) fn routes_note(&self) -> Option<RoutesNote> {
        if self.routes_heard {
            return self.routes_note.clone();
        }
        let saved = self.archive.settings_unread.clone();
        saved.map(RoutesNote::SettingsUnread)
    }
}

impl LiveView for Viewer {
    type Picture = Archive;

    /// The selected screen, or the first one of the map, of a run that follows a server.
    fn live_query(&self) -> Option<LiveQuery> {
        let entry = &self.projects[self.active_project].entry;
        if !entry.follows_server || self.loading_project.is_some() {
            return None;
        }
        let there = |card: &usize| !self.archive.is_gone(*card);
        let mut others = self.shown().map(|(_, card)| card).filter(there);
        // A temporarily empty map (or a filter without a match) must keep
        // hearing about new routes. A removed id only keeps the subscription.
        let index = self
            .selected
            .filter(there)
            .or_else(|| others.next())
            .or_else(|| {
                if entry.built_execution {
                    return None;
                }
                (0..self.archive.cards.len())
                    .find(there)
                    .or_else(|| self.archive.cards.first().map(|_| 0))
            })?;
        let card = self.archive.cards.get(index)?;
        let (state, selection) = if entry.built_execution {
            if self.pending_state.is_some()
                || self.archive.awaiting_preview(index)
                || !card.accepts_built_picture()
            {
                return None;
            }
            (
                card.active_state_id().map(str::to_owned),
                self.built_selection,
            )
        } else {
            (None, self.tries)
        };
        Some(LiveQuery {
            entry: entry.clone(),
            viewport: (self.env.width as u32, self.env.height as u32),
            screen: card.id().to_owned(),
            state,
            selection,
        })
    }

    fn live_in_view(&self) -> Vec<String> {
        let in_view = self.archive.in_view().iter();
        let cards = in_view.filter_map(|&card| self.archive.cards.get(card));
        cards.map(|card| card.id().to_owned()).collect()
    }

    fn follow_map(&mut self, map: &Value, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_routes(map, window, cx);
    }

    fn follow_routes(
        &mut self,
        map: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> LiveRoutes {
        let changes = self.take_map(map, window);
        cx.notify();
        changes
    }

    fn hear_routes_note(&mut self, note: &Value, cx: &mut Context<Self>) {
        let note = RoutesNote::parse(note);
        if self.routes_note != note || !self.routes_heard {
            self.routes_heard = true;
            self.routes_note = note;
            cx.notify();
        }
    }

    fn hear_live(&mut self, news: Vec<LiveNews>, cx: &mut Context<Self>) {
        if self.projects[self.active_project].entry.built_execution {
            let archive = &mut self.archive;
            self.live.hear_built(news, |screen| {
                if let Some(index) = archive.cards.iter().position(|card| card.id() == screen) {
                    archive.restore_preview(index);
                }
            });
        } else {
            self.live.hear(news);
        }
        name_previews_in_time(cx, |viewer| Some(&viewer.live));
        cx.notify();
    }

    /// The map, its selection and its place stay as they are.
    fn draw_live(
        &mut self,
        picture: LivePicture<Archive>,
        now_ms: fn() -> f64,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawing {
        let screen = picture.screen.clone();
        // The app can lose a screen while its picture is on the way.
        if self.archive.has_lost(&screen) {
            return Drawing::Done;
        }
        if let Some(picture) = self.live.begin(picture, now_ms) {
            let taken = self.archive.take_anew(&screen, picture);
            if taken == Ok(true) {
                return Drawing::Unfinished;
            }
            self.live.end(&screen, taken.map(|_| ()), now_ms);
        }
        cx.notify();
        Drawing::Done
    }

    fn go_on_live(
        &mut self,
        screen: &str,
        now_ms: fn() -> f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawing {
        if !self.rest.rests() {
            return Drawing::Unfinished;
        }
        let surface = (&*window).into();
        let drawing = self
            .archive
            .go_on_with(screen, &self.env, &surface, a_while());
        if drawing == Drawing::Done {
            self.live.end(screen, Ok(()), now_ms);
            cx.notify();
        }
        drawing
    }

    fn await_live(&mut self, awaited: bool, cx: &mut Context<Self>) {
        if self.live_awaited != awaited {
            self.live_awaited = awaited;
            cx.notify();
        }
    }
}

/// Draws the window again when a card that shows no picture of the server has to say so. A frame
/// for each moment until then would only take time from the pictures.
pub fn name_previews_in_time<V: 'static>(
    cx: &mut Context<V>,
    screens: fn(&V) -> Option<&LiveScreens>,
) {
    cx.spawn(async move |view, cx| {
        let next = |view: &V| screens(view)?.next_words();
        let mut waited = false;
        while let Ok(Some(time)) = view.read_with(cx, |view, _| next(view)) {
            cx.background_executor().timer(time).await;
            waited = true;
        }
        if waited {
            let _ = view.update(cx, |_, cx| cx.notify());
        }
    })
    .detach();
}

impl Viewer {
    fn notice_on(&self, card: &Card) -> Option<LiveNotice> {
        let entry = &self.projects[self.active_project].entry;
        match &entry.cannot_follow {
            Some(reason) => Some(LiveNotice::cannot_follow(reason)),
            None => {
                let live = self.live.notice(card.id());
                match &card.frame {
                    Ok(frame) => LiveNotice::over(live, frame, entry.has_server()),
                    Err(_) => LiveNotice::without_picture(live),
                }
            }
        }
    }

    pub(super) fn live_notice(&self, card: &Card) -> Vec<String> {
        let Some(notice) = self.notice_on(card) else {
            return Vec::new();
        };
        let reason = notice.reason_on_card().iter().cloned();
        std::iter::once(notice.title().to_owned())
            .chain(reason)
            .collect()
    }

    /// The words for `card` while it is too narrow for its notice, and those for one that is too
    /// narrow for them.
    pub(super) fn short_notice(&self, card: &Card) -> Option<[&'static str; 2]> {
        let notice = self.notice_on(card)?;
        Some([notice.short_title()?, notice.shortest_title()?])
    }

    /// The title of the notice on `card`, and all lines of its reason.
    pub(super) fn live_reason(&self, card: &Card) -> Option<(&'static str, Vec<String>)> {
        let notice = self.notice_on(card)?;
        Some((notice.title(), notice.reason().to_vec()))
    }

    pub(super) fn can_try_again(&self, card: &Card) -> bool {
        self.live.can_try_again(card.id())
    }

    /// Where the sources have the page of `card`. Its picture can be older than they are.
    pub(super) fn source_of(&self, card: &Card) -> Option<String> {
        let live = self.live.place(card.id()).map(str::to_owned);
        live.or_else(|| card.source.clone())
    }

    /// What the page of `card` asked the running server for, beside its own files.
    pub(super) fn live_requests(&self, card: &Card) -> Vec<String> {
        self.live.requests(card.id())
    }

    /// Why a part of the picture may be off: the scripts of the page went by another size.
    pub(super) fn live_doubt(&self, card: &Card) -> Option<String> {
        let refuted = self.live.refuted_size(card.id())?;
        Some(format!("Unverified · {refuted}"))
    }

    pub(super) fn live_report(&self) -> Value {
        self.live.report(|screen| {
            let mut cards = self.archive.cards.iter();
            let card = cards.find(|card| card.id() == screen);
            let frame = card.and_then(|card| card.frame.as_ref().ok());
            frame.map_or_else(Vec::new, |frame| frame.undrawn())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RoutesNote;
    use serde_json::{Value, json};

    #[test]
    fn a_router_without_routes_keeps_the_probe_out_of_the_notice() {
        let reason = r#"executed router modules did not declare routes: probe {"result":{"captures":[]},"status":"ok"}"#;
        let note = RoutesNote::parse(&json!({"status":"failed","reason":reason})).expect("note");
        assert_eq!(
            note.text(),
            "Routes may be old. The router returned no routes."
        );
        assert_eq!(note, RoutesNote::Failed(reason.to_owned()));
    }

    #[test]
    fn a_note_about_the_routes_says_why_they_may_be_old() {
        let text = |note: Value| RoutesNote::parse(&note).map(|note| note.text());
        assert_eq!(text(Value::Null), None);
        assert_eq!(
            text(json!({"status":"unconfirmed","reason":"routes-from-the-saved-map"})).as_deref(),
            Some("Routes from the saved map")
        );
        assert_eq!(
            text(json!({"status":"failed","reason":"wall-timeout"})).as_deref(),
            Some("Routes may be old: the router failed (wall-timeout)")
        );
        assert_eq!(
            text(json!({"status":"limited","reason":"timeout-exceeded: 90s"})).as_deref(),
            Some(
                "Routes may be old: the router reached a limit (timeout-exceeded: 90s). dui tries \
                 again when a route file changes or you open the viewer again"
            )
        );
        let unread = json!({"status":"settings-unread","reason":"astro.config.ts: i18n"});
        assert_eq!(
            text(unread).as_deref(),
            Some("Not read, may change routes: astro.config.ts: i18n")
        );
        let long = format!("{}\nsecond line", "x".repeat(500));
        let long = text(json!({"status":"failed","reason":long})).expect("a text");
        assert!(long.contains(&"x".repeat(120)) && long.len() < 200);
        assert!(!long.contains("second"));
        let build = "route probe build failed: warn - no content\nBuild failed with 1 error:\n\n\
                     CssSyntaxError: app.css:9:1: no such class\n    at Input.error (input.js:135)";
        assert_eq!(
            text(json!({"status":"failed","reason":build})).as_deref(),
            Some(
                "Routes may be old: the router failed (CssSyntaxError: app.css:9:1: no such class)"
            )
        );
    }
}

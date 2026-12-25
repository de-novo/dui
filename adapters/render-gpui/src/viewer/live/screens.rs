//! What the server said last about each screen, and what a viewer says over its picture.

use super::{LiveCondition, LiveNews, LivePicture};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

/// How many lines of the server's reason are shown over a screen.
const REASON_LINES: usize = 8;

/// The screens that the server said something about.
#[derive(Default)]
pub struct LiveScreens(BTreeMap<String, LiveScreen>);

/// Which picture of a screen is shown, and whether it is what the server has now.
#[derive(Default)]
struct LiveScreen {
    /// What the server said last.
    said: LiveCondition,
    /// The server has a picture that is not drawn yet.
    awaited: bool,
    /// Where the sources have it.
    place: Option<String>,
    number: Option<u64>,
    times: Value,
    /// The clock that `times` was measured with.
    now_ms: Option<fn() -> f64>,
    /// The picture that is on the window, complete.
    painted: Cell<Option<OnWindow>>,
    /// The missing styles of the source card on the window, until its first live paint.
    source_styles: RefCell<Option<String>>,
    /// The picture that is being drawn.
    coming: Option<Coming>,
    /// Why the newest picture of the server is not the shown one, until another one comes.
    refused: Option<String>,
}

/// What a frame showed of a screen.
#[derive(Clone, Copy, Debug)]
pub enum Seen {
    /// It is out of view, or has no picture.
    Nothing,
    /// A picture from before it went out of view. The newest one is still to be drawn.
    Outdated,
    /// A part of the newest picture or a moved one, with an older one below.
    Part,
    /// The newest picture as it is on a resting map.
    Whole,
}

/// A picture that somebody sees.
#[derive(Clone, Copy)]
struct OnWindow {
    /// Nothing for one from before the screen went out of view.
    number: Option<u64>,
    /// When it was complete, in milliseconds since 1970.
    since: f64,
}

struct Coming {
    number: u64,
    times: Value,
    /// When its drawing began, in milliseconds since 1970.
    since: f64,
}

/// Why the picture over which it stands is not what the source says, with the server's reason.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveNotice {
    /// A change is on its way.
    Loading,
    /// The page of the screen is not open yet, so a saved file does not show.
    Opening(Vec<String>),
    /// The page took in a change and is not at rest yet.
    Computing,
    /// Nobody knows whether a saved file changes the picture.
    Silent(Vec<String>),
    /// The last change does not show.
    Old(Vec<String>),
    /// The server never showed this screen.
    NotShown(Vec<String>),
    /// Nothing runs the app, and something of it is newer than the picture.
    Unbuilt(Vec<String>),
    /// The styles of the app come from a build, and there is none.
    Unstyled(Vec<String>),
}

impl LiveNotice {
    /// A few words, the ones that matter first: a small card has room for about 28 letters.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Loading => "Old, loading the change",
            Self::Opening(_) => "Still opening",
            Self::Computing => "Still computing, maybe old",
            Self::Silent(_) => "Maybe old: server silent",
            Self::Old(_) => "Old: last change not shown",
            Self::NotShown(_) => "Not shown by the server",
            Self::Unbuilt(_) => "Maybe old: source is newer",
            Self::Unstyled(_) => "No styles: app is not built",
        }
    }

    pub fn reason(&self) -> &[String] {
        match self {
            Self::Loading | Self::Computing => &[],
            Self::Opening(reason)
            | Self::Silent(reason)
            | Self::Old(reason)
            | Self::NotShown(reason)
            | Self::Unbuilt(reason)
            | Self::Unstyled(reason) => reason,
        }
    }
}

impl LiveScreens {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The screen `name` is gone, and nothing that was said about it is true.
    pub fn forget(&mut self, name: &str) {
        self.0.remove(name);
    }

    /// Takes in what the server said, before the pictures that go with it are there.
    pub fn hear(&mut self, news: Vec<LiveNews>) {
        for news in news {
            let live = self.0.entry(news.screen).or_default();
            live.said = news.condition;
            live.awaited = news.awaited;
            live.place = news.place;
        }
    }

    /// Takes a picture in, which goes to `draw`; one that cannot be read or drawn leaves the
    /// old picture and is the reason why, also when the server names it again.
    pub fn take<P>(
        &mut self,
        new: LivePicture<P>,
        now_ms: fn() -> f64,
        draw: impl FnOnce(&str, P) -> Result<(), String>,
    ) {
        let screen = new.screen.clone();
        if let Some(picture) = self.begin(new, now_ms) {
            self.end(&screen, draw(&screen, picture), now_ms);
        }
    }

    /// Takes a picture in that is drawn from now on, until [`Self::end`]. None for one that
    /// could not be read.
    pub fn begin<P>(&mut self, new: LivePicture<P>, now_ms: fn() -> f64) -> Option<P> {
        let live = self.0.entry(new.screen).or_default();
        live.coming = None;
        match new.picture {
            Ok(picture) => {
                live.coming = Some(Coming {
                    number: new.number,
                    times: new.times,
                    since: now_ms(),
                });
                Some(picture)
            }
            Err(reason) => {
                live.awaited = false;
                live.refused = Some(reason);
                None
            }
        }
    }

    /// The picture that is being drawn of `screen` is there, or could not be drawn.
    pub fn end(&mut self, screen: &str, drawn: Result<(), String>, now_ms: fn() -> f64) {
        let Some(live) = self.0.get_mut(screen) else {
            return;
        };
        let Some(coming) = live.coming.take() else {
            return;
        };
        live.awaited = false;
        live.refused = drawn.err();
        if live.refused.is_none() {
            live.number = Some(coming.number);
            live.times = coming.times;
            live.times["layoutMs"] = json!(now_ms() - coming.since);
            live.now_ms = Some(now_ms);
        }
    }

    /// Notes what a frame showed of `screen`.
    pub fn painted(&self, screen: &str, seen: Seen) {
        if let Some(live) = self.0.get(screen) {
            live.note_painted(seen);
        }
    }

    /// What to say over the picture of `screen`, when it is not what the source says.
    pub fn notice(&self, screen: &str) -> Option<LiveNotice> {
        self.0.get(screen)?.notice()
    }

    /// Where the sources have `screen`, when the server said it.
    pub fn place(&self, screen: &str) -> Option<&str> {
        self.0.get(screen)?.place.as_deref()
    }

    /// The number of the picture of `screen` and whether it is what the server has, unless a
    /// change is on its way.
    pub fn settled(&self, screen: &str) -> Option<(u64, bool)> {
        let live = self.0.get(screen)?;
        let current = match live.condition() {
            LiveCondition::Loading | LiveCondition::Opening(_) | LiveCondition::Computing => {
                return None;
            }
            LiveCondition::Current | LiveCondition::Silent(_) => true,
            LiveCondition::Failed(_) | LiveCondition::Unbuilt(_) | LiveCondition::Unstyled(_) => {
                false
            }
        };
        live.number.map(|number| (number, current))
    }

    /// The addresses that the page of `screen` asked the running server for while it applied an
    /// update. The answers are real ones, not declared states.
    pub fn requests(&self, screen: &str) -> Vec<String> {
        let asked = self
            .0
            .get(screen)
            .and_then(|live| live.times["asked"].as_array());
        let asked = asked.into_iter().flatten();
        asked
            .filter_map(|url| url.as_str().map(str::to_owned))
            .collect()
    }

    /// The first size that the page of `screen` was told and that its layout does not confirm.
    pub fn refuted_size(&self, screen: &str) -> Option<&str> {
        self.0.get(screen)?.times["layoutRefutes"].as_str()
    }

    pub fn report(&self) -> Value {
        let reports = self.0.iter().map(|(screen, live)| live.report(screen));
        reports.collect()
    }
}

impl LiveScreen {
    /// The condition of the shown picture.
    fn condition(&self) -> LiveCondition {
        match &self.said {
            LiveCondition::Current
            | LiveCondition::Opening(_)
            | LiveCondition::Computing
            | LiveCondition::Silent(_)
                if self.awaited =>
            {
                LiveCondition::Loading
            }
            LiveCondition::Current
            | LiveCondition::Opening(_)
            | LiveCondition::Computing
            | LiveCondition::Silent(_) => {
                let refused = self.refused.clone().map(LiveCondition::Failed);
                refused.unwrap_or_else(|| self.said.clone())
            }
            LiveCondition::Loading
            | LiveCondition::Failed(_)
            | LiveCondition::Unbuilt(_)
            | LiveCondition::Unstyled(_) => self.said.clone(),
        }
    }

    /// Whether an older picture stands in for one that is not completely painted yet.
    fn shows_older(&self) -> bool {
        let painted = self.painted.get();
        painted.is_some_and(|painted| painted.number != self.number)
    }

    /// Another picture than the newest one, or a moved one, leaves what was complete before.
    fn note_painted(&self, seen: Seen) {
        if self.number.is_none()
            && let LiveCondition::Unstyled(reason) = &self.said
        {
            let mut styles = self.source_styles.borrow_mut();
            if styles.as_ref() != Some(reason) {
                *styles = Some(reason.clone());
            }
        }
        let before = self.painted.get();
        let number = match seen {
            Seen::Nothing => return self.painted.set(None),
            Seen::Part => return,
            Seen::Outdated => None,
            Seen::Whole => {
                if self.number.is_some() {
                    self.source_styles.take();
                }
                self.number
            }
        };
        if let Some(now_ms) = self.now_ms
            && before.is_none_or(|before| before.number != number)
        {
            let since = now_ms();
            self.painted.set(Some(OnWindow { number, since }));
        }
    }

    /// Discovery, download and layout can all finish before the old picture leaves the map.
    fn shown_condition(&self) -> LiveCondition {
        let condition = self.condition();
        if matches!(condition, LiveCondition::Loading | LiveCondition::Current)
            && let Some(reason) = self.source_styles.borrow().as_ref()
        {
            return LiveCondition::Unstyled(reason.clone());
        }
        condition
    }

    fn report(&self, screen: &str) -> Value {
        let condition = self.shown_condition();
        let reason = match &condition {
            LiveCondition::Failed(reason)
            | LiveCondition::Opening(reason)
            | LiveCondition::Silent(reason)
            | LiveCondition::Unbuilt(reason)
            | LiveCondition::Unstyled(reason) => Some(reason),
            LiveCondition::Loading | LiveCondition::Computing | LiveCondition::Current => None,
        };
        let mut report = json!({
            "screen": screen,
            "condition": condition.name(),
            "reason": reason,
            "number": self.number,
            "times": self.times,
        });
        if let Some(OnWindow {
            number: Some(number),
            since,
        }) = self.painted.get()
        {
            report["painted"] = json!(number);
            report["paintedAtMs"] = json!(since);
        }
        report
    }

    fn notice(&self) -> Option<LiveNotice> {
        // While the first picture of the server is on its way, the archived one stands there.
        let any = self.number.is_some() || self.awaited;
        match self.shown_condition() {
            LiveCondition::Current => self.shows_older().then_some(LiveNotice::Loading),
            LiveCondition::Loading => self.number.map(|_| LiveNotice::Loading),
            LiveCondition::Opening(reason) => Some(LiveNotice::Opening(lines(&reason))),
            LiveCondition::Computing => Some(LiveNotice::Computing),
            LiveCondition::Silent(reason) => Some(LiveNotice::Silent(lines(&reason))),
            LiveCondition::Failed(reason) if any => Some(LiveNotice::Old(lines(&reason))),
            LiveCondition::Failed(reason) => Some(LiveNotice::NotShown(lines(&reason))),
            LiveCondition::Unbuilt(reason) => Some(LiveNotice::Unbuilt(lines(&reason))),
            LiveCondition::Unstyled(reason) => Some(LiveNotice::Unstyled(lines(&reason))),
        }
    }
}

/// The first lines of a reason that say something.
fn lines(reason: &str) -> Vec<String> {
    let words = |line: &&str| line.chars().any(char::is_alphanumeric);
    let lines = reason.lines().map(str::trim).filter(words);
    lines.take(REASON_LINES).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_card_has_room_for_the_title_of_every_notice() {
        let notices = [
            LiveNotice::Loading,
            LiveNotice::Opening(Vec::new()),
            LiveNotice::Computing,
            LiveNotice::Silent(Vec::new()),
            LiveNotice::Old(Vec::new()),
            LiveNotice::NotShown(Vec::new()),
            LiveNotice::Unbuilt(Vec::new()),
            LiveNotice::Unstyled(Vec::new()),
        ];
        for title in notices.map(|notice| notice.title()) {
            assert!(title.len() <= 28, "{title}");
        }
    }

    #[test]
    fn a_picture_that_is_not_what_the_source_says_is_labelled_old() {
        let picture = |said: LiveCondition, number: Option<u64>| LiveScreen {
            said,
            number,
            ..LiveScreen::default()
        };
        let failed = LiveCondition::Failed("a.tsx:3:7\n  ---\nmissing bracket".to_owned());
        let reason = ["a.tsx:3:7", "missing bracket"].map(str::to_owned).to_vec();
        assert_eq!(
            picture(failed.clone(), Some(4)).notice(),
            Some(LiveNotice::Old(reason.clone()))
        );
        assert_eq!(
            picture(failed, None).notice(),
            Some(LiveNotice::NotShown(reason))
        );
        assert_eq!(
            picture(LiveCondition::Loading, Some(4)).notice(),
            Some(LiveNotice::Loading)
        );
        let saved = || "a.css was saved".to_owned();
        let opening = picture(LiveCondition::Opening(saved()), Some(4)).notice();
        assert_eq!(opening, Some(LiveNotice::Opening(vec![saved()])));
        let title = opening.map(|notice| notice.title());
        assert_eq!(title, Some("Still opening"));
        let computing = picture(LiveCondition::Computing, Some(4));
        assert_eq!(computing.notice(), Some(LiveNotice::Computing));
        let silent = LiveCondition::Silent(saved());
        assert_eq!(
            picture(silent, Some(4)).notice(),
            Some(LiveNotice::Silent(vec!["a.css was saved".to_owned()]))
        );
        let unbuilt = LiveCondition::Unbuilt("a.css was saved after the last build".to_owned());
        assert_eq!(
            picture(unbuilt, None).notice(),
            Some(LiveNotice::Unbuilt(vec![
                "a.css was saved after the last build".to_owned()
            ]))
        );
        let unstyled = LiveCondition::Unstyled("a.css needs a build".to_owned());
        assert_eq!(
            picture(unstyled, None).notice(),
            Some(LiveNotice::Unstyled(vec!["a.css needs a build".to_owned()]))
        );
        assert_eq!(picture(LiveCondition::Loading, None).notice(), None);
        assert_eq!(picture(LiveCondition::Current, Some(4)).notice(), None);
    }

    #[test]
    fn a_missing_build_keeps_its_full_reason_until_the_server_picture_arrives() {
        let mut screens = LiveScreens::default();
        let reason = "node_modules/styles/index.css needs a build. Start the app's server.";
        let news = |condition| LiveNews {
            screen: "home".to_owned(),
            condition,
            awaited: false,
            place: None,
        };
        screens.hear(vec![news(LiveCondition::Unstyled(reason.to_owned()))]);
        let unstyled = |screens: &LiveScreens| {
            assert_eq!(
                screens.notice("home"),
                Some(LiveNotice::Unstyled(vec![reason.to_owned()]))
            );
            let report = screens.report();
            assert_eq!(report[0]["condition"], "unstyled");
            assert_eq!(report[0]["reason"], reason);
            assert!(report[0]["painted"].is_null());
        };
        screens.painted("home", Seen::Whole);
        unstyled(&screens);
        screens.hear(vec![news(LiveCondition::Loading)]);
        screens.painted("home", Seen::Whole);
        unstyled(&screens);
        screens.hear(vec![LiveNews {
            awaited: true,
            ..news(LiveCondition::Current)
        }]);
        let picture = LivePicture {
            screen: "home".to_owned(),
            number: 7,
            times: json!({}),
            picture: Ok(()),
        };
        screens.begin(picture, || 1.);
        unstyled(&screens);
        screens.end("home", Ok(()), || 2.);
        for seen in [Seen::Nothing, Seen::Outdated, Seen::Part] {
            screens.painted("home", seen);
            unstyled(&screens);
        }
        screens.painted("home", Seen::Whole);
        assert!(screens.notice("home").is_none());
        let report = screens.report();
        assert_eq!(report[0]["condition"], "current");
        assert_eq!(report[0]["painted"], 7);
        assert!(report[0]["reason"].is_null());
        screens.painted("home", Seen::Nothing);
        assert!(screens.notice("home").is_none());
    }

    #[test]
    fn a_picture_that_cannot_be_read_or_drawn_leaves_the_old_one_and_says_why() {
        let mut screens = LiveScreens::default();
        let current = LiveCondition::Current;
        let mut hear = |condition: &LiveCondition,
                        read: Option<(u64, Result<(), String>)>,
                        drawn: Result<(), String>| {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition: condition.clone(),
                awaited: read.is_some(),
                place: None,
            }]);
            if let Some((number, picture)) = read {
                let picture = LivePicture {
                    screen: "home".to_owned(),
                    number,
                    picture,
                    times: json!({"asked": ["/hot"], "layoutRefutes": "x"}),
                };
                screens.take(picture, || 0.0, |_, ()| drawn);
            }
            screens.report()[0].clone()
        };
        let old = |reason: &str| (json!("failed"), json!(1), json!(reason));
        let said = |report: Value| {
            let of = |key: &str| report[key].clone();
            (of("condition"), of("number"), of("reason"))
        };
        assert_eq!(hear(&current, Some((1, Ok(()))), Ok(()))["number"], 1);
        let undrawn = hear(&current, Some((2, Ok(()))), Err("no root".to_owned()));
        assert_eq!(said(undrawn), old("no root"));
        // The server names the same picture again, also when it is silent about a later save.
        assert_eq!(said(hear(&current, None, Ok(()))), old("no root"));
        let silent = LiveCondition::Silent("a.css was saved".to_owned());
        assert_eq!(said(hear(&silent, None, Ok(()))), old("no root"));
        let unread = hear(
            &current,
            Some((3, Err("too many styles".to_owned()))),
            Ok(()),
        );
        assert_eq!(said(unread), old("too many styles"));
        assert_eq!(
            hear(&current, Some((4, Ok(()))), Ok(()))["condition"],
            "current"
        );
        assert_eq!(screens.settled("home"), Some((4, true)));
        assert_eq!(screens.requests("home"), ["/hot"]);
        assert!(screens.requests("other").is_empty());
        assert_eq!(screens.refuted_size("home"), Some("x"));
        assert!(screens.notice("home").is_none() && screens.notice("other").is_none());
    }

    #[test]
    fn a_picture_that_is_being_drawn_is_not_the_shown_one_yet() {
        let mut screens = LiveScreens::default();
        let begin = |screens: &mut LiveScreens, number| {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition: LiveCondition::Current,
                awaited: true,
                place: None,
            }]);
            let picture = LivePicture {
                screen: "home".to_owned(),
                number,
                picture: Ok(()),
                times: json!({}),
            };
            screens.begin(picture, || 0.0)
        };
        let shown = |screens: &LiveScreens| (screens.notice("home"), screens.settled("home"));
        assert_eq!(begin(&mut screens, 1), Some(()));
        assert_eq!(shown(&screens), (None, None));
        screens.end("home", Ok(()), || 0.0);
        assert_eq!(shown(&screens), (None, Some((1, true))));
        begin(&mut screens, 2);
        assert_eq!(shown(&screens), (Some(LiveNotice::Loading), None));
        // A newer one comes before it is drawn.
        begin(&mut screens, 3);
        screens.end("home", Ok(()), || 0.0);
        assert_eq!(shown(&screens), (None, Some((3, true))));
        // Nothing is being drawn now.
        screens.end("home", Err("late".to_owned()), || 0.0);
        assert_eq!(shown(&screens), (None, Some((3, true))));
    }

    #[test]
    fn the_newest_place_of_a_screen_is_the_shown_one() {
        let mut screens = LiveScreens::default();
        assert_eq!(screens.place("home"), None);
        for place in ["src/home.tsx:3:1", "src/home.tsx", "src/home.tsx:5:1"] {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition: LiveCondition::Current,
                awaited: false,
                place: Some(place.to_owned()),
            }]);
            assert_eq!(screens.place("home"), Some(place));
        }
    }

    #[test]
    fn a_picture_is_painted_from_when_it_is_complete_until_it_leaves_the_window() {
        let mut screens = LiveScreens::default();
        let draw = |screens: &mut LiveScreens, number, now_ms| {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition: LiveCondition::Current,
                awaited: true,
                place: None,
            }]);
            let picture = LivePicture {
                screen: "home".to_owned(),
                number,
                picture: Ok(()),
                times: json!({}),
            };
            screens.take(picture, now_ms, |_, ()| Ok(()));
        };
        let frame = |screens: &LiveScreens, seen: Seen| {
            screens.painted("home", seen);
            let report = &screens.report()[0];
            (report["painted"].as_u64(), report["paintedAtMs"].as_f64())
        };
        draw(&mut screens, 1, || 10.0);
        assert_eq!(frame(&screens, Seen::Nothing), (None, None));
        assert_eq!(frame(&screens, Seen::Part), (None, None));
        assert_eq!(frame(&screens, Seen::Whole), (Some(1), Some(10.0)));
        // The next one is laid out, and the map moves: the one before is still what shows.
        draw(&mut screens, 2, || 20.0);
        assert_eq!(frame(&screens, Seen::Part), (Some(1), Some(10.0)));
        assert_eq!(screens.notice("home"), Some(LiveNotice::Loading));
        assert_eq!(frame(&screens, Seen::Whole), (Some(2), Some(20.0)));
        assert_eq!(screens.notice("home"), None);
        assert_eq!(frame(&screens, Seen::Part), (Some(2), Some(20.0)));
        assert_eq!(screens.notice("home"), None, "the map moves");
        // Another frame of the same picture is not a new one.
        screens.0.get_mut("home").expect("the screen").now_ms = Some(|| 30.0);
        assert_eq!(frame(&screens, Seen::Whole), (Some(2), Some(20.0)));
        assert_eq!(frame(&screens, Seen::Nothing), (None, None));
        assert_eq!(frame(&screens, Seen::Whole), (Some(2), Some(30.0)));
        // One that came while nobody looked is not what shows at first.
        draw(&mut screens, 3, || 40.0);
        assert_eq!(frame(&screens, Seen::Nothing), (None, None));
        assert_eq!(screens.notice("home"), None);
        for seen in [Seen::Outdated, Seen::Part] {
            assert_eq!(frame(&screens, seen), (None, None));
            assert_eq!(screens.notice("home"), Some(LiveNotice::Loading));
        }
        assert_eq!(frame(&screens, Seen::Whole), (Some(3), Some(40.0)));
        assert_eq!(screens.notice("home"), None);
    }

    #[test]
    fn what_the_server_said_stands_before_its_picture_is_drawn() {
        let mut screens = LiveScreens::default();
        let mut hear = |condition: LiveCondition, awaited: bool| {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition,
                awaited,
                place: None,
            }]);
            (screens.notice("home"), screens.settled("home"))
        };
        let failed = || LiveCondition::Failed("missing bracket".to_owned());
        let old = Some(LiveNotice::Old(vec!["missing bracket".to_owned()]));
        // The archived picture stands there until the first one of the server is drawn.
        assert_eq!(hear(LiveCondition::Current, true), (None, None));
        assert_eq!(hear(failed(), true), (old.clone(), None));
        let live = screens.0.get_mut("home").expect("the screen");
        (live.number, live.awaited) = (Some(1), false);
        let mut hear = |condition: LiveCondition, awaited: bool| {
            screens.hear(vec![LiveNews {
                screen: "home".to_owned(),
                condition,
                awaited,
                place: None,
            }]);
            (screens.notice("home"), screens.settled("home"))
        };
        assert_eq!(hear(LiveCondition::Current, false), (None, Some((1, true))));
        let loading = (Some(LiveNotice::Loading), None);
        assert_eq!(hear(LiveCondition::Current, true), loading);
        assert_eq!(hear(failed(), false), (old, Some((1, false))));
    }
}

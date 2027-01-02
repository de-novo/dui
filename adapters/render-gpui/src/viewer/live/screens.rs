//! What the server said last about each screen, and what a viewer says over its picture.

use super::{LiveCondition, LiveNews, LivePicture};
use crate::Card;
use serde_json::{Value, json};
use std::{cell::Cell, collections::BTreeMap, time::Duration};
use web_time::Instant;

/// How many lines of a reason are shown over a screen.
const REASON_LINES: usize = 8;

/// How long a card may show something else than a picture of the server before it says so. One
/// that is drawn at once would only flash its words.
const WORDLESS: Duration = Duration::from_millis(250);

/// The screens that the server said something about.
#[derive(Default)]
pub struct LiveScreens(BTreeMap<String, LiveScreen>);

/// Which picture of a screen is shown, and whether it is what the server has now.
#[derive(Default)]
struct LiveScreen {
    /// The producer is the saved build, so a failure leaves the saved preview.
    built: bool,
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
    /// Last completed number and its sequence, even while this screen is out of view.
    /// A jump between reports reveals an intervening picture without retaining frames.
    last_complete: Cell<Option<(u64, u64)>>,
    /// Since when the card shows no picture of the server.
    bare: Cell<Option<Instant>>,
    /// The card shows only its canvas: nothing of it is drawn yet.
    blank: Cell<bool>,
    /// The picture that is being drawn.
    coming: Option<Coming>,
    /// Why the newest picture of the server is not the shown one, until another one comes.
    refused: Option<String>,
}

/// A picture that somebody sees.
#[derive(Clone, Copy)]
struct OnWindow {
    number: u64,
    /// When it was complete, in milliseconds since 1970.
    since: f64,
    /// What it is, when it is not final.
    not_final: Option<StandIn>,
}

struct Coming {
    number: u64,
    times: Value,
    /// When its drawing began, in milliseconds since 1970.
    since: f64,
}

/// What stands on the card of a page that used up its processor time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    SavedPreview,
    /// An earlier picture of the server.
    Old,
    /// The page as it was before its scripts knew all sizes.
    Unfinished,
    /// The whole page, whose scripts were told other sizes than those of its layout.
    Unsettled,
}

impl StandIn {
    /// What the server says about a picture that is not final. None for any other one.
    fn not_final(times: &Value) -> Option<Self> {
        let is_whole = times["layoutAgrees"] == false;
        (times["partial"] == true).then_some(if is_whole {
            Self::Unsettled
        } else {
            Self::Unfinished
        })
    }
}

/// Why the picture over which it stands is not what the source says, with the server's reason.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveNotice {
    /// A change is on its way.
    Loading,
    /// The first picture of the page: the sizes that its scripts wait for are still worked out.
    Measuring,
    /// The same picture, and why no final one came.
    Partial(Vec<String>),
    /// The whole page, but its sizes did not agree in any run, and the reason.
    Unsettled(Vec<String>),
    /// The picture is what the page has now, without what these lines name.
    Incomplete(Vec<String>),
    /// The page of the screen is not open yet, so a saved file does not show.
    Opening(Vec<String>),
    /// The page took in a change and is not at rest yet.
    Computing,
    /// Nobody knows whether a saved file changes the picture.
    Silent(Vec<String>),
    /// The last change does not show.
    Old(Vec<String>),
    /// The page used up its processor time. It can be opened again.
    TimeLimit {
        seconds: u64,
        picture: StandIn,
        reason: Vec<String>,
    },
    /// The saved preview stands there: no picture of the server is drawn yet, or the local
    /// execution is unavailable for this reason.
    Preview(Vec<String>),
    /// There is no picture of what the server has for this screen.
    NotShown(Vec<String>),
    /// Nothing runs the app, and something of it is newer than the picture.
    Unbuilt(Vec<String>),
    /// Nothing gave the page yet, and what it waits for.
    NoSource(Vec<String>),
}

impl LiveNotice {
    /// For a run that no server is followed for, whose screens show the archive.
    pub fn cannot_follow(reason: &str) -> Self {
        Self::NotShown(lines(reason))
    }

    /// What stands on the card comes first, because a small one has no room for all of it. dui
    /// cannot tell a slow computer from a script without an end.
    fn time_limit(seconds: u64, picture: StandIn) -> Self {
        let stands_there = match picture {
            StandIn::SavedPreview => "Saved preview, not the running page.",
            StandIn::Old => "Old picture, from an earlier run.",
            StandIn::Unfinished => "Not final: a part is missing.",
            StandIn::Unsettled => "Not final: sizes disagree.",
        };
        let used = format!("The page used the full {seconds} s of processor time.");
        let slow = "This computer may be too slow right now,".to_owned();
        let endless = "or a script of the page does not end.".to_owned();
        Self::TimeLimit {
            seconds,
            picture,
            reason: vec![stands_there.to_owned(), used, slow, endless],
        }
    }

    /// For a screen without a component. Its picture shows nothing.
    pub fn no_component(card: &Card) -> Option<Self> {
        let reason = card.no_component.as_deref()?;
        Some(Self::NotShown(lines(reason)))
    }

    /// What to say over `card`, about which the server says `live`. A picture without the content
    /// of an element never stands there as if it were the whole page. A page that waits for a
    /// build or a server has no picture that a saved file could make old.
    pub fn over(live: Option<Self>, card: &Card, has_server: bool) -> Option<Self> {
        let needs = card.needs_source.as_deref().filter(|_| !has_server);
        if let Some(reason) = needs {
            return Some(Self::NoSource(lines(reason)));
        }
        Self::with_undrawn(live.or_else(|| Self::no_component(card)), &card.undrawn())
    }

    /// What to say over a card without any picture, about which the server says `live`. The card
    /// itself says that it waits, and no preview stands there.
    pub fn without_picture(live: Option<Self>) -> Option<Self> {
        live.filter(|said| !matches!(said, Self::Preview(reason) if reason.is_empty()))
    }

    /// The least that a card says, when it is too narrow for its short title as well.
    pub fn shortest_title(&self) -> Option<&'static str> {
        match self {
            Self::Preview(_) => Some("Preview"),
            Self::Loading
            | Self::Measuring
            | Self::Partial(_)
            | Self::Unsettled(_)
            | Self::Incomplete(_)
            | Self::Opening(_)
            | Self::Computing
            | Self::Silent(_)
            | Self::Old(_)
            | Self::NotShown(_)
            | Self::TimeLimit { .. }
            | Self::Unbuilt(_)
            | Self::NoSource(_) => self.short_title(),
        }
    }

    fn with_undrawn(said: Option<Self>, undrawn: &[String]) -> Option<Self> {
        if undrawn.is_empty() {
            return said;
        }
        let Some(mut said) = said else {
            return Some(Self::Incomplete(undrawn.to_vec()));
        };
        match &mut said {
            // Another picture comes.
            Self::Loading | Self::Measuring | Self::Computing => {}
            Self::Partial(reason)
            | Self::Unsettled(reason)
            | Self::Incomplete(reason)
            | Self::Opening(reason)
            | Self::Silent(reason)
            | Self::Old(reason)
            | Self::Preview(reason)
            | Self::NotShown(reason)
            | Self::TimeLimit { reason, .. }
            | Self::Unbuilt(reason)
            | Self::NoSource(reason) => reason.extend_from_slice(undrawn),
        }
        Some(said)
    }

    /// A few words, the ones that matter first: a small card has room for about 28 letters.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Loading => "Old, loading the change",
            Self::Measuring => "Not final, still measuring",
            Self::Partial(_) => "Not final: a part is missing",
            Self::Unsettled(_) => "Not final: sizes disagree",
            Self::Incomplete(_) => "Incomplete: not all is drawn",
            Self::Opening(_) => "Still opening",
            Self::Computing => "Still computing, maybe old",
            Self::Silent(_) => "Maybe old: server silent",
            Self::Old(_) => "Old: last change not shown",
            Self::TimeLimit { .. } => "Over time limit: try again",
            Self::Preview(_) => "Saved preview",
            Self::NotShown(_) => "Current page not drawn",
            Self::Unbuilt(_) => "Maybe old: source is newer",
            Self::NoSource(_) => "No build and no server",
        }
    }

    /// What a card says that is too narrow for the title. A picture that is not final or not
    /// complete never stands there without a word, and neither does a saved preview.
    pub fn short_title(&self) -> Option<&'static str> {
        match self {
            Self::Measuring
            | Self::Partial(_)
            | Self::Unsettled(_)
            | Self::TimeLimit {
                picture: StandIn::Unfinished | StandIn::Unsettled,
                ..
            } => Some("Not final"),
            Self::Incomplete(_) => Some("Incomplete"),
            Self::NoSource(_) => Some("No server"),
            Self::Preview(_) => Some(self.title()),
            Self::Loading
            | Self::Opening(_)
            | Self::Computing
            | Self::Silent(_)
            | Self::Old(_)
            | Self::NotShown(_)
            | Self::TimeLimit { .. }
            | Self::Unbuilt(_) => None,
        }
    }

    /// The part of the reason that a card has room for.
    pub fn reason_on_card(&self) -> &[String] {
        let reason = self.reason();
        &reason[..reason.len().min(REASON_LINES)]
    }

    /// The whole reason, for the place where it can be read.
    pub fn reason(&self) -> &[String] {
        match self {
            Self::Loading | Self::Measuring | Self::Computing => &[],
            Self::Partial(reason)
            | Self::Unsettled(reason)
            | Self::Incomplete(reason)
            | Self::Opening(reason)
            | Self::Silent(reason)
            | Self::Old(reason)
            | Self::TimeLimit { reason, .. }
            | Self::Preview(reason)
            | Self::NotShown(reason)
            | Self::Unbuilt(reason)
            | Self::NoSource(reason) => reason,
        }
    }
}

impl LiveScreens {
    pub(in crate::viewer) fn forget(&mut self, screen: &str) {
        self.0.remove(screen);
    }

    /// A saved build loses its picture as soon as its inputs no longer match.
    /// A running development server can instead keep its last good frame.
    pub fn hear_built(&mut self, news: Vec<LiveNews>, mut restore: impl FnMut(&str)) {
        for update in news {
            if matches!(
                update.condition,
                LiveCondition::Loading
                    | LiveCondition::Failed(_)
                    | LiveCondition::Refused(_)
                    | LiveCondition::Unbuilt(_)
            ) && let Some(before) = self.0.remove(&update.screen)
            {
                restore(&update.screen);
                // The same news again does not take the words from the card.
                let live = self.0.entry(update.screen.clone()).or_default();
                live.bare = before.bare;
            }
            self.record(update, true);
        }
    }

    /// A failed local execution leaves the saved preview on screen.
    pub fn preview_only(&self, screen: &str) -> bool {
        self.0.get(screen).is_some_and(|live| {
            live.number.is_none()
                && matches!(
                    live.condition(),
                    LiveCondition::Failed(_)
                        | LiveCondition::Refused(_)
                        | LiveCondition::Unbuilt(_)
                )
        })
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Takes in what the server said, before the pictures that go with it are there.
    pub fn hear(&mut self, news: Vec<LiveNews>) {
        for news in news {
            self.record(news, false);
        }
    }

    fn record(&mut self, news: LiveNews, built: bool) {
        let live = self.0.entry(news.screen).or_default();
        live.built = built;
        live.said = news.condition;
        live.awaited = news.awaited;
        live.place = news.place;
        if live.last_complete.get().is_none() {
            live.is_bare();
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

    /// Notes what a frame showed of `screen`: whether it was its newest picture as it is on a
    /// resting map; none when it showed no picture.
    pub fn painted(&self, screen: &str, complete: Option<bool>) {
        if let Some(live) = self.0.get(screen) {
            live.note_painted(complete);
        }
    }

    /// Notes that a frame showed only the canvas of `screen`.
    pub fn stands_blank(&self, screen: &str) {
        if let Some(live) = self.0.get(screen) {
            live.painted.set(None);
            live.blank.set(true);
            live.is_bare();
        }
    }

    /// Whether the card of `screen` has been blank for so long that it says what it waits for.
    pub fn waits_to_be_drawn(&self, screen: &str) -> bool {
        let live = self.0.get(screen);
        live.is_some_and(|live| live.waits_to_be_drawn(Instant::now()))
    }

    /// In what time a card says that it shows no picture of the server, if none is drawn before.
    pub fn next_words(&self) -> Option<Duration> {
        let now = Instant::now();
        let waits = self.0.values().filter_map(|live| live.words_in(now));
        waits.min()
    }

    /// What to say over the picture of `screen`, when it is not what the source says.
    pub fn notice(&self, screen: &str) -> Option<LiveNotice> {
        self.0.get(screen)?.notice(Instant::now())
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
            LiveCondition::Current | LiveCondition::Incomplete(_) | LiveCondition::Silent(_) => {
                true
            }
            LiveCondition::Failed(_)
            | LiveCondition::Refused(_)
            | LiveCondition::TimeLimit { .. }
            | LiveCondition::Unbuilt(_) => false,
        };
        live.number.map(|number| (number, current))
    }

    /// Whether the page of `screen` can do better at another time although nothing was saved.
    pub fn can_try_again(&self, screen: &str) -> bool {
        let live = self.0.get(screen);
        live.is_some_and(|live| {
            matches!(
                live.said,
                LiveCondition::Refused(_) | LiveCondition::TimeLimit { .. }
            )
        })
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

    /// What is known about each screen. `undrawn` says what is missing in its picture, which only
    /// the one who draws it knows.
    pub fn report(&self, undrawn: impl Fn(&str) -> Vec<String>) -> Value {
        let screens = self.0.iter();
        let reports = screens.map(|(screen, live)| live.report(screen, &undrawn(screen)));
        reports.collect()
    }
}

impl LiveScreen {
    /// The condition of the shown picture.
    fn condition(&self) -> LiveCondition {
        match &self.said {
            LiveCondition::Current
            | LiveCondition::Incomplete(_)
            | LiveCondition::Opening(_)
            | LiveCondition::Computing
            | LiveCondition::Silent(_)
                if self.awaited =>
            {
                LiveCondition::Loading
            }
            LiveCondition::Current
            | LiveCondition::Incomplete(_)
            | LiveCondition::Opening(_)
            | LiveCondition::Computing
            | LiveCondition::Silent(_) => {
                let refused = self.refused.clone().map(LiveCondition::Failed);
                refused.unwrap_or_else(|| self.said.clone())
            }
            LiveCondition::Loading
            | LiveCondition::Failed(_)
            | LiveCondition::Refused(_)
            | LiveCondition::TimeLimit { .. }
            | LiveCondition::Unbuilt(_) => self.said.clone(),
        }
    }

    /// Whether an older picture stands in for one that is not completely painted yet.
    fn shows_older(&self) -> bool {
        let painted = self.painted.get();
        painted.is_some_and(|painted| Some(painted.number) != self.number)
    }

    /// What the picture that stands there is, when it is not final.
    fn shows_not_final(&self) -> Option<StandIn> {
        let newest = || self.number.and_then(|_| StandIn::not_final(&self.times));
        (self.painted.get()).map_or_else(newest, |painted| painted.not_final)
    }

    /// Notes that the card shows no picture of the server, if it did not do so before.
    fn is_bare(&self) {
        self.bare
            .set(self.bare.get().or_else(|| Some(Instant::now())));
    }

    /// Whether the card has shown no picture of the server for longer than it may keep silent.
    fn is_long_bare(&self, now: Instant) -> bool {
        let bare = self.bare.get();
        bare.is_some_and(|since| now.saturating_duration_since(since) >= WORDLESS)
    }

    fn waits_to_be_drawn(&self, now: Instant) -> bool {
        self.blank.get() && self.is_long_bare(now)
    }

    /// In what time the card stops to keep silent about what it shows.
    fn words_in(&self, now: Instant) -> Option<Duration> {
        let silent = now.saturating_duration_since(self.bare.get()?);
        let left = WORDLESS.checked_sub(silent)?;
        (!left.is_zero()).then_some(left)
    }

    /// Whether the saved preview stands there. While the first picture of the server is being
    /// painted, it still does.
    fn shows_preview(&self, now: Instant) -> bool {
        self.last_complete.get().is_none() && !self.blank.get() && self.is_long_bare(now)
    }

    /// Another picture than the newest one, or a moved one, leaves what was complete before.
    fn note_painted(&self, complete: Option<bool>) {
        let before = self.painted.get();
        let now = match (complete, self.number, self.now_ms) {
            (None, _, _) => None,
            (Some(true), Some(number), Some(now_ms))
                if before.is_none_or(|before| before.number != number) =>
            {
                let sequence = match self.last_complete.get() {
                    Some((last, sequence)) if last == number => sequence,
                    Some((_, sequence)) => sequence.saturating_add(1),
                    None => 1,
                };
                self.last_complete.set(Some((number, sequence)));
                Some(OnWindow {
                    number,
                    since: now_ms(),
                    not_final: StandIn::not_final(&self.times),
                })
            }
            (Some(_), _, _) => before,
        };
        self.painted.set(now);
        self.blank.set(false);
        if self.last_complete.get().is_some() {
            self.bare.set(None);
        }
    }

    fn report(&self, screen: &str, undrawn: &[String]) -> Value {
        let mut condition = self.condition();
        if !undrawn.is_empty()
            && matches!(
                condition,
                LiveCondition::Current | LiveCondition::Incomplete(_)
            )
        {
            condition = LiveCondition::Incomplete(undrawn.join("\n"));
        }
        let reason = match &condition {
            LiveCondition::Failed(reason)
            | LiveCondition::Refused(reason)
            | LiveCondition::Incomplete(reason)
            | LiveCondition::TimeLimit { reason, .. }
            | LiveCondition::Opening(reason)
            | LiveCondition::Silent(reason)
            | LiveCondition::Unbuilt(reason) => Some(reason),
            LiveCondition::Loading | LiveCondition::Computing | LiveCondition::Current => None,
        };
        let mut report = json!({
            "screen": screen,
            "condition": condition.name(),
            "reason": reason,
            "number": self.number,
            "paintSequence": self.last_complete.get().map_or(0, |(_, sequence)| sequence),
            "times": self.times,
        });
        if let Some(OnWindow { number, since, .. }) = self.painted.get() {
            report["painted"] = json!(number);
            report["paintedAtMs"] = json!(since);
        }
        report
    }

    fn notice(&self, now: Instant) -> Option<LiveNotice> {
        // While the first picture of the server is on its way, the archived one stands there.
        let any = self.number.is_some() || self.awaited;
        let condition = self.condition();
        if let Some(picture) = self.shows_not_final() {
            return Some(not_final(condition, picture));
        }
        match condition {
            // The picture itself knows what it does not have.
            LiveCondition::Current | LiveCondition::Incomplete(_) if self.shows_older() => {
                Some(LiveNotice::Loading)
            }
            LiveCondition::Loading if self.number.is_some() => Some(LiveNotice::Loading),
            LiveCondition::Current | LiveCondition::Incomplete(_) | LiveCondition::Loading => {
                let preview = || LiveNotice::Preview(Vec::new());
                self.shows_preview(now).then(preview)
            }
            LiveCondition::Opening(reason) => Some(LiveNotice::Opening(lines(&reason))),
            LiveCondition::Computing => Some(LiveNotice::Computing),
            LiveCondition::Silent(reason) => Some(LiveNotice::Silent(lines(&reason))),
            LiveCondition::Failed(reason) | LiveCondition::Unbuilt(reason)
                if self.built && self.number.is_none() =>
            {
                Some(LiveNotice::Preview(lines(&reason)))
            }
            LiveCondition::TimeLimit { seconds, .. } => {
                let picture = match self.number {
                    Some(_) => StandIn::Old,
                    None => StandIn::SavedPreview,
                };
                Some(LiveNotice::time_limit(seconds, picture))
            }
            LiveCondition::Failed(reason) | LiveCondition::Refused(reason) if any => {
                Some(LiveNotice::Old(lines(&reason)))
            }
            LiveCondition::Failed(reason) | LiveCondition::Refused(reason) => {
                Some(LiveNotice::NotShown(lines(&reason)))
            }
            LiveCondition::Unbuilt(reason) => Some(LiveNotice::Unbuilt(lines(&reason))),
        }
    }
}

/// What to say over a picture that is not final, whatever else is said about it. The server calls
/// none of them current, but one can stand there until the final picture is painted.
fn not_final(condition: LiveCondition, picture: StandIn) -> LiveNotice {
    match condition {
        LiveCondition::Loading
        | LiveCondition::Current
        | LiveCondition::Incomplete(_)
        | LiveCondition::Computing => LiveNotice::Measuring,
        LiveCondition::TimeLimit { seconds, .. } => LiveNotice::time_limit(seconds, picture),
        LiveCondition::Opening(reason)
        | LiveCondition::Silent(reason)
        | LiveCondition::Failed(reason)
        | LiveCondition::Refused(reason)
        | LiveCondition::Unbuilt(reason)
            if picture == StandIn::Unsettled =>
        {
            LiveNotice::Unsettled(lines(&reason))
        }
        LiveCondition::Opening(reason)
        | LiveCondition::Silent(reason)
        | LiveCondition::Failed(reason)
        | LiveCondition::Refused(reason)
        | LiveCondition::Unbuilt(reason) => LiveNotice::Partial(lines(&reason)),
    }
}

/// The lines of a reason that say something.
fn lines(reason: &str) -> Vec<String> {
    let words = |line: &&str| line.chars().any(char::is_alphanumeric);
    let lines = reason.lines().map(str::trim).filter(words);
    lines.map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_gaps(_: &str) -> Vec<String> {
        Vec::new()
    }

    #[test]
    fn a_small_card_has_room_for_the_title_of_every_notice() {
        let notices = [
            LiveNotice::Loading,
            LiveNotice::Measuring,
            LiveNotice::Partial(Vec::new()),
            LiveNotice::Unsettled(Vec::new()),
            LiveNotice::Incomplete(Vec::new()),
            LiveNotice::Opening(Vec::new()),
            LiveNotice::Computing,
            LiveNotice::Silent(Vec::new()),
            LiveNotice::Old(Vec::new()),
            LiveNotice::time_limit(10, StandIn::Old),
            LiveNotice::Preview(Vec::new()),
            LiveNotice::NotShown(Vec::new()),
            LiveNotice::Unbuilt(Vec::new()),
            LiveNotice::NoSource(Vec::new()),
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
            picture(failed.clone(), Some(4)).notice(Instant::now()),
            Some(LiveNotice::Old(reason.clone()))
        );
        assert_eq!(
            picture(failed, None).notice(Instant::now()),
            Some(LiveNotice::NotShown(reason))
        );
        assert_eq!(
            picture(LiveCondition::Loading, Some(4)).notice(Instant::now()),
            Some(LiveNotice::Loading)
        );
        let slow = json!({"condition": "failed", "timeLimitMs": 10000,
            "reason": "cpu time 10020 ms exceeds the 10000 ms work budget"});
        let slow = LiveCondition::parse(&slow).expect("a condition");
        for (number, stands_there) in [
            (None, "Saved preview, not the running page."),
            (Some(4), "Old picture, from an earlier run."),
        ] {
            let notice = picture(slow.clone(), number)
                .notice(Instant::now())
                .expect("a notice");
            assert_eq!(notice.title(), "Over time limit: try again");
            assert_eq!(notice.reason_on_card()[0], stands_there);
            assert_eq!(
                notice.reason()[1..].join(" "),
                "The page used the full 10 s of processor time. This computer may be too slow \
                 right now, or a script of the page does not end."
            );
        }
        let saved = || "a.css was saved".to_owned();
        let opening = picture(LiveCondition::Opening(saved()), Some(4)).notice(Instant::now());
        assert_eq!(opening, Some(LiveNotice::Opening(vec![saved()])));
        let title = opening.map(|notice| notice.title());
        assert_eq!(title, Some("Still opening"));
        let computing = picture(LiveCondition::Computing, Some(4));
        assert_eq!(
            computing.notice(Instant::now()),
            Some(LiveNotice::Computing)
        );
        let silent = LiveCondition::Silent(saved());
        assert_eq!(
            picture(silent, Some(4)).notice(Instant::now()),
            Some(LiveNotice::Silent(vec!["a.css was saved".to_owned()]))
        );
        let unbuilt = LiveCondition::Unbuilt("a.css was saved after the last build".to_owned());
        assert_eq!(
            picture(unbuilt, None).notice(Instant::now()),
            Some(LiveNotice::Unbuilt(vec![
                "a.css was saved after the last build".to_owned()
            ]))
        );
        assert_eq!(
            picture(LiveCondition::Loading, None).notice(Instant::now()),
            None
        );
        assert_eq!(
            picture(LiveCondition::Current, Some(4)).notice(Instant::now()),
            None
        );
    }

    #[test]
    fn missing_content_is_named_whatever_else_is_said_about_the_page() {
        let undrawn = ["<x-card>: its content is missing".to_owned()];
        let over = |said| LiveNotice::with_undrawn(said, &undrawn);
        let incomplete = LiveNotice::Incomplete(undrawn.to_vec());
        assert_eq!(over(None), Some(incomplete));
        assert_eq!(LiveNotice::with_undrawn(None, &[]), None);
        let silent = LiveNotice::Silent(vec!["a.css was saved".to_owned()]);
        let both = vec!["a.css was saved".to_owned(), undrawn[0].clone()];
        assert_eq!(over(Some(silent)), Some(LiveNotice::Silent(both)));
        assert_eq!(over(Some(LiveNotice::Loading)), Some(LiveNotice::Loading));
        // A picture that is not final says so first, and names the elements after its reason.
        let sizes = "Its sizes did not agree".to_owned();
        let open = LiveNotice::Partial(vec![sizes.clone()]);
        let both = LiveNotice::Partial(vec![sizes, undrawn[0].clone()]);
        assert!(both.title().starts_with("Not final"));
        assert_eq!(both.short_title(), Some("Not final"));
        assert_eq!(over(Some(open)), Some(both));

        let said = LiveCondition::Incomplete(undrawn[0].clone());
        let screen = LiveScreen {
            said,
            number: Some(4),
            ..LiveScreen::default()
        };
        let report = screen.report("home", &[]);
        assert_eq!(report["condition"], "incomplete");
        assert_eq!(report["reason"], undrawn[0]);
        let svg = "<svg>: a part of it is missing (foreignObject)".to_owned();
        let reasons = [undrawn[0].clone(), svg];
        let combined = screen.report("home", &reasons);
        assert_eq!(combined["condition"], "incomplete");
        assert_eq!(combined["reason"], reasons.join("\n"));
        // The server does not know what the viewer cannot draw.
        let current = LiveScreen {
            said: LiveCondition::Current,
            number: Some(4),
            ..LiveScreen::default()
        };
        assert_eq!(current.report("home", &[])["condition"], "current");
        let report = current.report("home", &undrawn);
        assert_eq!(report["condition"], "incomplete");
        assert_eq!(report["reason"], undrawn[0]);
    }

    #[test]
    fn a_whole_picture_whose_sizes_disagree_misses_no_part() {
        let picture = |condition, times| {
            let screen = LiveScreen {
                said: condition,
                number: Some(4),
                times,
                ..LiveScreen::default()
            };
            screen.notice(Instant::now()).expect("a notice")
        };
        let failed = || LiveCondition::Failed("Its scripts read other sizes.".to_owned());
        let slow = json!({"condition": "failed", "timeLimitMs": 10000, "reason": "cpu time"});
        let slow = || LiveCondition::parse(&slow).expect("a condition");
        for (times, words) in [
            (
                json!({"partial": true, "layoutAgrees": false}),
                "sizes disagree",
            ),
            (json!({"partial": true}), "a part is missing"),
        ] {
            let said = picture(failed(), times.clone());
            assert_eq!(said.title(), format!("Not final: {words}"));
            assert_eq!(said.reason(), ["Its scripts read other sizes."]);
            assert_eq!(said.short_title(), Some("Not final"));
            let refused = LiveCondition::Refused("Server refused".to_owned());
            let said = picture(refused, times.clone());
            assert_eq!(said.title(), format!("Not final: {words}"));
            assert_eq!(said.reason(), ["Server refused"]);
            let said = picture(slow(), times);
            assert_eq!(said.reason()[0], format!("Not final: {words}."));
            assert_eq!(said.short_title(), Some("Not final"));
        }
    }

    #[test]
    fn a_picture_without_all_sizes_is_labelled_until_the_final_one_is_painted() {
        let mut screens = LiveScreens::default();
        let hear = |screens: &mut LiveScreens, condition, awaited| {
            screens.hear(vec![LiveNews {
                screen: "home".into(),
                condition,
                awaited,
                place: None,
            }]);
        };
        let show = |screens: &mut LiveScreens, number, times| {
            let picture = Ok(());
            let new = LivePicture {
                screen: "home".into(),
                number,
                picture,
                times,
            };
            screens.take(new, || 1.0, |_, ()| Ok(()));
        };
        hear(&mut screens, LiveCondition::Loading, true);
        assert_eq!(screens.notice("home"), None);
        show(&mut screens, 1, json!({"partial": true}));
        let measuring = Some(LiveNotice::Measuring);
        assert_eq!(screens.notice("home"), measuring);
        screens.painted("home", Some(true));
        assert_eq!(screens.notice("home"), measuring);
        assert_eq!(screens.settled("home"), None, "it is not at rest");

        let broken = LiveCondition::Failed("a.js: not found".to_owned());
        hear(&mut screens, broken, false);
        let reason = vec!["a.js: not found".to_owned()];
        assert_eq!(screens.notice("home"), Some(LiveNotice::Partial(reason)));
        assert_eq!(screens.settled("home"), Some((1, false)));

        let slow = json!({"condition": "failed", "timeLimitMs": 10000, "reason": "cpu time"});
        let slow = LiveCondition::parse(&slow).expect("a condition");
        hear(&mut screens, slow, false);
        let said = screens.notice("home").expect("a notice");
        assert_eq!(said.title(), "Over time limit: try again");
        assert_eq!(said.reason()[0], "Not final: a part is missing.");
        assert_eq!(said.short_title(), Some("Not final"));
        assert!(screens.can_try_again("home"));

        let refused = json!({"condition": "failed", "refused": true, "reason": "/ answered 500"});
        let refused = LiveCondition::parse(&refused).expect("a condition");
        hear(&mut screens, refused, false);
        let reason = vec!["/ answered 500".to_owned()];
        assert_eq!(screens.notice("home"), Some(LiveNotice::Partial(reason)));
        assert!(screens.can_try_again("home"));
        hear(
            &mut screens,
            LiveCondition::Failed("a.js".to_owned()),
            false,
        );
        assert!(!screens.can_try_again("home"), "only a save can repair it");

        // Nothing else that the server says about the page hides that, on a card of any width.
        let saved = || "a.css was saved".to_owned();
        let with_reason = || Some(LiveNotice::Partial(vec![saved()]));
        for (condition, notice) in [
            (LiveCondition::Loading, measuring.clone()),
            (LiveCondition::Current, measuring.clone()),
            (LiveCondition::Computing, measuring.clone()),
            (LiveCondition::Opening(saved()), with_reason()),
            (LiveCondition::Silent(saved()), with_reason()),
            (LiveCondition::Unbuilt(saved()), with_reason()),
        ] {
            hear(&mut screens, condition.clone(), false);
            let said = screens.notice("home");
            assert_eq!(said, notice, "{condition:?}");
            let said = said.expect("a notice");
            assert!(said.title().starts_with("Not final"), "{condition:?}");
            assert_eq!(said.short_title(), Some("Not final"), "{condition:?}");
        }

        // The final picture is on its way, there, and on the window.
        hear(&mut screens, LiveCondition::Current, true);
        assert_eq!(screens.notice("home"), measuring);
        show(&mut screens, 2, json!({}));
        assert_eq!(screens.notice("home"), measuring);
        screens.painted("home", Some(true));
        assert_eq!(screens.notice("home"), None);
        // A later change makes it old, and nothing else.
        hear(&mut screens, LiveCondition::Loading, false);
        assert_eq!(screens.notice("home"), Some(LiveNotice::Loading));
    }

    #[test]
    fn a_local_failure_labels_the_saved_preview_and_keeps_the_reason() {
        let mut screens = LiveScreens::default();
        for (condition, reason) in [
            (
                LiveCondition::Failed("Script failed".into()),
                "Script failed",
            ),
            (
                LiveCondition::Unbuilt("Build changed".into()),
                "Build changed",
            ),
        ] {
            screens.hear_built(
                vec![LiveNews {
                    screen: "home".into(),
                    condition,
                    awaited: false,
                    place: None,
                }],
                |_| {},
            );
            let notice = screens.notice("home").expect("preview notice");
            assert_eq!(notice.title(), "Saved preview");
            assert_eq!(notice.reason(), &[reason]);
        }
    }

    #[test]
    fn a_failed_first_picture_settles_without_an_execution_number() {
        let mut screens = LiveScreens::default();
        for (condition, ready) in [
            (LiveCondition::Loading, false),
            (LiveCondition::Failed("Missing build".into()), true),
            (LiveCondition::Unbuilt("New source".into()), true),
        ] {
            screens.hear(vec![LiveNews {
                screen: "home".into(),
                condition,
                awaited: false,
                place: None,
            }]);
            assert_eq!(screens.preview_only("home"), ready);
            assert_eq!(screens.settled("home"), None);
        }
        screens.forget("home");
        assert!(!screens.preview_only("home"));
        assert_eq!(screens.notice("home"), None);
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
            screens.report(no_gaps)[0].clone()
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

    fn hear_of_home(screens: &mut LiveScreens, condition: LiveCondition, awaited: bool) {
        screens.hear(vec![LiveNews {
            screen: "home".to_owned(),
            condition,
            awaited,
            place: None,
        }]);
    }

    fn lay_out_home(screens: &mut LiveScreens) {
        hear_of_home(screens, LiveCondition::Current, true);
        let picture = LivePicture {
            screen: "home".to_owned(),
            number: 1,
            picture: Ok(()),
            times: json!({}),
        };
        screens.take(picture, || 1.0, |_, ()| Ok(()));
    }

    /// What the card of the screen says at once, and what it says after a while.
    fn said_of_home(screens: &LiveScreens) -> [Option<&'static str>; 2] {
        let live = &screens.0["home"];
        [Duration::ZERO, WORDLESS].map(|later| {
            let now = Instant::now() + later;
            if live.waits_to_be_drawn(now) {
                return Some("Waiting to be drawn");
            }
            live.notice(now).map(|notice| notice.title())
        })
    }

    #[test]
    fn a_saved_preview_is_named_while_the_server_loads_the_page() {
        let preview = [None, Some("Saved preview")];
        for (condition, awaited) in [
            (LiveCondition::Loading, false),
            (LiveCondition::Current, true),
        ] {
            let mut screens = LiveScreens::default();
            hear_of_home(&mut screens, condition.clone(), awaited);
            assert_eq!(said_of_home(&screens), preview, "{condition:?}");
            screens.painted("home", Some(true));
            assert_eq!(said_of_home(&screens), preview, "{condition:?}");
            assert_eq!(screens.report(no_gaps)[0]["condition"], "loading");
        }
        // A saved build that says it again does not begin to wait again.
        let mut screens = LiveScreens::default();
        let mut hear = || {
            let news = LiveNews {
                screen: "home".to_owned(),
                condition: LiveCondition::Loading,
                awaited: false,
                place: None,
            };
            screens.hear_built(vec![news], |_| {});
            screens.0["home"].bare.get()
        };
        let since = hear();
        assert!(since.is_some());
        assert_eq!(hear(), since);
        assert_eq!(said_of_home(&screens), preview);
    }

    #[test]
    fn a_page_that_is_current_but_not_drawn_says_what_it_waits_for() {
        let mut screens = LiveScreens::default();
        lay_out_home(&mut screens);
        screens.stands_blank("home");
        let waits = [None, Some("Waiting to be drawn")];
        assert_eq!(said_of_home(&screens), waits);
        assert_eq!(screens.report(no_gaps)[0]["condition"], "current");
        // The saved preview still stands there while the picture is being painted.
        screens.painted("home", Some(false));
        assert_eq!(said_of_home(&screens), [None, Some("Saved preview")]);
        screens.painted("home", Some(true));
        assert_eq!(said_of_home(&screens), [None, None]);
        // The map moves away and back: it waits anew.
        screens.painted("home", None);
        assert_eq!(said_of_home(&screens), [None, None]);
        screens.stands_blank("home");
        assert_eq!(said_of_home(&screens), waits);
    }

    #[test]
    fn a_picture_that_is_drawn_at_once_flashes_no_words() {
        let mut screens = LiveScreens::default();
        lay_out_home(&mut screens);
        let soon = screens.next_words().expect("the card is looked at again");
        assert!(soon <= WORDLESS);
        screens.stands_blank("home");
        assert_eq!(said_of_home(&screens)[0], None);
        screens.painted("home", Some(true));
        assert_eq!(said_of_home(&screens), [None, None]);
        assert_eq!(screens.next_words(), None);
    }

    #[test]
    fn a_card_without_a_picture_is_not_called_a_saved_preview() {
        let preview = |reason: &[&str]| {
            LiveNotice::Preview(reason.iter().map(|&line| line.to_owned()).collect())
        };
        assert_eq!(LiveNotice::without_picture(Some(preview(&[]))), None);
        for said in [preview(&["Script failed"]), LiveNotice::Loading] {
            let kept = LiveNotice::without_picture(Some(said.clone()));
            assert_eq!(kept, Some(said));
        }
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
        let frame = |screens: &LiveScreens, complete: Option<bool>| {
            screens.painted("home", complete);
            let report = &screens.report(no_gaps)[0];
            (report["painted"].as_u64(), report["paintedAtMs"].as_f64())
        };
        draw(&mut screens, 1, || 10.0);
        assert_eq!(frame(&screens, None), (None, None));
        assert_eq!(frame(&screens, Some(false)), (None, None));
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 0);
        assert_eq!(frame(&screens, Some(true)), (Some(1), Some(10.0)));
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 1);
        // The next one is laid out, and the map moves: the one before is still what shows.
        draw(&mut screens, 2, || 20.0);
        assert_eq!(frame(&screens, Some(false)), (Some(1), Some(10.0)));
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 1);
        assert_eq!(screens.notice("home"), Some(LiveNotice::Loading));
        assert_eq!(frame(&screens, Some(true)), (Some(2), Some(20.0)));
        assert_eq!(screens.notice("home"), None);
        assert_eq!(frame(&screens, Some(false)), (Some(2), Some(20.0)));
        assert_eq!(screens.notice("home"), None, "the map moves");
        // Another frame of the same picture is not a new one.
        screens.0.get_mut("home").expect("the screen").now_ms = Some(|| 30.0);
        assert_eq!(frame(&screens, Some(true)), (Some(2), Some(20.0)));
        assert_eq!(frame(&screens, None), (None, None));
        assert_eq!(frame(&screens, Some(true)), (Some(2), Some(30.0)));
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 2);
        // Even if no report was sampled between two switches, both are visible in the count.
        for number in [1, 2] {
            draw(&mut screens, number, || 40.0);
            screens.painted("home", Some(true));
        }
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 4);
        screens.clear();
        draw(&mut screens, 2, || 50.0);
        screens.painted("home", Some(true));
        assert_eq!(screens.report(no_gaps)[0]["paintSequence"], 1);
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

    #[test]
    fn a_card_has_room_for_eight_lines_of_a_reason_and_the_panel_for_all() {
        let reason: Vec<String> = (1..=12).map(|line| format!("line {line}")).collect();
        let notice = LiveNotice::Preview(lines(&reason.join("\n")));
        assert_eq!(notice.reason_on_card(), &reason[..8]);
        assert_eq!(notice.reason(), reason);
        let short = LiveNotice::NotShown(lines("it draws nothing"));
        assert_eq!(short.reason_on_card(), short.reason());
    }

    mod marker_fixture {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/marker-notices/read.rs"
        ));
    }

    #[test]
    #[ignore = "requires the models published by built_marker_notices"]
    fn web_marker_notices_from_built_models() {
        use crate::viewer::{Archive, Surface};
        use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
        use std::{borrow::Cow, rc::Rc, sync::Arc};

        crate::installed_fonts::WEB_TEST.set(true);
        let platform =
            gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
        platform
            .add_fonts(crate::web_faces().map(Cow::Borrowed).into())
            .expect("faces");
        let text = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
        let surface = Surface {
            device_scale: 1.,
            text: Rc::new(text),
        };
        marker_fixture::cases(|raw, id, width, height, missing| {
            let mut archive = Archive::read(raw).expect("Web live archive");
            assert_eq!(archive.cards.len(), 1);
            assert_eq!(archive.cards[0].id(), id);
            let env = crate::RenderEnv {
                width: width as f32,
                height: height as f32,
                ..Default::default()
            };
            let mut screens = LiveScreens::default();
            screens.hear(vec![LiveNews {
                screen: id.into(),
                condition: LiveCondition::Current,
                awaited: true,
                place: None,
            }]);
            screens.take(
                LivePicture {
                    screen: id.into(),
                    number: 1,
                    picture: Ok(()),
                    times: json!({}),
                },
                || 0.,
                |_, ()| {
                    archive.lay_out(&env, &surface, Some(0));
                    archive.cards[0]
                        .frame
                        .as_ref()
                        .map(|_| ())
                        .map_err(Clone::clone)
                },
            );
            let frame = archive.cards[0].frame.as_ref().expect("laid out");
            let rows = screens.report(|screen| {
                assert_eq!(screen, id);
                frame.undrawn()
            });
            marker_fixture::check_report(&rows, id, missing);
            let notice = LiveNotice::over(None, frame, true);
            assert_eq!(
                notice.as_ref().map(LiveNotice::title),
                missing.then_some("Incomplete: not all is drawn")
            );
        });
    }
}

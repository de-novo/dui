//! The shown screen as the developer's running server has it: what to ask `dui open` for, and
//! how its answer takes the place of the archived picture.

use super::{Archive, ProjectEntry, Viewer, archive::Card};
use gpui::{Context, Window};
use serde_json::{Value, json};

/// The screen whose changes the viewer shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveQuery {
    pub entry: ProjectEntry,
    pub screen: String,
    pub viewport: (u32, u32),
}

/// What the server said about a screen.
pub struct LiveAnswer {
    pub screen: String,
    pub condition: LiveCondition,
    /// A new picture, with its number and how long its steps took.
    pub picture: Option<(u64, Archive, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LiveCondition {
    Loading,
    Current,
    /// The shown picture is not what the source says, and why.
    Failed(String),
}

impl LiveCondition {
    pub fn parse(answer: &Value) -> Option<Self> {
        match answer["condition"].as_str()? {
            "loading" => Some(Self::Loading),
            "current" => Some(Self::Current),
            "failed" => Some(Self::Failed(
                answer["reason"].as_str().unwrap_or("unknown").to_owned(),
            )),
            _ => None,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Current => "current",
            Self::Failed(_) => "failed",
        }
    }
}

/// The screen that is shown live, and which picture of it.
pub(super) struct LivePicture {
    screen: String,
    condition: LiveCondition,
    number: Option<u64>,
    times: Value,
}

impl LivePicture {
    pub(super) fn report(&self) -> Value {
        let reason = match &self.condition {
            LiveCondition::Failed(reason) => Some(reason),
            LiveCondition::Loading | LiveCondition::Current => None,
        };
        json!({
            "screen": self.screen,
            "condition": self.condition.name(),
            "reason": reason,
            "number": self.number,
            "times": self.times,
        })
    }
}

/// How many lines of the server's reason are shown over a screen.
const REASON_LINES: usize = 8;

impl LivePicture {
    /// What to say over the picture, when it is not what the source says.
    fn notice(&self) -> Vec<String> {
        let LiveCondition::Failed(reason) = &self.condition else {
            return Vec::new();
        };
        let words = |line: &&str| line.chars().any(char::is_alphanumeric);
        std::iter::once("Old picture: the last change does not show")
            .chain(
                reason
                    .lines()
                    .map(str::trim)
                    .filter(words)
                    .take(REASON_LINES),
            )
            .map(str::to_owned)
            .collect()
    }
}

impl Viewer {
    pub(super) fn live_notice(&self, card: &Card) -> Vec<String> {
        self.live
            .as_ref()
            .filter(|live| live.screen == card.id())
            .map(LivePicture::notice)
            .unwrap_or_default()
    }

    /// The selected screen, or the first one of the map, of a run that follows a server.
    pub fn live_query(&self) -> Option<LiveQuery> {
        let entry = &self.projects[self.active_project].entry;
        if !entry.follows_server || self.loading_project.is_some() {
            return None;
        }
        let index = self.selected.or_else(|| self.visible.first().copied())?;
        Some(LiveQuery {
            entry: entry.clone(),
            screen: self.archive.cards.get(index)?.id().to_owned(),
            viewport: (self.env.width as u32, self.env.height as u32),
        })
    }

    /// Shows what the server said. The map, its selection and its place stay as they are.
    pub fn apply_live(
        &mut self,
        answer: LiveAnswer,
        now_ms: fn() -> f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous = self.live.take().filter(|live| live.screen == answer.screen);
        let mut live = LivePicture {
            number: previous.as_ref().and_then(|live| live.number),
            times: previous.map_or(Value::Null, |live| live.times),
            condition: answer.condition,
            screen: answer.screen,
        };
        if let Some((number, archive, times)) = answer.picture {
            let started = now_ms();
            match self.archive.replace_picture(&live.screen, archive) {
                Ok(index) => {
                    self.archive.layout(&self.env, window, Some(index));
                    live.number = Some(number);
                    live.times = times;
                    live.times["layoutMs"] = json!(now_ms() - started);
                }
                Err(reason) => live.condition = LiveCondition::Failed(reason),
            }
        }
        self.live = Some(live);
        cx.notify();
    }
}

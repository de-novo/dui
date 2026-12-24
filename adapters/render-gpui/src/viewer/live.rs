//! The screens as the developer's running server has them: what to ask `dui open` for, and how
//! its answers take the place of the archived pictures.

use super::{Archive, ProjectEntry, Viewer, archive::Card};
use gpui::{Context, Window};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The run whose changes the viewer shows, and the screen that it shows most of all.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveQuery {
    pub entry: ProjectEntry,
    pub viewport: (u32, u32),
    pub screen: String,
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

/// What the server said last about each screen.
pub(super) type LivePictures = BTreeMap<String, LivePicture>;

/// Which picture of a screen is shown, and whether it is what the server has now.
pub(super) struct LivePicture {
    condition: LiveCondition,
    number: Option<u64>,
    times: Value,
}

impl LivePicture {
    pub(super) fn report(&self, screen: &str) -> Value {
        let reason = match &self.condition {
            LiveCondition::Failed(reason) => Some(reason),
            LiveCondition::Loading | LiveCondition::Current => None,
        };
        json!({
            "screen": screen,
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
        let words = |line: &&str| line.chars().any(char::is_alphanumeric);
        let reason = match &self.condition {
            LiveCondition::Current => return Vec::new(),
            LiveCondition::Loading if self.number.is_none() => return Vec::new(),
            LiveCondition::Loading => return vec!["Old picture: loading the change".to_owned()],
            LiveCondition::Failed(reason) => reason,
        };
        let title = if self.number.is_some() {
            "Old picture: the last change does not show"
        } else {
            "The running server does not show this screen"
        };
        std::iter::once(title)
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
            .get(card.id())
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
            viewport: (self.env.width as u32, self.env.height as u32),
            screen: self.archive.cards.get(index)?.id().to_owned(),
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
        let previous = self.live.remove(&answer.screen);
        let mut live = LivePicture {
            number: previous.as_ref().and_then(|live| live.number),
            times: previous.map_or(Value::Null, |live| live.times),
            condition: answer.condition,
        };
        if let Some((number, archive, times)) = answer.picture {
            let started = now_ms();
            match self.archive.replace_picture(&answer.screen, archive) {
                Ok(index) => {
                    self.archive.layout(&self.env, window, Some(index));
                    live.number = Some(number);
                    live.times = times;
                    live.times["layoutMs"] = json!(now_ms() - started);
                }
                Err(reason) => live.condition = LiveCondition::Failed(reason),
            }
        }
        self.live.insert(answer.screen, live);
        cx.notify();
    }

    pub(super) fn live_report(&self) -> Value {
        let reports = self.live.iter().map(|(screen, live)| live.report(screen));
        reports.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_is_not_what_the_source_says_is_labelled_old() {
        let picture = |condition: LiveCondition, number: Option<u64>| LivePicture {
            condition,
            number,
            times: Value::Null,
        };
        let failed = LiveCondition::Failed("a.tsx:3:7\n  ---\nmissing bracket".to_owned());
        assert_eq!(
            picture(failed.clone(), Some(4)).notice(),
            [
                "Old picture: the last change does not show",
                "a.tsx:3:7",
                "missing bracket"
            ]
        );
        assert!(picture(failed, None).notice()[0].starts_with("The running server"));
        assert_eq!(picture(LiveCondition::Loading, Some(4)).notice().len(), 1);
        assert!(picture(LiveCondition::Loading, None).notice().is_empty());
        assert!(picture(LiveCondition::Current, Some(4)).notice().is_empty());
    }
}

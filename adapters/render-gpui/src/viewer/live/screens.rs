//! What the server said last about each screen, and what a viewer says over its picture.

use super::{LiveAnswer, LiveCondition};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How many lines of the server's reason are shown over a screen.
const REASON_LINES: usize = 8;

/// The screens that the server said something about.
#[derive(Default)]
pub struct LiveScreens(BTreeMap<String, LivePicture>);

/// Which picture of a screen is shown, and whether it is what the server has now.
#[derive(Default)]
struct LivePicture {
    condition: LiveCondition,
    number: Option<u64>,
    times: Value,
}

/// Why the picture over which it stands is not what the source says, with the server's reason.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveNotice {
    /// A change is on its way.
    Loading,
    /// Nobody knows whether a saved file changes the picture.
    Silent(Vec<String>),
    /// The last change does not show.
    Old(Vec<String>),
    /// The server never showed this screen.
    NotShown(Vec<String>),
}

impl LiveNotice {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Loading => "Old picture: loading the change",
            Self::Silent(_) => "Perhaps an old picture: the server did not answer a save",
            Self::Old(_) => "Old picture: the last change does not show",
            Self::NotShown(_) => "The running server does not show this screen",
        }
    }

    pub fn reason(&self) -> &[String] {
        match self {
            Self::Loading => &[],
            Self::Silent(reason) | Self::Old(reason) | Self::NotShown(reason) => reason,
        }
    }
}

impl LiveScreens {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Takes an answer in. A new picture goes to `draw`; one that cannot be drawn leaves the old
    /// picture and is the reason why.
    pub fn take<P>(
        &mut self,
        answer: LiveAnswer<P>,
        now_ms: fn() -> f64,
        draw: impl FnOnce(&str, P) -> Result<(), String>,
    ) {
        let live = self.0.entry(answer.screen.clone()).or_default();
        live.condition = answer.condition;
        let Some((number, picture, times)) = answer.picture else {
            return;
        };
        let started = now_ms();
        match draw(&answer.screen, picture) {
            Ok(()) => {
                live.number = Some(number);
                live.times = times;
                live.times["layoutMs"] = json!(now_ms() - started);
            }
            Err(reason) => live.condition = LiveCondition::Failed(reason),
        }
    }

    /// What to say over the picture of `screen`, when it is not what the source says.
    pub fn notice(&self, screen: &str) -> Option<LiveNotice> {
        self.0.get(screen)?.notice()
    }

    /// The number of the picture of `screen` and whether it is what the server has, unless a
    /// change is on its way.
    pub fn settled(&self, screen: &str) -> Option<(u64, bool)> {
        let live = self.0.get(screen)?;
        let current = match live.condition {
            LiveCondition::Loading => return None,
            LiveCondition::Current | LiveCondition::Silent(_) => true,
            LiveCondition::Failed(_) => false,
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

impl LivePicture {
    fn report(&self, screen: &str) -> Value {
        let reason = match &self.condition {
            LiveCondition::Failed(reason) | LiveCondition::Silent(reason) => Some(reason),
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

    fn notice(&self) -> Option<LiveNotice> {
        match (&self.condition, self.number) {
            (LiveCondition::Current, _) | (LiveCondition::Loading, None) => None,
            (LiveCondition::Loading, Some(_)) => Some(LiveNotice::Loading),
            (LiveCondition::Silent(reason), _) => Some(LiveNotice::Silent(lines(reason))),
            (LiveCondition::Failed(reason), Some(_)) => Some(LiveNotice::Old(lines(reason))),
            (LiveCondition::Failed(reason), None) => Some(LiveNotice::NotShown(lines(reason))),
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
    fn a_picture_that_is_not_what_the_source_says_is_labelled_old() {
        let picture = |condition: LiveCondition, number: Option<u64>| LivePicture {
            condition,
            number,
            times: Value::Null,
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
        let silent = LiveCondition::Silent("a.css was saved".to_owned());
        assert_eq!(
            picture(silent, Some(4)).notice(),
            Some(LiveNotice::Silent(vec!["a.css was saved".to_owned()]))
        );
        assert_eq!(picture(LiveCondition::Loading, None).notice(), None);
        assert_eq!(picture(LiveCondition::Current, Some(4)).notice(), None);
    }

    #[test]
    fn a_picture_that_cannot_be_drawn_leaves_the_old_one_and_says_why() {
        let mut screens = LiveScreens::default();
        let mut hear = |picture: Option<u64>, drawn: Result<(), String>| {
            let answer = LiveAnswer {
                screen: "home".to_owned(),
                condition: LiveCondition::Current,
                picture: picture
                    .map(|number| (number, (), json!({"asked": ["/hot"], "layoutRefutes": "x"}))),
            };
            screens.take(answer, || 0.0, |_, ()| drawn);
            screens.report()[0].clone()
        };
        let drawn = hear(Some(1), Ok(()));
        assert_eq!(
            (&drawn["number"], &drawn["times"]["asked"]),
            (&json!(1), &json!(["/hot"]))
        );
        let failed = hear(Some(2), Err("no root".to_owned()));
        assert_eq!(failed["condition"], "failed");
        assert_eq!(
            (&failed["number"], &failed["reason"]),
            (&json!(1), &json!("no root"))
        );
        assert_eq!(hear(None, Ok(()))["condition"], "current");
        assert_eq!(screens.settled("home"), Some((1, true)));
        assert_eq!(screens.requests("home"), ["/hot"]);
        assert!(screens.requests("other").is_empty());
        assert_eq!(screens.refuted_size("home"), Some("x"));
        assert!(screens.notice("home").is_none() && screens.notice("other").is_none());
    }
}

//! What is known about each screen of the run: its picture, whether that is what the server has
//! now, and what it was made of.

use super::{Cancel, Condition, Frame, Outcome};
use crate::{
    served_inputs::{Reach, ServedInputs, reach},
    viewer::{execution::ExecutionWork, hot_reload::HotSession},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

/// The screens of a run, as its source has them now.
pub(in crate::viewer) struct ScreenSource {
    pub(in crate::viewer) session: HotSession,
    pub(in crate::viewer) archive_root: PathBuf,
    pub(in crate::viewer) asset_root: PathBuf,
}

impl ScreenSource {
    /// In the order of the map.
    pub(super) fn names(&self) -> Vec<String> {
        self.session
            .execution_snapshot()
            .map(|(_, model, _)| {
                let screens = &model.source().screens;
                screens.iter().map(|screen| screen.id.clone()).collect()
            })
            .unwrap_or_default()
    }

    /// The execution of `screen`, against the model that the source has now.
    pub(super) fn work(&self, screen: &str, frame: &Frame) -> Result<ExecutionWork, String> {
        let (revision, model, source_edit_ns) = self
            .session
            .execution_snapshot()
            .ok_or("watch-state-poisoned")?;
        let screens = &model.source().screens;
        let known = screens
            .iter()
            .find(|known| known.id == screen)
            .ok_or("screen-not-found")?;
        let mut work = ExecutionWork {
            background: false,
            asset_root: self.asset_root.clone(),
            component: known.component.clone(),
            route: known.route.clone(),
            state: None,
            time: Default::default(),
            width: frame.width,
            height: Some(frame.height),
            revision,
            source_edit_ns,
            host_language: crate::os_language::preferred_language(),
            inputs_hash: None,
            archive_root: self.archive_root.clone(),
            model: Arc::clone(&model),
        };
        work.fix_inputs()?;
        Ok(work)
    }
}

pub(super) struct Picture {
    pub(super) number: u64,
    pub(super) model: Arc<[u8]>,
    pub(super) times: Value,
}

struct Screen {
    /// When the viewer has to hear about it again.
    revision: u64,
    condition: Condition,
    picture: Option<Picture>,
    /// What the picture was made of.
    inputs: ServedInputs,
    /// What the last execution loaded, when it gave no picture.
    failed: Option<ServedInputs>,
}

impl Screen {
    /// The condition when the server answers `now`; nothing when that says nothing new.
    fn after(&self, now: &ServedInputs) -> Option<Condition> {
        let pictured = self.picture.as_ref().map(|_| reach(&self.inputs, now));
        if pictured == Some(Reach::Same) {
            return Some(Condition::Current);
        }
        if let Some(failed) = &self.failed {
            // An end that names nothing it loaded cannot be compared, so it is tried again.
            if !failed.is_empty() && reach(failed, now) == Reach::Same {
                return None;
            }
            if pictured.is_none() {
                return Some(Condition::Loading);
            }
        }
        match pictured? {
            Reach::Same | Reach::Changed => Some(Condition::Loading),
            Reach::Refused(url) => Some(Condition::Failed(format!("The server refuses {url}"))),
        }
    }
}

#[derive(Default)]
pub(super) struct Screens {
    order: Vec<String>,
    known: BTreeMap<String, Screen>,
}

impl Screens {
    pub(super) fn new(order: Vec<String>, revision: u64) -> Self {
        let known = order
            .iter()
            .map(|name| {
                let screen = Screen {
                    revision,
                    condition: Condition::Loading,
                    picture: None,
                    inputs: ServedInputs::default(),
                    failed: None,
                };
                (name.clone(), screen)
            })
            .collect();
        Self { order, known }
    }

    /// Everything that changed after `since`.
    pub(super) fn report(&self, since: Option<u64>) -> Vec<Value> {
        self.known
            .iter()
            .filter(|(_, screen)| since.is_none_or(|since| screen.revision > since))
            .map(|(name, screen)| {
                let (condition, reason) = match &screen.condition {
                    Condition::Loading => ("loading", None),
                    Condition::Current => ("current", None),
                    Condition::Failed(reason) => ("failed", Some(reason)),
                };
                json!({
                    "screen": name,
                    "condition": condition,
                    "reason": reason,
                    "picture": screen.picture.as_ref().map(|picture| json!({
                        "number": picture.number,
                        "times": picture.times,
                    })),
                })
            })
            .collect()
    }

    pub(super) fn model(&self, number: u64) -> Option<Arc<[u8]>> {
        let mut pictures = self
            .known
            .values()
            .filter_map(|screen| screen.picture.as_ref());
        pictures
            .find(|picture| picture.number == number)
            .map(|picture| Arc::clone(&picture.model))
    }

    pub(super) fn is_current(&self, name: &str) -> bool {
        self.known
            .get(name)
            .is_some_and(|screen| screen.condition == Condition::Current)
    }

    /// What the picture of `name` was made of.
    pub(super) fn loaded(&self, name: &str) -> ServedInputs {
        self.known
            .get(name)
            .map(|screen| screen.inputs.clone())
            .unwrap_or_default()
    }

    pub(super) fn is_loading(&self, name: &str) -> bool {
        self.known
            .get(name)
            .is_some_and(|screen| screen.condition == Condition::Loading)
    }

    pub(super) fn set_condition(&mut self, name: &str, condition: Condition, revision: u64) {
        if let Some(screen) = self.known.get_mut(name)
            && screen.condition != condition
        {
            screen.condition = condition;
            screen.revision = revision;
        }
    }

    /// Takes the end of an execution. A failure keeps the last good picture.
    pub(super) fn finish(&mut self, name: &str, outcome: Outcome, revision: u64) {
        let Some(screen) = self.known.get_mut(name) else {
            return;
        };
        screen.revision = revision;
        match outcome.picture {
            Ok((model, times)) => {
                // The viewer asks for a picture by the revision in which it heard of it, and
                // has nothing to do for one that it shows already.
                let known = screen.picture.as_ref();
                if known.is_none_or(|picture| picture.model != model) {
                    screen.picture = Some(Picture {
                        number: revision,
                        model,
                        times,
                    });
                }
                screen.condition = Condition::Current;
                screen.inputs = outcome.inputs;
                screen.failed = None;
            }
            Err(reason) => {
                screen.condition = Condition::Failed(reason);
                screen.failed = Some(outcome.inputs);
            }
        }
    }

    /// Everything that all screens but `shown` loaded, with what they got.
    pub(super) fn inputs(&self, shown: &str) -> ServedInputs {
        self.known
            .iter()
            .filter(|(name, _)| *name != shown)
            .flat_map(|(_, screen)| screen.inputs.iter().chain(screen.failed.iter().flatten()))
            .map(|(input, answer)| (input.clone(), answer.clone()))
            .collect()
    }

    /// Nobody knows any more whether the pictures are what the source says.
    pub(super) fn server_gone(&mut self, revision: u64) {
        for screen in self.known.values_mut() {
            if screen.condition == Condition::Current {
                screen.condition = Condition::Failed("The local server is gone".to_owned());
                screen.revision = revision;
            }
        }
    }

    /// Marks what the server's answers mean for each screen but `shown`.
    pub(super) fn compare(&mut self, shown: &str, now: &ServedInputs, revision: u64) {
        for (name, screen) in &mut self.known {
            if name != shown
                && let Some(condition) = screen.after(now)
                && condition != screen.condition
            {
                screen.condition = condition;
                screen.revision = revision;
            }
        }
    }

    /// The screen to load next: of those that wait, the nearest one to `shown` in the map.
    pub(super) fn next(&self, shown: &str, taken: &BTreeMap<String, Cancel>) -> Option<String> {
        let place = |name: &str| self.order.iter().position(|other| other == name);
        let here = place(shown).unwrap_or(0);
        self.order
            .iter()
            .enumerate()
            .filter(|(_, name)| {
                *name != shown && self.is_loading(name) && !taken.contains_key(*name)
            })
            .min_by_key(|(index, _)| index.abs_diff(here))
            .map(|(_, name)| name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(answers: &[(&str, Option<&str>)]) -> ServedInputs {
        let list: Vec<Value> = answers
            .iter()
            .map(|(url, sha256)| json!({"url": url, "destination": "script", "sha256": sha256}))
            .collect();
        crate::served_inputs::ServedFacts::of(&json!({"served": {"inputs": list}})).inputs
    }

    fn outcome(picture: Result<(), &str>, answers: &[(&str, Option<&str>)]) -> Outcome {
        Outcome {
            picture: picture
                .map(|()| (Arc::from(&b"{}"[..]), Value::Null))
                .map_err(str::to_owned),
            inputs: inputs(answers),
        }
    }

    fn screens() -> Screens {
        let mut screens = Screens::new(["a", "b", "c"].map(str::to_owned).to_vec(), 1);
        screens.finish(
            "a",
            outcome(Ok(()), &[("/a", Some("1")), ("/shared", Some("1"))]),
            2,
        );
        screens.finish(
            "b",
            outcome(Ok(()), &[("/b", Some("1")), ("/shared", Some("1"))]),
            3,
        );
        screens.finish("c", outcome(Ok(()), &[("/c", Some("1"))]), 4);
        screens
    }

    fn condition(screens: &Screens, name: &str) -> Condition {
        screens.known[name].condition.clone()
    }

    #[test]
    fn a_change_loads_the_screens_it_reaches_and_no_other() {
        let mut screens = screens();
        screens.compare(
            "a",
            &inputs(&[("/shared", Some("2")), ("/c", Some("1"))]),
            5,
        );
        assert_eq!(
            condition(&screens, "a"),
            Condition::Current,
            "it stays live"
        );
        assert_eq!(condition(&screens, "b"), Condition::Loading);
        assert_eq!(condition(&screens, "c"), Condition::Current);
        assert_eq!(screens.report(Some(4)).len(), 1);
        assert_eq!(screens.next("a", &BTreeMap::new()).as_deref(), Some("b"));
        let taken = BTreeMap::from([("b".to_owned(), Cancel::new())]);
        assert_eq!(screens.next("a", &taken), None);
    }

    #[test]
    fn a_refused_file_marks_the_picture_old_and_its_repair_needs_no_loading() {
        let mut screens = screens();
        screens.compare("c", &inputs(&[("/b", None)]), 5);
        let Condition::Failed(reason) = condition(&screens, "b") else {
            panic!("the picture is old");
        };
        assert!(reason.ends_with("/b"));
        assert!(screens.model(3).is_some(), "the last good picture stays");
        screens.compare("c", &inputs(&[("/b", Some("1"))]), 6);
        assert_eq!(condition(&screens, "b"), Condition::Current);
    }

    #[test]
    fn a_server_that_is_gone_makes_every_picture_old_until_it_is_back() {
        let mut screens = screens();
        screens.server_gone(5);
        for name in ["a", "b", "c"] {
            assert!(
                matches!(condition(&screens, name), Condition::Failed(_)),
                "{name}"
            );
        }
        screens.compare("a", &inputs(&[("/b", Some("1"))]), 6);
        assert_eq!(condition(&screens, "b"), Condition::Current);
    }

    #[test]
    fn the_same_picture_again_is_no_new_one() {
        let mut screens = screens();
        screens.finish("a", outcome(Ok(()), &[("/a", Some("2"))]), 5);
        assert!(screens.model(2).is_some(), "the viewer has it already");
        assert!(screens.model(5).is_none());
        assert!(screens.is_current("a"));
        assert_eq!(screens.loaded("a"), inputs(&[("/a", Some("2"))]));
        let mut other = outcome(Ok(()), &[]);
        other.picture = Ok((Arc::from(&b"[]"[..]), Value::Null));
        screens.finish("a", other, 6);
        assert!(screens.model(6).is_some());
    }

    #[test]
    fn a_failed_screen_waits_for_another_answer() {
        let mut screens = screens();
        screens.finish("b", outcome(Err("throws"), &[("/b", Some("2"))]), 5);
        let failed = Condition::Failed("throws".to_owned());
        screens.compare("a", &inputs(&[("/b", Some("2"))]), 6);
        assert_eq!(condition(&screens, "b"), failed);
        assert!(screens.model(3).is_some());
        screens.compare("a", &inputs(&[("/b", Some("3"))]), 7);
        assert_eq!(condition(&screens, "b"), Condition::Loading);
        screens.finish("b", outcome(Err("throws"), &[("/b", Some("3"))]), 8);
        screens.compare("a", &inputs(&[("/b", Some("1"))]), 9);
        assert_eq!(
            condition(&screens, "b"),
            Condition::Current,
            "the change was taken back"
        );
    }

    #[test]
    fn the_nearest_waiting_screen_comes_first() {
        let names = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
        let mut screens = Screens::new(names, 1);
        let mut order = Vec::new();
        while let Some(name) = screens.next("d", &BTreeMap::new()) {
            screens.finish(&name, outcome(Ok(()), &[]), 2);
            order.push(name);
        }
        assert_eq!(order, ["c", "e", "b", "a"]);
    }
}

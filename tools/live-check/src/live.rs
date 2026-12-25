//! What `dui serve` says about the screens, as its viewer hears it.

use crate::plan::Plan;
use dui_core::source_model::unshare_styles;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    error::Error,
    thread,
    time::{Duration, Instant},
};

/// Longer than any step of a check; a check that needs it fails by its own limit.
const PATIENCE: Duration = Duration::from_secs(180);
const PAUSE: Duration = Duration::from_millis(5);

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub condition: String,
    pub reason: Option<String>,
    pub number: Option<u64>,
    /// When the picture was heard of.
    pub heard: Option<Instant>,
    /// When dui had it ready, in milliseconds of the time of day.
    pub made: Option<f64>,
    /// How many milliseconds each step to the picture took.
    pub steps: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Answer {
    revision: u64,
    screens: Vec<ScreenAnswer>,
}

#[derive(Deserialize)]
struct ScreenAnswer {
    screen: String,
    condition: String,
    reason: Option<String>,
    picture: Option<Picture>,
}

#[derive(Deserialize)]
struct Picture {
    number: u64,
    times: Value,
}

pub struct Live {
    agent: ureq::Agent,
    viewer: String,
    view: String,
    revision: Option<u64>,
    pub screens: BTreeMap<String, Screen>,
    /// Every picture heard of: its screen and number.
    pub pictures: Vec<(String, u64)>,
    /// Every condition that a screen came to: its name and the condition.
    pub said: Vec<(String, String)>,
}

impl Live {
    /// Follows the dui that listens at `viewer`.
    pub fn new(viewer: &str, plan: &Plan) -> Result<Self, Box<dyn Error>> {
        let screen = plan.shown.replace('/', "%2F");
        let mut live = Self {
            agent: ureq::Agent::new_with_defaults(),
            viewer: viewer.trim_end_matches('/').to_owned(),
            view: String::new(),
            revision: None,
            screens: BTreeMap::new(),
            pictures: Vec::new(),
            said: Vec::new(),
        };
        let runs: Value = serde_json::from_str(&live.read("/archive/runs.json")?)?;
        let run = runs[0]["key"].as_str().ok_or("dui serves no run")?;
        live.view = format!(
            "run={run}&width={}&height={}&screen={screen}",
            plan.width, plan.height
        );
        Ok(live)
    }

    fn read(&self, path: &str) -> Result<String, Box<dyn Error>> {
        let url = format!("{}{path}{}", self.viewer, self.view);
        let mut answer = self.agent.get(url).header("Origin", &self.viewer).call()?;
        let body = answer.body_mut().with_config().limit(256 * 1024 * 1024);
        Ok(body.read_to_string()?)
    }

    /// Hears what is new, or that nothing is.
    pub fn hear(&mut self) -> Result<(), Box<dyn Error>> {
        let since = self
            .revision
            .map(|revision| format!("since={revision}&"))
            .unwrap_or_default();
        let answer: Answer = serde_json::from_str(&self.read(&format!("/api/live?{since}"))?)?;
        self.revision = Some(answer.revision);
        for new in answer.screens {
            let number = new.picture.as_ref().map(|picture| picture.number);
            let known = self.screens.entry(new.screen.clone()).or_default();
            if let Some(number) = number
                && known.number != Some(number)
            {
                self.pictures.push((new.screen.clone(), number));
            }
            if known.number != number {
                known.heard = Some(Instant::now());
                known.steps.clear();
                known.made = None;
                if let Some(picture) = &new.picture {
                    known.made = picture.times["atMs"].as_f64();
                    collect_steps(&picture.times, &mut known.steps);
                }
            }
            if known.condition != new.condition {
                self.said.push((new.screen, new.condition.clone()));
            }
            known.condition = new.condition;
            known.reason = new.reason;
            known.number = number;
        }
        Ok(())
    }

    /// Hears until `done`; how long that took.
    pub fn until(
        &mut self,
        what: &str,
        mut done: impl FnMut(&Self) -> Result<bool, Box<dyn Error>>,
    ) -> Result<Duration, Box<dyn Error>> {
        let started = Instant::now();
        while !done(self)? {
            if started.elapsed() > PATIENCE {
                return Err(format!("{what} did not come; now {:?}", self.screens).into());
            }
            thread::sleep(PAUSE);
            self.hear()?;
        }
        Ok(started.elapsed())
    }

    /// Hears for `time`, whatever comes.
    pub fn for_a_while(&mut self, time: Duration) -> Result<(), Box<dyn Error>> {
        let started = Instant::now();
        while started.elapsed() < time {
            self.hear()?;
            thread::sleep(PAUSE);
        }
        Ok(())
    }

    /// Whether the picture of `screen` holds `text`; false when it was replaced meanwhile.
    pub fn holds(&self, screen: &str, text: &str) -> Result<bool, Box<dyn Error>> {
        let model = self.model(screen)?;
        Ok(model.is_some_and(|model| in_components(&model, text)))
    }

    /// The picture of `screen`, unless it was replaced meanwhile.
    pub fn model(&self, screen: &str) -> Result<Option<Value>, Box<dyn Error>> {
        let Some(number) = self.screens.get(screen).and_then(|screen| screen.number) else {
            return Ok(None);
        };
        match self.sent(number)? {
            Some(model) => Ok(Some(unshare_styles(serde_json::from_str(&model)?)?)),
            None => Ok(None),
        }
    }

    /// The model of picture `number` as it is sent, unless it was replaced meanwhile.
    pub fn sent(&self, number: u64) -> Result<Option<String>, Box<dyn Error>> {
        match self.read(&format!("/api/live/model?number={number}&")) {
            Ok(model) => Ok(Some(model)),
            Err(error) => match error.downcast_ref::<ureq::Error>() {
                Some(ureq::Error::StatusCode(404)) => Ok(None),
                Some(_) | None => Err(error),
            },
        }
    }

    pub fn quiet(&self) -> bool {
        !self.screens.is_empty()
            && self
                .screens
                .values()
                .all(|screen| screen.condition != "loading")
    }
}

/// Every `…Ms` of a picture's report, at whatever depth, and every step that has its `ms`.
fn collect_steps(times: &Value, steps: &mut BTreeMap<String, f64>) {
    for (name, value) in times.as_object().into_iter().flatten() {
        match value.as_f64() {
            Some(time) if name.ends_with("Ms") && name != "atMs" => {
                steps.insert(name.clone(), time);
            }
            Some(_) | None => {
                if let Some(time) = value["ms"].as_f64() {
                    steps.insert(name.clone(), time);
                }
                collect_steps(value, steps);
            }
        }
    }
}

/// Style sheets keep rules that no element uses, so only the tree counts.
fn in_components(model: &Value, text: &str) -> bool {
    match model.pointer("/components") {
        Some(components) => has_text(components, text),
        None => false,
    }
}

fn has_text(value: &Value, text: &str) -> bool {
    match value {
        Value::String(found) => found.contains(text),
        Value::Array(items) => items.iter().any(|item| has_text(item, text)),
        Value::Object(fields) => fields.values().any(|field| has_text(field, text)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

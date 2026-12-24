//! Compares the pictures after several saves with those of a dui that starts after them.

use crate::{
    checks::{Found, settled},
    live::Live,
    plan::{Fresh, Plan},
    saved::Saved,
};
use serde_json::Value;
use std::{
    error::Error,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// How long a dui may take until it listens.
const START: Duration = Duration::from_secs(20);

/// Ends the process that it started.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Started {
    fn new(fresh: &Fresh, plan: &Plan) -> Result<(Self, Live), Box<dyn Error>> {
        let (program, arguments) = fresh.command.split_first().ok_or("no command")?;
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null());
        let started = Self(
            command
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        let since = Instant::now();
        loop {
            match Live::new(&fresh.viewer, plan) {
                Ok(live) => return Ok((started, live)),
                Err(error) if since.elapsed() > START => return Err(error),
                Err(_) => thread::sleep(Duration::from_millis(200)),
            }
        }
    }
}

/// Files saved on top of each other. The last change goes first: two may lie in one file.
struct Changes<'a>(Vec<Saved<'a>>);

impl Drop for Changes<'_> {
    fn drop(&mut self) {
        while let Some(file) = self.0.pop() {
            drop(file);
        }
    }
}

pub fn like_fresh(plan: &Plan, live: &mut Live) -> Found {
    let fresh = plan.fresh.as_ref().ok_or("the plan names no other dui")?;
    settled(live)?;
    let mut saved = Changes(Vec::new());
    let mut found = Vec::new();
    for change in &fresh.styles {
        let file = Saved::open(&plan.app, change)?;
        let before = live.pictures.len();
        let started = Instant::now();
        file.save(&change.values[0])?;
        live.until("a new picture", |live| Ok(live.pictures.len() > before))?;
        live.until("the end of loading", |live| Ok(live.quiet()))?;
        let pictures = live.pictures.len() - before;
        found.push(format!("{pictures} pictures in {:.2?}", started.elapsed()));
        saved.0.push(file);
    }
    settled(live)?;
    let (_started, mut other) = Started::new(fresh, plan)?;
    settled(&mut other)?;
    for screen in live.screens.keys() {
        let (Some(followed), Some(new)) = (live.model(screen)?, other.model(screen)?) else {
            return Err(format!("{screen} has no picture").into());
        };
        for part in ["components", "builtCssCascade", "documentStyle"] {
            if let Some(place) = difference(&followed[part], &new[part]) {
                return Err(format!("{screen} differs at {part}{place}").into());
            }
        }
    }
    Ok(format!(
        "{} screens; {}",
        live.screens.len(),
        found.join(", ")
    ))
}

/// The first place where two values differ, with what they have there.
fn difference(one: &Value, other: &Value) -> Option<String> {
    match (one, other) {
        (Value::Array(one), Value::Array(other)) if one.len() == other.len() => {
            let mut pairs = one.iter().zip(other).enumerate();
            pairs.find_map(|(index, (one, other))| {
                difference(one, other).map(|place| format!("/{index}{place}"))
            })
        }
        (Value::Object(one), Value::Object(other)) if one.keys().eq(other.keys()) => {
            let mut fields = one.iter();
            fields.find_map(|(name, one)| {
                difference(one, &other[name]).map(|place| format!("/{name}{place}"))
            })
        }
        (one, other) if one == other => None,
        (one, other) => {
            let short = |value: &Value| value.to_string().chars().take(200).collect::<String>();
            Some(format!(": {} and {}", short(one), short(other)))
        }
    }
}

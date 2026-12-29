//! Compares the pictures after several saves with those of a dui that starts after them.

use crate::{
    checks::{Found, settled},
    live::Live,
    plan::{Fresh, Plan},
    redraws::DRAWN,
    saved::Saved,
    texts::differences,
};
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
        file.save(&change.value(0))?;
        live.until("a new picture", |live| Ok(live.pictures.len() > before))?;
        live.until("the end of loading", |live| Ok(live.quiet()))?;
        let pictures = live.pictures.len() - before;
        found.push(format!("{pictures} pictures in {:.2?}", started.elapsed()));
        saved.0.push(file);
    }
    settled(live)?;
    let (_started, mut other) = Started::new(fresh, plan)?;
    settled(&mut other)?;
    let mut differs = Vec::new();
    for screen in live.screens.keys() {
        let (Some(followed), Some(new)) = (live.model(screen)?, other.model(screen)?) else {
            return Err(format!("{screen} has no picture").into());
        };
        for part in DRAWN {
            let places = differences(&followed[part], &new[part]);
            differs.extend(places.iter().map(|at| format!("{screen} {part}: {at}")));
        }
    }
    if !differs.is_empty() {
        return Err(format!("{} differences:\n  {}", differs.len(), differs.join("\n  ")).into());
    }
    Ok(format!(
        "{} screens; {}",
        live.screens.len(),
        found.join(", ")
    ))
}

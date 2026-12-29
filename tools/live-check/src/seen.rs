//! A check starts with the chosen screen completely drawn. From then on no input may help
//! a save along. The window supplies the picture number; the server supplies only its content.

use crate::{
    checks::settled,
    content::Expected,
    live::Live,
    paint::Trace,
    plan::{Change, Plan, Seen},
    redraws::Before,
    saved::Saved,
    verdict::{Machine, Verdict},
    window::{Frame, Result, Window},
};
use std::{
    thread,
    time::{Duration, Instant, SystemTime},
};

mod burst;
mod errors;
pub mod saves;

// Each expectation has a separate source file, including those still awaiting a check.
macro_rules! lines {
    ($($number:literal => $module:ident),+ $(,)?) => {
        $(mod $module;)+
        const LINES: &[u32]=&[$($number),+];
        impl Check<'_> {
            fn line(&mut self,line:u32)->Result<()> {
                match line {
                    $($number=>$module::check(self),)+
                    _=>Err(format!("unknown expectation {line}").into()),
                }
            }
        }
    }
}

lines! {
    1 => line_01,
    2 => line_02,
    3 => line_03,
    4 => line_04,
    5 => line_05,
    6 => line_06,
    7 => line_07,
    8 => line_08,
    9 => line_09,
    10 => line_10,
    11 => line_11,
    12 => line_12,
    13 => line_13,
    14 => line_14,
    15 => line_15,
    16 => line_16,
    17 => line_17,
    18 => line_18,
}

pub const SAMPLES: usize = 5;
const BURST: usize = 20;
const WAIT: Duration = Duration::from_secs(120);
const REST: Duration = Duration::from_secs(5);

fn now() -> Result<f64> {
    Ok(SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_millis() as f64)
}

pub fn run(plan: &Plan, live: &mut Live, lines: &[u32]) -> Result<bool> {
    let limits = plan.seen.as_ref().ok_or("plan has no seen section")?;
    println!(
        "First exact paint, median of {SAMPLES}: shown {} ms, last affected {} ms. Timing requires release and load below {}.",
        limits.shown_ms, limits.last_ms, limits.calm_load
    );
    let requested = if lines.is_empty() { LINES } else { lines };
    if limits.other.screens.is_empty()
        || limits.other.screens.contains(&plan.shown)
        || plan.shared.screens.len() < 2
        || [
            &plan.text,
            &plan.shared,
            &plan.reload,
            &plan.color,
            &limits.runtime,
            &limits.size,
            &limits.other,
        ]
        .iter()
        .any(|c| c.values.is_empty())
    {
        return Err(
            "seen checks require save values, shared screens and an independent screen".into(),
        );
    }
    let mut window = Window::open(plan);
    let mut passed = true;
    for &line in requested {
        let mut verdict = Verdict::default();
        let mut machine = Machine::new();
        machine.sample();
        eprintln!("checking line {line}");
        let result = match &mut window {
            Ok(window) => Check {
                plan,
                live,
                window,
                limits,
                machine: &mut machine,
                verdict: &mut verdict,
            }
            .line(line),
            Err(error) => Err(format!("viewer unavailable: {error}").into()),
        };
        if let Err(error) = result {
            verdict.missing.push(format!("incomplete check: {error}"));
        }
        verdict.wrong.sort();
        verdict.wrong.dedup();
        passed &= verdict.outcome() == "passed";
        verdict.print(line, &machine);
    }
    Ok(passed)
}

struct Check<'a> {
    plan: &'a Plan,
    live: &'a mut Live,
    window: &'a mut Window,
    limits: &'a Seen,
    machine: &'a mut Machine,
    verdict: &'a mut Verdict,
}

impl Check<'_> {
    fn baseline(&mut self, screens: &[String]) -> Result<Frame> {
        settled(self.live)?;
        let started = Instant::now();
        loop {
            self.window.drain(|_| {})?;
            let frame = &self.window.frame;
            let shown = &self.plan.shown;
            let route = shown.strip_prefix("route:").unwrap_or(shown);
            if frame.selection["route"] == route
                && screens.iter().chain([shown]).all(|name| {
                    frame.exact(name).is_some_and(|card| {
                        self.live
                            .screens
                            .get(name)
                            .is_some_and(|s| s.number == card.painted)
                    })
                })
            {
                return Ok(frame.clone());
            }
            if started.elapsed() > WAIT {
                return Err(format!("no exact baseline for {screens:?}, selected {}, in view {:?}, inexact {}, shown {:?}",frame.selection["route"],frame.in_view,frame.inexact,frame.card(shown)).into());
            }
            thread::sleep(Duration::from_millis(100));
            self.live.hear()?;
        }
    }

    fn read(&mut self, trace: &mut Trace<'_>) -> Result<()> {
        self.window
            .drain(|frame| trace.observe(frame, &self.plan.shown))?;
        self.verdict.wrong.extend(std::mem::take(&mut trace.wrong));
        Ok(())
    }

    fn edits(&mut self, kind: &str, change: &Change) -> Result<()> {
        let plan = self.plan;
        let mut screens = change.screens.clone();
        if !screens.contains(&plan.shown) {
            screens.push(plan.shown.clone());
        }
        let mut base = self.baseline(&screens)?;
        let mut before = (kind != "reload")
            .then(|| Before::of(self.live))
            .transpose()?;
        let file = Saved::open(&plan.app, change)?;
        let mut shown = Vec::new();
        let mut last = Vec::new();
        eprintln!("checking {kind} on {screens:?}");
        for save in 0..SAMPLES {
            let index = if kind == "burst" {
                (save + 1) * BURST - 1
            } else {
                save
            };
            let text = change.shown(index);
            let expected = match kind {
                "color" => Expected::Color(&self.limits.heading, &text),
                "size" => Expected::Size(&self.limits.heading, &text),
                _ => Expected::Text(&text),
            };
            for name in &screens {
                let n = base
                    .exact(name)
                    .and_then(|c| c.painted)
                    .ok_or("no baseline picture")?;
                if expected.in_picture(self.live, n)? {
                    return Err(format!("{kind}: {name} already shows {text}").into());
                }
            }
            self.machine.sample();
            if kind == "burst" {
                self.window.record_models()?;
            }
            let mut trace = Trace::new(&base, now()?);
            if kind == "burst" {
                for i in save * BURST..index {
                    file.save(&change.value(i))?;
                    thread::sleep(Duration::from_millis(100));
                }
                trace.saved = now()?;
            }
            file.save(&change.value(index))?;
            let result = if kind == "burst" {
                let result = self.burst(&mut trace, change, save);
                self.window.stop_recording()?;
                result?.map(|t| (t, t))
            } else {
                self.changed(&mut trace, &screens, &expected)?
            };
            if kind == "reload" {
                if trace.unmarked {
                    self.verdict
                        .wrong
                        .push("old picture still labelled current".into());
                }
                if !trace.restart && save == 0 {
                    self.verdict.missing.push("restart needed for a change the server cannot reload; this edit requests a page reload".into());
                }
            }
            self.machine.sample();
            if let Some((one, all)) = result {
                eprintln!(
                    "{kind} save {}: confirmed {expected:?} on {} card(s)",
                    save + 1,
                    screens.len()
                );
                shown.push(one);
                last.push(all);
            } else {
                break;
            }
            if let Some(before) = &mut before {
                self.live.hear()?;
                self.live.until("quiet after save", |l| Ok(l.quiet()))?;
                before
                    .stays(self.live, &screens)
                    .unwrap_or_else(|e| self.verdict.wrong.push(e.to_string()));
                self.verdict
                    .wrong
                    .extend(before.accused(self.live, &screens));
            }
            self.read(&mut trace)?;
            base = self.window.frame.clone();
        }
        if shown.len() == SAMPLES {
            self.verdict.times(
                &format!("{kind} shown"),
                &mut shown,
                self.limits.shown_ms,
                self.machine,
                self.limits,
            );
            if screens.len() > 1 {
                self.verdict.times(
                    &format!("{kind} last of {}", screens.len()),
                    &mut last,
                    self.limits.last_ms,
                    self.machine,
                    self.limits,
                );
            }
        } else {
            self.verdict.missing.push(format!(
                "{kind} timing: {} of {SAMPLES} samples",
                shown.len()
            ));
        }
        Ok(())
    }

    fn changed(
        &mut self,
        trace: &mut Trace<'_>,
        screens: &[String],
        expected: &Expected<'_>,
    ) -> Result<Option<(f64, f64)>> {
        let started = Instant::now();
        loop {
            self.read(trace)?;
            let frame = &self.window.frame;
            let paints: Option<Vec<_>> = screens
                .iter()
                .map(|name| trace.paint(frame, name))
                .collect();
            if let Some(paints) = paints {
                let mut shown = None;
                let mut last = 0f64;
                for (name, (number, time)) in screens.iter().zip(paints) {
                    if !expected.in_picture(self.live, number)? {
                        self.verdict
                            .wrong
                            .push(format!("{name} painted {number} without {expected:?}"));
                        return Ok(None);
                    }
                    if name == &self.plan.shown {
                        shown = Some(time);
                    }
                    last = last.max(time);
                }
                return Ok(Some((shown.unwrap_or(last), last)));
            }
            if started.elapsed() > WAIT {
                for name in screens.iter().filter(|s| trace.paint(frame, s).is_none()) {
                    self.verdict.wrong.push(format!(
                        "{name}: no exact paint for {expected:?}, got {:?}",
                        frame.card(name)
                    ));
                }
                return Ok(None);
            }
            thread::sleep(Duration::from_millis(40));
        }
    }
}

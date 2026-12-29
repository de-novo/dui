//! A compile error must leave the same card visible throughout. A runtime error is also
//! checked by editing a different, still working screen before the broken one is repaired.

use super::{Check, Expected, Result, Saved, Trace, now};
use crate::checks::names_line;
use std::{
    thread,
    time::{Duration, Instant},
};

impl Check<'_> {
    pub(super) fn errors(&mut self, line: u32) -> Result<()> {
        let mut labels = Vec::new();
        let mut repairs = Vec::new();
        for save in 0..super::SAMPLES {
            self.error(line, save, &mut labels, &mut repairs)?;
            if labels.len() <= save {
                break;
            }
        }
        if line != 9 {
            self.verdict.times(
                "error label",
                &mut labels,
                self.limits.shown_ms,
                self.machine,
                self.limits,
            );
        }
        if line == 9 {
            self.verdict.times(
                "repair",
                &mut repairs,
                self.limits.shown_ms,
                self.machine,
                self.limits,
            );
        }
        Ok(())
    }

    fn error(
        &mut self,
        line: u32,
        save: usize,
        labels: &mut Vec<f64>,
        repairs: &mut Vec<f64>,
    ) -> Result<()> {
        let plan = self.plan;
        let runtime = line == 8;
        let change = if runtime {
            &self.limits.runtime
        } else {
            &plan.text
        };
        let file = Saved::open(&plan.app, change)?;
        let screens: &[String] = if runtime {
            &self.limits.other.screens
        } else {
            &[]
        };
        let base = self.baseline(screens)?;
        if line == 9 {
            let n = base
                .exact(&plan.shown)
                .and_then(|c| c.painted)
                .ok_or("no picture to repair")?;
            if Expected::Text(&change.shown(save)).in_picture(self.live, n)? {
                return Err("repair text already present before error".into());
            }
        }
        self.machine.sample();
        let mut trace = Trace::new(&base, now()?);
        let location = if runtime {
            let number = file.line();
            file.save(&change.value(save))?;
            number
        } else {
            file.break_syntax()?
        };
        let started = Instant::now();
        while trace.failed.is_none() && started.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(50));
            self.read(&mut trace)?;
        }
        let Some((at, reason)) = trace.failed.clone() else {
            self.verdict.wrong.push(format!(
                "no error on {}: {:?}",
                plan.shown,
                self.window.frame.card(&plan.shown)
            ));
            if line == 9 {
                self.verdict
                    .missing
                    .push("repair without a confirmed error".into());
            }
            if runtime {
                self.other_screen(save)?;
            }
            return Ok(());
        };
        let reason = reason
            .lines()
            .filter(|l| l.chars().any(char::is_alphanumeric))
            .take(8)
            .collect::<Vec<_>>()
            .join(" ");
        let path = change.file.to_string_lossy();
        if line != 9
            && (!reason.contains(&*path)
                || !names_line(&reason, location)
                || (runtime && !reason.contains(&change.value(save))))
        {
            self.verdict.wrong.push(format!(
                "expected {path}:{location} and reason, got {reason}"
            ));
        }
        self.machine.sample();
        labels.push(at - trace.saved);
        if runtime {
            self.other_screen(save)?;
        } else {
            thread::sleep(Duration::from_secs(10));
            self.read(&mut trace)?;
        }
        if !runtime {
            self.check_old(&trace);
        }
        if line == 9 {
            let failed = self.window.frame.clone();
            let mut repair = Trace::new(&failed, now()?);
            file.save(&change.value(save))?;
            let expected = Expected::Text(&change.shown(save));
            let screens = std::slice::from_ref(&plan.shown);
            if let Some((time, _)) = self.changed(&mut repair, screens, &expected)? {
                self.machine.sample();
                repairs.push(time);
            }
        }
        Ok(())
    }

    fn other_screen(&mut self, save: usize) -> Result<()> {
        let other = &self.limits.other;
        let other_file = Saved::open(&self.plan.app, other)?;
        let failed = self.window.frame.clone();
        let text = other.shown(save);
        let expected = Expected::Text(&text);
        for name in &other.screens {
            let n = failed
                .exact(name)
                .and_then(|c| c.painted)
                .ok_or_else(|| format!("no exact baseline on {name} during error"))?;
            if expected.in_picture(self.live, n)? {
                return Err(format!("{name} already shows {text}").into());
            }
        }
        let mut edit = Trace::new(&failed, now()?);
        other_file.save(&other.value(save))?;
        if self
            .changed(&mut edit, &other.screens, &expected)?
            .is_some()
        {
            self.verdict.details.push(format!(
                "during runtime error: {text} painted on {:?}",
                other.screens
            ));
        }
        Ok(())
    }

    pub(super) fn check_old(&mut self, trace: &Trace<'_>) {
        let name = &self.plan.shown;
        let card = self.window.frame.complete(name);
        if card.is_none_or(|c| {
            c.condition != "failed"
                || c.painted != trace.baseline.card(name).and_then(|c| c.painted)
        }) || trace
            .changes
            .get(name)
            .is_some_and(|numbers| !numbers.is_empty())
        {
            self.verdict
                .wrong
                .push(format!("{name} did not keep its last picture and error"));
        }
    }
}

//! 8. A runtime failure keeps the last good picture until a repair paints new content.

use super::{Check, Expected, Result, Saved, Trace, now};
use crate::window::Frame;
use std::{thread, time::Duration};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check.errors(8)?;
    if !check.verdict.wrong.is_empty() {
        return Ok(());
    }

    // Prove recovery with a distinct value, so removing the label from the old picture cannot pass.
    let plan = check.plan;
    let change = &check.limits.runtime;
    let fault = Saved::open(&plan.app, change)?;
    let fix = Saved::open(&plan.app, &plan.text)?;
    let base = check.baseline(&[])?;
    let name = &plan.shown;
    let old = base
        .exact(name)
        .and_then(|c| c.painted)
        .ok_or("no picture")?;
    let text = plan.text.shown(super::SAMPLES);
    let expected = Expected::Text(&text);
    if expected.in_picture(check.live, old)? {
        return Err("repair text already present before failure".into());
    }
    let mut trace = Trace::new(&base, now()?);
    let message = change.value(super::SAMPLES);
    fault.save(&message)?;
    let place = format!("{}:{}", change.file.display(), fault.line());
    let start = std::time::Instant::now();
    while trace.failed.is_none() && start.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(50));
        check.read(&mut trace)?;
    }
    if !kept(&check.window.frame, &trace, name, old, &message, &place) {
        check.verdict.wrong.push(format!(
            "expected {message} at {place} over picture {old}, got {:?}",
            check.window.frame.card(name)
        ));
        return Ok(());
    }
    let failed = check.window.frame.clone();
    let mut repair = Trace::new(&failed, now()?);
    // Both edits normally concern the same file. Each Saved writes from the original.
    if change.file != plan.text.file {
        fault.restore()?;
    }
    fix.save(&plan.text.value(super::SAMPLES))?;
    if let Some((ms, _)) = check.changed(&mut repair, std::slice::from_ref(name), &expected)? {
        check.verdict.details.push(format!(
            "{name} kept picture {old} with {message} at {place}, then painted {text} in {ms:.0} ms"
        ));
    }
    Ok(())
}

fn kept(
    frame: &Frame,
    trace: &Trace<'_>,
    name: &str,
    old: u64,
    message: &str,
    place: &str,
) -> bool {
    let Some(card) = frame.complete(name) else {
        return false;
    };
    let reason = card.reason.as_deref().unwrap_or_default();
    card.condition == "failed"
        && card.painted == Some(old)
        && trace.changes.get(name).is_none_or(Vec::is_empty)
        && reason.contains(message)
        && reason
            .split_once(place)
            .is_some_and(|(_, rest)| !rest.starts_with(|c: char| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_replacement_picture_or_different_line_does_not_prove_the_failure() -> Result<()> {
        let mut frame: Frame = serde_json::from_value(json!({
            "atMs": 42, "blank": 0, "waiting": 0, "inexact": 0, "inView": ["a"],
            "pan": [0,0], "zoom": 1, "selection": {"route":"a"},
            "live": [{"screen":"a","condition":"failed","reason":"Error: broken (src/a.ts:12)",
                      "number":7,"painted":7,"paintedAtMs":32}]
        }))?;
        let base = frame.clone();
        let trace = Trace::new(&base, 40.);
        assert!(kept(&frame, &trace, "a", 7, "broken", "src/a.ts:12"));
        assert!(!kept(&frame, &trace, "a", 7, "broken", "src/a.ts:1"));
        frame.live[0].painted = Some(8);
        frame.live[0].number = Some(8);
        assert!(!kept(&frame, &trace, "a", 7, "broken", "src/a.ts:12"));
        Ok(())
    }
}

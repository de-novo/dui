//! 1. Open a clean project with neither a saved run nor a server.

use super::{Check, Frame, Result, WAIT};
use std::{collections::BTreeSet, thread, time::Duration};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    let plan = check
        .plan
        .cold
        .as_ref()
        .ok_or("plan has no cold expectations")?;
    let start = plan.started.ok_or("use --dui and --app for a cold start")?;
    let frame = source_map(check)?;
    check.verdict.details.push(format!(
        "{} source cards painted without a build or server in {:.2?}",
        frame.live.len(),
        start.elapsed()
    ));
    check.verdict.wrong.extend(problems(&frame, &plan.screens));
    check.verdict.missing.push(
        "A ready card and a build warning do not establish visible source content or a meaningful explanation for each missing value.".into(),
    );
    Ok(())
}

/// Do not select, filter or pan. The initial map itself must paint every source card.
pub(super) fn source_map(check: &mut Check<'_>) -> Result<Frame> {
    let plan = check
        .plan
        .cold
        .as_ref()
        .ok_or("plan has no cold expectations")?;
    let start = plan.started.ok_or("use --dui and --app for a cold start")?;
    if plan.screens.is_empty() {
        return Err("the plan must name the expected source screens".into());
    }
    loop {
        check.window.drain(|_| {})?;
        let frame = &check.window.frame;
        if !frame.live.is_empty() && frame.waiting == 0 && frame.blank == 0 && frame.inexact == 0 {
            return Ok(frame.clone());
        }
        if start.elapsed() > WAIT {
            check.verdict.wrong.push(format!(
                "source map did not finish: {} reported, {} blank, {} waiting",
                frame.live.len(),
                frame.blank,
                frame.waiting
            ));
            return Err("no complete source map".into());
        }
        thread::sleep(Duration::from_millis(75));
    }
}

fn problems(frame: &Frame, screens: &[String]) -> Vec<String> {
    let expected: BTreeSet<_> = screens.iter().collect();
    let seen: BTreeSet<_> = frame.in_view.iter().collect();
    let reported: BTreeSet<_> = frame.live.iter().map(|card| &card.screen).collect();
    let mut wrong = Vec::new();
    if expected != seen || expected != reported || frame.live.len() != expected.len() {
        wrong.push(format!(
            "expected {expected:?}, saw {seen:?}, reported {reported:?}"
        ));
    }
    for card in &frame.live {
        if card.condition != "unstyled"
            || card.number.is_some()
            || card.painted.is_some()
            || !card
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("build"))
        {
            wrong.push(format!(
                "{} lacks a missing-build warning on its source picture: {:?}",
                card.screen, card.condition
            ));
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::{Frame, problems};
    use serde_json::json;

    #[test]
    fn an_unlabelled_picture_or_a_missing_screen_fails() {
        let mut frame: Frame = serde_json::from_value(json!({
            "atMs":1, "blank":0,"waiting":0,"inexact":0, "inView":["a"],
            "live":[{"screen":"a","condition":"current"}],
            "pan":[0,0],"zoom":1,"selection":null
        }))
        .expect("frame");
        assert!(!problems(&frame, &["a".into()]).is_empty());
        frame.live[0].condition = "unstyled".into();
        frame.live[0].reason = Some("a.css needs a build".into());
        assert!(problems(&frame, &["a".into()]).is_empty());
        assert!(!problems(&frame, &["a".into(), "b".into()]).is_empty());
    }
}

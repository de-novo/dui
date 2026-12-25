//! 2. The developer starts the server after the source map is visible.
//!
//! Only the existing GPUI window can drive discovery. No selection or API polling helps it.

use super::{Check, Frame, Result, WAIT, line_01};
use crate::start::Started;
use serde_json::Value;
use std::{
    thread,
    time::{Duration, Instant},
};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    let source = line_01::source_map(check)?;
    let plan = check.plan.cold.as_ref().ok_or("no cold expectations")?;
    if source.live.iter().any(|c| c.number.is_some()) {
        return Err("a server already supplied a picture before it was started".into());
    }
    check.verdict.missing.push(format!(
        "Only the heading on {} is checked for text and computed size. Appearance across all {} routes has not been compared with the running app.",
        check.plan.shown, plan.screens.len()
    ));
    let started = Instant::now();
    let _server = Started::late_server(check.plan)?;
    let mut first = None;
    let mut frames = 0;
    let mut gap = transition_gap(&source, &plan.screens);
    loop {
        // Every reported frame matters, including the ones between two polls.
        check.window.drain(|frame| {
            frames += 1;
            if gap.is_none() {
                gap = transition_gap(frame, &plan.screens);
            }
            if first.is_none() && frame.live.iter().any(|c| c.painted.is_some()) {
                first = Some(started.elapsed());
            }
        })?;
        let frame = &check.window.frame;
        let pending = pending(frame, &plan.screens);
        if pending.is_empty() {
            if let Some(problem) = gap {
                check.verdict.wrong.push(problem);
            } else {
                check.verdict.details.push(format!(
                    "{frames} frames checked, each source warning lasted through the last frame before its first server paint"
                ));
            }
            check.verdict.details.push(format!(
                "first server picture after {:.2?}, all {} painted after {:.2?}",
                first.ok_or("no server paint")?,
                plan.screens.len(),
                started.elapsed()
            ));
            break;
        }
        if started.elapsed() > WAIT {
            check.verdict.wrong.extend(gap);
            check
                .verdict
                .wrong
                .push(format!("no exact server picture for {pending:?}"));
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    // Check the content of the actual numbered paint, not an unrelated freshly fetched page.
    let card = check
        .window
        .frame
        .exact(&check.plan.shown)
        .ok_or("shown screen missing")?;
    let number = card.painted.ok_or("no painted number")?;
    let text = check
        .live
        .sent(number)?
        .ok_or("painted model was replaced")?;
    let model = dui_core::source_model::unshare_styles(serde_json::from_str(&text)?)?;
    let tag = &check.limits.heading;
    let components = model["components"].as_array().ok_or("missing components")?;
    if !components
        .iter()
        .any(|component| heading(&component["root"], tag, &plan.text, plan.heading_px))
    {
        check.verdict.wrong.push(format!(
            "picture {number} lacks {tag} {:?} with a computed font size of {} px",
            plan.text, plan.heading_px
        ));
    } else {
        check.verdict.details.push(format!(
            "picture {number}: {:?} at {} px",
            plan.text, plan.heading_px
        ));
    }
    Ok(())
}

/// Layout can already have a number while the source card is still on the window.
fn transition_gap(frame: &Frame, screens: &[String]) -> Option<String> {
    if frame.blank != 0 || frame.waiting != 0 {
        return Some(format!(
            "discovery left {} blank and {} waiting",
            frame.blank, frame.waiting
        ));
    }
    for name in screens {
        let Some(card) = frame.card(name).filter(|_| frame.in_view.contains(name)) else {
            return Some(format!("{name} left the map during discovery"));
        };
        if card.painted.is_none()
            && (card.condition != "unstyled"
                || !card.reason.as_deref().is_some_and(|r| r.contains("build")))
        {
            return Some(format!(
                "{name} lost its build warning before its first paint at {} ms ({})",
                frame.at_ms, card.condition
            ));
        }
    }
    None
}

/// Read the computed size of the heading itself. A source class, unused rule or a
/// matching number on a different element is not evidence of styled content.
fn heading(node: &Value, tag: &str, text: &str, px: f64) -> bool {
    let children = || node["children"].as_array().into_iter().flatten();
    if node["kind"] == "element" && node["tag"] == tag {
        let size = node["style"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|rule| rule["property"] == "fontSize" && rule["when"].is_null());
        let matches =
            size.is_some_and(|rule| rule["fontSizeEvidence"]["computedPx"].as_f64() == Some(px));
        if matches
            && children().any(|child| {
                child["kind"] == "text"
                    && child["parts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|part| part["kind"] == "literal" && part["value"] == text)
            })
        {
            return true;
        }
    }
    children().any(|child| heading(child, tag, text, px))
}

fn pending<'a>(frame: &Frame, screens: &'a [String]) -> Vec<&'a String> {
    screens
        .iter()
        .filter(|name| frame.exact(name).is_none())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Frame, pending};
    use serde_json::json;

    #[test]
    fn the_computed_size_must_belong_to_the_named_heading() {
        let node = json!({"kind":"element","tag":"h1","style":[
            {"property":"fontSize","value":{"kind":"length","unit":"rem","value":1.5},
            "fontSizeEvidence":{"computedPx":24}}],
            "children":[{"kind":"text","parts":[{"kind":"literal","value":"Settings"}]}]});
        assert!(super::heading(&node, "h1", "Settings", 24.0));
        assert!(!super::heading(&node, "h1", "Users", 24.0));
        assert!(!super::heading(&node, "h1", "Settings", 1.5));
    }

    #[test]
    fn a_complete_replacement_does_not_excuse_a_gap_beforehand() {
        let mut frame: Frame = serde_json::from_value(json!({
            "atMs":1,"blank":0,"waiting":0,"inexact":0,"inView":["a","b"],
            "live":[{"screen":"a","condition":"unstyled","reason":"needs a build","number":2},
                    {"screen":"b","condition":"current","number":1,"painted":1,"paintedAtMs":1}],
            "pan":[0,0],"zoom":1,"selection":null
        }))
        .expect("frame");
        let screens = ["a".to_owned(), "b".to_owned()];
        let gap = |frame: &Frame| super::transition_gap(frame, &screens);
        assert!(gap(&frame).is_none());
        frame.blank = 1;
        assert!(gap(&frame).is_some());
        frame.blank = 0;
        frame.live[0].condition = "current".into();
        assert!(gap(&frame).is_some());
        frame.live[0].painted = Some(2);
        frame.live[0].painted_at_ms = Some(2.);
        assert!(gap(&frame).is_none());
    }

    #[test]
    fn receiving_a_new_number_is_not_a_paint() {
        let mut frame: Frame = serde_json::from_value(json!({
            "atMs":1, "blank":0,"waiting":0,"inexact":0, "inView":["a"],
            "live":[{"screen":"a","condition":"current","number":2,"painted":1,"paintedAtMs":1}],
            "pan":[0,0],"zoom":1,"selection":null
        }))
        .expect("frame");
        let expected = ["a".to_owned()];
        assert_eq!(pending(&frame, &expected).len(), 1);
        frame.live[0].painted = Some(2);
        assert!(pending(&frame, &expected).is_empty());
    }
}

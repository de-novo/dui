//! One functional round trip. No timing verdict or repeated samples.
use super::{
    Check, Expected, Frame, Live, Machine, Plan, Result, Saved, Trace, Verdict, Window, now,
};
use std::{
    thread,
    time::{Duration, Instant},
};

pub fn run(plan: &Plan) -> Result<()> {
    let shown = &plan.shown;
    let change = &plan.text;
    if change.values.is_empty() || change.shown(0) == change.shown(1) {
        return Err("saves need two distinct text markers".into());
    }
    let mut check = Check {
        plan,
        live: &mut Live::new(&plan.viewer, plan)?,
        window: &mut Window::open(plan)?,
        limits: plan.seen.as_ref().ok_or("missing seen plan")?,
        verdict: &mut Verdict::default(),
        machine: &mut Machine::new(),
    };
    let file = Saved::open(&plan.app, change)?;
    let baseline = check.baseline(&[])?;
    let initial = baseline
        .exact(shown)
        .and_then(|c| c.painted)
        .ok_or("no initial picture")?;
    for index in 0..2 {
        if Expected::Text(&change.shown(index)).in_picture(check.live, initial)? {
            return Err("marker already present before saving".into());
        }
    }
    println!("{shown} initial picture {initial}");
    check.save_marker(&file, &baseline, 0)?;
    let good = check.window.frame.clone();
    let mut failure = Trace::new(&good, now()?);
    file.break_syntax()?;
    let started = Instant::now();
    while failure.failed.is_none() && started.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(50));
        check.read(&mut failure)?;
    }
    let (_, reason) = failure
        .failed
        .as_ref()
        .ok_or("no painted failure before repair")?;
    if !reason.contains(change.file.to_str().ok_or("invalid file name")?) {
        return Err(format!("unexpected error: {reason}").into());
    }
    check.check_old(&failure);
    check.clean_trace()?;
    let failed = check.window.frame.clone();
    println!(
        "failed on {} with picture {:?} retained",
        change.file.display(),
        failed.complete(shown).and_then(|c| c.painted)
    );
    check.save_marker(&file, &failed, 1)
}

impl Check<'_> {
    fn clean_trace(&self) -> Result<()> {
        if !self.verdict.wrong.is_empty() {
            return Err(self.verdict.wrong.join(", ").into());
        }
        Ok(())
    }

    fn save_marker(&mut self, file: &Saved<'_>, base: &Frame, index: usize) -> Result<()> {
        let shown = &self.plan.shown;
        let change = &self.plan.text;
        let text = change.shown(index);
        let mut trace = Trace::new(base, now()?);
        file.save(&change.value(index))?;
        let times = self.changed(
            &mut trace,
            std::slice::from_ref(shown),
            &Expected::Text(&text),
        )?;
        self.clean_trace()?;
        let (elapsed, _) = times.ok_or("no latest picture")?;
        let frame = &self.window.frame;
        let number = single_paint(&trace, frame, shown)?;
        if Expected::Text(&change.shown(1 - index)).in_picture(self.live, number)? {
            return Err("paint contains the wrong save".into());
        }
        self.live.hear()?;
        if !self
            .live
            .screens
            .get(shown)
            .is_some_and(|s| s.condition == "current" && s.number == Some(number))
        {
            return Err("paint no longer matches latest server picture".into());
        }
        println!(
            "{shown} picture {number} shows {text:?}, wrong marker rejected, shown and last affected {elapsed} ms"
        );
        Ok(())
    }
}

fn single_paint(trace: &Trace<'_>, frame: &Frame, shown: &str) -> Result<u64> {
    let (number, _) = trace.paint(frame, shown).ok_or("no exact paint")?;
    let old = trace
        .baseline
        .complete(shown)
        .and_then(|c| c.paint_sequence)
        .ok_or("missing baseline sequence")?;
    let new = frame
        .exact(shown)
        .and_then(|c| c.paint_sequence)
        .ok_or("missing paint sequence")?;
    if new.checked_sub(old) != Some(1)
        || trace.changes.get(shown).map(Vec::as_slice) != Some(&[number][..])
        || trace.failed.is_some()
    {
        return Err(format!(
            "unexpected paints between sequences {old} and {new}: {:?}",
            trace.changes.get(shown)
        )
        .into());
    }
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(number: u64, sequence: Option<u64>, condition: &str) -> Frame {
        serde_json::from_value(json!({
            "atMs":20,"blank":0,"waiting":0,"inexact":0,"inView":["a"],
            "pan":[0,0],"zoom":1,"selection":{"route":"a"},
            "live":[{"screen":"a","condition":condition,"number":number,
            "painted":number,"paintedAtMs":19,"paintSequence":sequence}]
        }))
        .expect("viewer report")
    }

    #[test]
    fn repair_requires_a_new_complete_picture_after_the_failure() {
        let old = frame(12, Some(4), "failed");
        for (number, sequence, condition, passes) in [
            (12, Some(4), "current", false),
            (15, Some(5), "failed", false),
            (15, None, "current", false),
            (15, Some(6), "current", false),
            (15, Some(5), "current", true),
        ] {
            let next = frame(number, sequence, condition);
            let mut trace = Trace::new(&old, 18.);
            trace.observe(&next, "a");
            assert_eq!(single_paint(&trace, &next, "a").is_ok(), passes);
        }
    }

    #[test]
    fn an_intervening_wrong_picture_cannot_be_hidden_by_the_latest_one() {
        let old = frame(3, Some(1), "current");
        let mut trace = Trace::new(&old, 18.);
        trace.observe(&frame(4, Some(2), "current"), "a");
        let last = frame(7, Some(3), "current");
        trace.observe(&last, "a");
        assert!(single_paint(&trace, &last, "a").is_err());
    }
}

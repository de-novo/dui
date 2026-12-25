//! Evidence between a save and the first complete paint, including frames that disappeared
//! before the next request to the server. The viewer's clock is Date.now (Unix milliseconds).

use crate::window::Frame;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy)]
pub struct Paint {
    pub at: f64,
    pub began: Option<f64>,
}

pub struct Trace<'a> {
    pub baseline: &'a Frame,
    pub saved: f64,
    watch: f64,
    pub wrong: BTreeSet<String>,
    pub changes: BTreeMap<String, Vec<u64>>,
    pub first: BTreeMap<(String, u64), Paint>,
    pub failed: Option<(f64, String)>,
    pub unmarked: bool,
    pub restart: bool,
}

impl<'a> Trace<'a> {
    pub fn new(baseline: &'a Frame, saved: f64) -> Self {
        Self {
            baseline,
            saved,
            watch: saved,
            wrong: BTreeSet::new(),
            changes: BTreeMap::new(),
            first: BTreeMap::new(),
            failed: None,
            unmarked: false,
            restart: false,
        }
    }

    pub fn observe(&mut self, frame: &Frame, shown: &str) {
        if frame.at_ms < self.watch {
            return;
        }
        if frame.blank != 0 || frame.waiting != 0 {
            self.wrong
                .insert(format!("blank or waiting in {:?}", frame.in_view));
        }
        if frame.pan != self.baseline.pan || frame.zoom != self.baseline.zoom {
            self.wrong.insert("map moved".into());
        }
        if frame.selection["route"] != self.baseline.selection["route"]
            || frame.state != self.baseline.state
        {
            self.wrong.insert("chosen screen or state changed".into());
        }
        for name in &self.baseline.in_view {
            let Some(old) = self.baseline.complete(name) else {
                continue;
            };
            let Some(card) = frame.card(name).filter(|_| frame.in_view.contains(name)) else {
                self.wrong.insert(format!("{name} disappeared"));
                continue;
            };
            let Some(number) = card.painted else {
                self.wrong.insert(format!("{name} lost its picture"));
                continue;
            };
            if name == shown {
                if card.condition == "failed" && old.condition != "failed" {
                    self.failed
                        .get_or_insert((frame.at_ms, card.reason.clone().unwrap_or_default()));
                } else if self.failed.is_some() {
                    self.wrong.insert("error disappeared before repair".into());
                }
                if card
                    .reason
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().contains("restart needed"))
                {
                    self.restart = true;
                }
                // LiveNotice::Loading also covers a newer model with the old paint.
                if card.condition == "current"
                    && card.number == card.painted
                    && card.painted == old.painted
                    && frame.at_ms - self.saved > 1000.
                {
                    self.unmarked = true;
                }
            }
            let numbers = self.changes.entry(name.clone()).or_default();
            if numbers.last().copied().or(old.painted) != Some(number) {
                numbers.push(number);
            }
            if Some(number) != old.painted
                && let Some(at) = card.painted_at_ms
                && card.number == Some(number)
            {
                let began = card.times.as_ref().and_then(|times| times.began());
                self.first
                    .entry((name.clone(), number))
                    .or_insert(Paint { at, began });
            }
        }
    }

    /// Inexact frames can show the old picture. Only a later, exact report can confirm the
    /// timestamp of a complete picture. A timestamp from a previous save cannot do so.
    pub fn paint(&self, frame: &Frame, screen: &str) -> Option<(u64, f64)> {
        let card = frame.exact(screen)?;
        let number = card.painted?;
        if self.baseline.complete(screen)?.painted == Some(number) {
            return None;
        }
        let at = self.first.get(&(screen.to_owned(), number))?.at;
        (at >= self.saved && at <= frame.at_ms).then_some((number, at - self.saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(number: u64, painted: u64, at: f64) -> Frame {
        serde_json::from_value(json!({"atMs":at,"blank":0,"waiting":0,"inexact":0,"inView":["a"],"pan":[0.,0.],"zoom":1.,"selection":{"route":"a"},
            "live":[{"screen":"a","condition":"current","number":number,"painted":painted,"paintedAtMs":at}]})).expect("report")
    }

    #[test]
    fn delivery_stale_time_or_an_inexact_paint_never_suffices() {
        let old = frame(1, 1, 1.);
        let mut trace = Trace::new(&old, 5.);
        for mut sample in [frame(2, 1, 6.), frame(2, 2, 7.)] {
            if sample.live[0].painted == Some(2) {
                sample.live[0].painted_at_ms = Some(3.);
            }
            trace.observe(&sample, "a");
            assert!(trace.paint(&sample, "a").is_none());
        }
        let mut partial = frame(3, 3, 8.);
        partial.inexact = 1;
        trace.observe(&partial, "a");
        assert!(trace.paint(&partial, "a").is_none());
        let final_frame = frame(3, 3, 10.);
        trace.observe(&final_frame, "a");
        assert_eq!(trace.paint(&final_frame, "a"), Some((3, 3.)));
    }

    #[test]
    fn a_loaded_model_waiting_to_paint_has_the_old_picture_notice() {
        let old = frame(1, 1, 1.);
        let mut trace = Trace::new(&old, 5.);
        trace.observe(&frame(2, 1, 1020.), "a");
        assert!(!trace.unmarked);
        trace.observe(&frame(1, 1, 1030.), "a");
        assert!(trace.unmarked);
    }

    #[test]
    fn the_last_frame_cannot_hide_a_blank_or_an_intermediate_paint() {
        let old = frame(1, 1, 1.);
        let mut trace = Trace::new(&old, 2.);
        let mut blank = frame(2, 1, 3.);
        blank.blank = 1;
        for sample in [blank, frame(2, 2, 4.), frame(3, 3, 5.)] {
            trace.observe(&sample, "a");
        }
        assert!(!trace.wrong.is_empty());
        assert_eq!(trace.changes["a"], [2, 3]);
    }
}

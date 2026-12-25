//! Follow the content of each paint, not the order of server picture numbers.

use super::{BURST, Change, Check, Expected, REST, Result, Trace, WAIT};
use crate::paint::Paint;
use std::{
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Order {
    previous: Option<usize>,
    exception: Option<u64>,
}

impl Order {
    /// One last picture already being made may finish after the last save.
    fn accept(
        &mut self,
        saved: f64,
        number: u64,
        paint: Paint,
        content: usize,
    ) -> Result<Option<String>> {
        let previous = self.previous.replace(content);
        let problem = if previous == Some(BURST - 1) {
            Some("another picture after the final content")
        } else if previous.is_some_and(|old| old > content) {
            Some("older content after newer content")
        } else if content != BURST - 1 && paint.at >= saved {
            let began = paint.began.ok_or("missing start of preparation")?;
            if began < saved && self.exception.is_none() {
                self.exception = Some(number);
                None
            } else {
                Some("stale picture after the final save")
            }
        } else {
            None
        };
        Ok(problem.map(|message| format!("{message}: picture {number}, save {}", content + 1)))
    }
}

impl Check<'_> {
    pub(super) fn burst(
        &mut self,
        trace: &mut Trace<'_>,
        change: &Change,
        sample: usize,
    ) -> Result<Option<f64>> {
        let name = &self.plan.shown;
        let values: Vec<_> = (0..BURST)
            .map(|i| change.shown(sample * BURST + i))
            .collect();
        if values
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != BURST
        {
            return Err("the burst needs distinct text for each save".into());
        }
        let mut order = Order::default();
        let mut count = 0;
        let started = Instant::now();
        let mut last = None;
        let mut rest = None;
        loop {
            self.read(trace)?;
            let numbers = trace
                .changes
                .get(name)
                .map(Vec::as_slice)
                .unwrap_or_default();
            for &number in &numbers[count..] {
                count += 1;
                let model = self.window.model(number).map_err(|err| {
                    format!(
                        "burst {}, paint {count}, picture {number}: {err}",
                        sample + 1
                    )
                })?;
                let Some(content) = values
                    .iter()
                    .position(|value| Expected::Text(value).matches(&model))
                else {
                    self.verdict
                        .wrong
                        .push(format!("picture {number} has none of the saved values"));
                    continue;
                };
                let paint = trace
                    .first
                    .get(&(name.clone(), number))
                    .ok_or("missing paint time")?;
                if let Some(problem) = order.accept(trace.saved, number, *paint, content)? {
                    self.verdict.wrong.push(problem);
                }
            }
            if last.is_none()
                && order.previous == Some(BURST - 1)
                && let Some((number, time)) = trace.paint(&self.window.frame, name)
            {
                last = Some((number, time));
                self.live.hear()?;
                rest = Some((Instant::now(), self.live.pictures.len()));
            }
            if let Some((since, heard)) = rest
                && since.elapsed() >= REST
            {
                self.live.hear()?;
                if self.live.pictures[heard..]
                    .iter()
                    .any(|(screen, _)| screen == name)
                    || self.live.screens.get(name).and_then(|s| s.number) != last.map(|p| p.0)
                    || self.window.frame.exact(name).is_none()
                {
                    self.verdict
                        .wrong
                        .push("pictures still arriving after the final content".into());
                }
                break;
            }
            if started.elapsed() > WAIT {
                self.verdict
                    .wrong
                    .push(format!("no stable exact paint of {:?}", values.last()));
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.verdict.details.push(format!(
            "burst {}: {count} paints, in flight at last save {}, final picture {}",
            sample + 1,
            order
                .exception
                .map_or_else(|| "none".to_owned(), |n| n.to_string()),
            last.map_or_else(|| "missing".to_owned(), |(n, _)| n.to_string())
        ));
        Ok(last.map(|p| p.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_one_in_flight_are_allowed_but_a_later_stale_picture_is_not() -> Result<()> {
        if values
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != BURST
        {
            return Err("the burst needs distinct text for each save".into());
        }
        let mut order = Order::default();
        let mut check = |n, at, began, index| {
            order.accept(
                100.,
                n,
                Paint {
                    at,
                    began: Some(began),
                },
                index,
            )
        };
        assert!(check(12, 50., 25., 3)?.is_none());
        assert!(check(19, 104., 75., 8)?.is_none());
        assert!(check(22, 108., 95., 10)?.is_some());
        assert!(check(23, 110., 105., 11)?.is_some());
        assert!(check(26, 115., 111., 19)?.is_none());
        assert!(check(28, 120., 116., 19)?.is_some());
        Ok(())
    }

    #[test]
    fn a_regression_during_typing_is_wrong_even_with_increasing_picture_numbers() -> Result<()> {
        if values
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != BURST
        {
            return Err("the burst needs distinct text for each save".into());
        }
        let mut order = Order::default();
        let paint = Paint {
            at: 12.,
            began: Some(8.),
        };
        assert!(order.accept(50., 1, paint, 6)?.is_none());
        assert!(order.accept(50., 2, paint, 4)?.is_some());
        Ok(())
    }
}

//! The first picture of every screen: how long it waited for its turn, and how long it took.

use crate::live::{Live, Screen};
use std::{collections::BTreeMap, fmt::Write as _, time::Duration};

/// The steps that follow one another from the start of a load to its picture. The other times of
/// a report lie within these.
const IN_TURN: [&str; 5] = ["loadMs", "restyleMs", "convertMs", "expandMs", "fileMs"];

/// One load, in seconds since the viewer asked for the first time.
#[derive(Clone, Copy)]
pub struct Load {
    start: f64,
    end: f64,
}

impl Load {
    pub fn of(screen: &Screen, asked: Duration) -> Option<Self> {
        let work: f64 = IN_TURN
            .iter()
            .filter_map(|step| screen.steps.get(*step))
            .sum();
        let end = screen.made? / 1000.0 - asked.as_secs_f64();
        Some(Self {
            start: end - work / 1000.0,
            end,
        })
    }

    /// When its turn came, in seconds since the viewer asked.
    pub fn start(self) -> f64 {
        self.start
    }

    fn work(self) -> f64 {
        self.end - self.start
    }
}

/// Every load by its start. `asked` is the time of day when the viewer asked first.
pub fn loads(live: &Live, asked: Duration) -> String {
    let mut loads: Vec<_> = live
        .screens
        .iter()
        .filter_map(|(name, screen)| Some((name, screen, Load::of(screen, asked)?)))
        .collect();
    loads.sort_by(|(.., one), (.., other)| one.start.total_cmp(&other.start));
    let mut said = String::from("first pictures (waited in turn, then worked):");
    for (name, screen, load) in &loads {
        let (start, work, end) = (load.start, load.work(), load.end);
        let steps = in_turn(&screen.steps);
        // Writing into a text does not fail.
        let _ = write!(
            said,
            "\n  {name} waited {start:.1} s, worked {work:.1} s, there at {end:.1} s ({steps})"
        );
    }
    let work: Vec<_> = loads.iter().map(|(.., load)| *load).collect();
    let _ = write!(said, "\n  {}", together(&work));
    said
}

fn in_turn(steps: &BTreeMap<String, f64>) -> String {
    let known = IN_TURN
        .iter()
        .filter_map(|step| Some(format!("{step} {:.0}", steps.get(*step)?)));
    known.collect::<Vec<_>>().join(", ")
}

/// The sum of all work, and how many loads ran at once.
fn together(loads: &[Load]) -> String {
    let work: f64 = loads.iter().map(|load| load.work()).sum();
    format!(
        "{work:.1} s of work in {} loads, at most {} at once",
        loads.len(),
        most_at_once(loads)
    )
}

pub fn most_at_once(loads: &[Load]) -> usize {
    let running = loads.iter().map(|one| {
        let runs = |other: &&Load| other.start <= one.start && one.start < other.end;
        loads.iter().filter(runs).count()
    });
    running.max().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_waits_until_its_steps_begin() {
        let steps = [
            ("loadMs", 1500.0),
            ("expandMs", 400.0),
            ("fileMs", 100.0),
            ("cpuMs", 900.0),
        ];
        let screen = Screen {
            made: Some(15_000.0),
            steps: steps.map(|(step, time)| (step.to_owned(), time)).into(),
            ..Screen::default()
        };
        let load = Load::of(&screen, Duration::from_secs(10)).expect("a load");
        assert!((load.start - 3.0).abs() < 1e-9 && (load.end - 5.0).abs() < 1e-9);
    }

    #[test]
    fn loads_at_once_overlap() {
        let load = |start, end| Load { start, end };
        let said = together(&[load(0.0, 2.0), load(1.0, 3.0), load(3.0, 4.0)]);
        assert_eq!(said, "5.0 s of work in 3 loads, at most 2 at once");
    }
}

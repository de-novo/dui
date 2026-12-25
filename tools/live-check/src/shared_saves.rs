//! What a save of a shared component takes on each screen that shows it: waiting for its turn, the
//! page, and each step of dui.

use crate::{
    checks::{Found, settled, shows},
    first::Load,
    live::Live,
    plan::{Change, Plan},
    saved::Saved,
};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    time::{Duration, Instant, SystemTime},
};

const SAVES: usize = 5;

/// What one screen took for each save, by the name of the step, in milliseconds.
type Steps = BTreeMap<String, Vec<f64>>;

/// Saves every shared component of the plan several times, one save after the other is done.
pub fn saves(plan: &Plan, live: &mut Live) -> Found {
    let mut said = String::new();
    for change in [Some(&plan.shared), plan.common.as_ref()]
        .into_iter()
        .flatten()
    {
        said += &saves_of(change, plan, live)?;
    }
    Ok(said)
}

fn saves_of(change: &Change, plan: &Plan, live: &mut Live) -> Found {
    let mut screens: BTreeMap<String, Steps> = BTreeMap::new();
    let (mut shown, mut last, mut at_once) = (Vec::new(), Vec::new(), Vec::new());
    let file = Saved::open(&plan.app, change)?;
    for save in 0..SAVES {
        settled(live)?;
        let numbers: BTreeMap<_, _> = (live.screens.iter())
            .map(|(name, screen)| (name.clone(), screen.number))
            .collect();
        let started = Instant::now();
        let saved = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
        // A value that the pages never had, so that no picture can be there already.
        file.save(&change.value(save + 1))?;
        shows(live, &plan.shown, &change.shown(save + 1))?;
        for screen in &change.screens {
            shows(live, screen, &change.shown(save + 1))?;
        }
        settled(live)?;
        let mut loads = Vec::new();
        for (name, screen) in &live.screens {
            if numbers.get(name) == Some(&screen.number) {
                continue;
            }
            let (Some(load), Some(heard)) = (Load::of(screen, saved), screen.heard) else {
                continue;
            };
            let there = heard.duration_since(started).as_secs_f64() * 1000.0;
            if *name == plan.shown {
                shown.push(there);
            }
            let steps = screens.entry(name.clone()).or_default();
            let mut note = |step: &str, time| steps.entry(step.to_owned()).or_default().push(time);
            note("there", there);
            note("waited", load.start() * 1000.0);
            for (step, time) in &screen.steps {
                note(step, *time);
            }
            loads.push((name != &plan.shown, load, there));
        }
        last.extend(loads.iter().map(|(.., there)| *there).reduce(f64::max));
        let others: Vec<_> = (loads.iter())
            .filter_map(|(is_other, load, _)| is_other.then_some(*load))
            .collect();
        at_once.push(crate::first::most_at_once(&others));
    }
    let file = change.file.display();
    let mut said = format!(
        "\n {file}: {SAVES} saves, {} screens drawn; the shown one {}, the last one {}; of the others at most {at_once:?} at once",
        screens.len(),
        middle_and_slowest(&mut shown),
        middle_and_slowest(&mut last),
    );
    for (name, steps) in &mut screens {
        // Writing into a text does not fail.
        let _ = write!(said, "\n  {name}");
        for (step, times) in steps {
            let _ = write!(said, "; {step} {}", middle_and_slowest(times));
        }
    }
    Ok(said)
}

fn middle_and_slowest(times: &mut [f64]) -> String {
    times.sort_by(f64::total_cmp);
    match (times.get(times.len() / 2), times.last()) {
        (Some(middle), Some(slowest)) => {
            let seconds = |time: &f64| Duration::from_secs_f64(time.max(0.0) / 1000.0);
            format!("{:.2?}/{:.2?}", seconds(middle), seconds(slowest))
        }
        (None, _) | (_, None) => "never".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::middle_and_slowest;

    #[test]
    fn times_say_their_middle_and_the_slowest() {
        assert_eq!(
            middle_and_slowest(&mut [3000.0, 1000.0, 2500.0]),
            "2.50s/3.00s"
        );
        assert_eq!(middle_and_slowest(&mut []), "never");
    }
}

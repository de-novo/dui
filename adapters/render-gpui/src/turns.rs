//! Paints one card in the time of several frames. The steps of a card take turns: a run
//! passes over those of the runs before it, paints on until its time is up, and leaves the
//! rest to the next run. Every run meets the same steps in the same order.

use std::{cell::RefCell, collections::BTreeSet};
use web_time::Instant;

/// How far the runs of a card have come.
#[derive(Default)]
pub(crate) struct Progress {
    done: usize,
    /// The groups that could not be painted as one, so that their own steps follow them.
    parted: BTreeSet<usize>,
}

struct Run {
    until: Instant,
    progress: Progress,
    first: usize,
    next: usize,
    /// A step was left to the next run, and so are all after it.
    over: bool,
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

enum Turn {
    /// No card is painted in runs, or the step is part of one that is being painted.
    Free,
    Now(usize),
    Done(usize),
    Later,
}

fn turn() -> Turn {
    RUN.with_borrow_mut(|run| {
        let Some(run) = run else {
            return Turn::Free;
        };
        let at = run.next;
        run.next += 1;
        if at < run.progress.done {
            return Turn::Done(at);
        }
        // One step at least, so that a card gets ready however slow it is.
        run.over |= at > run.first && Instant::now() >= run.until;
        if run.over {
            return Turn::Later;
        }
        run.progress.done = at + 1;
        Turn::Now(at)
    })
}

/// Runs `paint`, whose own steps belong to the step it paints.
fn alone<R>(paint: impl FnOnce() -> R) -> R {
    let run = RUN.take();
    let result = paint();
    RUN.set(run);
    result
}

/// Paints a step when its turn has come.
pub(crate) fn step(paint: impl FnOnce()) {
    match turn() {
        Turn::Free => paint(),
        Turn::Now(_) => {
            let _span = crate::pen::span::span("t.now");
            alone(paint)
        }
        Turn::Done(_) | Turn::Later => {}
    }
}

/// Paints a group as one step. `paint` tells whether it could; if not, the steps in the group
/// come next. Returns whether there is nothing left to do for the group in this run.
pub(crate) fn group(paint: impl FnOnce() -> bool) -> bool {
    match turn() {
        Turn::Free => paint(),
        Turn::Now(at) => {
            let painted = alone(paint);
            if !painted {
                RUN.with_borrow_mut(|run| run.as_mut().map(|run| run.progress.parted.insert(at)));
            }
            painted
        }
        Turn::Done(at) => RUN.with_borrow(|run| {
            !run.as_ref()
                .is_some_and(|run| run.progress.parted.contains(&at))
        }),
        Turn::Later => true,
    }
}

/// Runs `paint` until its time is up. Returns whether all steps are painted.
pub(crate) fn run(progress: &mut Progress, until: Instant, paint: impl FnOnce()) -> bool {
    let progress_now = std::mem::take(progress);
    let first = progress_now.done;
    let outer = RUN.replace(Some(Run {
        until,
        progress: progress_now,
        first,
        next: 0,
        over: false,
    }));
    paint();
    let run = RUN.replace(outer);
    run.is_none_or(|run| {
        *progress = run.progress;
        !run.over
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Five steps, of which 1 is a group that cannot be painted as one and holds 2 and 3.
    fn card(painted: &mut Vec<&'static str>) {
        step(|| painted.push("a"));
        if !group(|| false) {
            step(|| painted.push("b"));
            step(|| {
                // Steps inside a step are part of it.
                step(|| painted.push("c"));
                step(|| painted.push("d"));
            });
        }
        assert!(group(|| {
            painted.push("e");
            true
        }));
    }

    #[test]
    fn runs_without_time_paint_one_step_each_and_none_twice() {
        let mut progress = Progress::default();
        let mut painted = Vec::new();
        let mut runs = 1;
        while !run(&mut progress, Instant::now(), || card(&mut painted)) {
            runs += 1;
        }
        assert_eq!((painted.concat().as_str(), runs), ("abcde", 5));
    }

    #[test]
    fn a_run_with_time_paints_all() {
        let mut painted = Vec::new();
        let until = Instant::now() + Duration::from_secs(600);
        assert!(run(&mut Progress::default(), until, || card(&mut painted)));
        assert_eq!(painted.concat(), "abcde");
        painted.clear();
        card(&mut painted);
        assert_eq!(painted.concat(), "abcde");
    }
}

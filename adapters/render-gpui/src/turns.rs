//! Paints one card in the time of several frames. The steps of a card take turns: a run goes
//! straight to the step the run before it stopped at, paints on until its time is up, and
//! leaves the rest to the next run.
//!
//! The way to that step is a trail: the place in each list of steps that is open, and in
//! between what the groups on the way answered. Every run must find the same lists and ask the
//! same groups in the same order.

use std::cell::RefCell;
use web_time::Instant;

/// How far the runs of a card have come.
#[derive(Default)]
pub(crate) struct Progress {
    trail: Vec<usize>,
}

struct Run {
    until: Instant,
    trail: Vec<usize>,
    /// How much of the trail this run has followed.
    at: usize,
    painted: bool,
    /// A step was left to the next run, and so are all after it.
    over: bool,
}

impl Run {
    /// The next number of the trail, which is `new` where the trail ends.
    fn follow(&mut self, new: usize) -> usize {
        if self.at == self.trail.len() {
            self.trail.push(new);
        }
        self.at += 1;
        self.trail[self.at - 1]
    }
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

/// Paints the parts of a list, one after the other: `paint` gets the number of each.
pub(crate) fn walk(count: usize, mut paint: impl FnMut(usize)) {
    let open = RUN.with_borrow_mut(|run| {
        run.as_mut()
            .map(|run| (run.at, if run.over { count } else { run.follow(0) }))
    });
    let Some((level, first)) = open else {
        return (0..count).for_each(paint);
    };
    for part in first..count {
        paint(part);
        let over = RUN.with_borrow_mut(|run| {
            run.as_mut().is_none_or(|run| {
                if !run.over {
                    run.trail.truncate(level);
                    run.trail.push(part + 1);
                    run.at = level + 1;
                }
                run.over
            })
        });
        if over {
            return;
        }
    }
}

enum Turn {
    /// No card is painted in runs, or the step is part of one that is being painted.
    Free,
    Now,
    Done(bool),
    Later,
}

fn turn() -> Turn {
    RUN.with_borrow_mut(|run| {
        let Some(run) = run else {
            return Turn::Free;
        };
        if !run.over && run.at < run.trail.len() {
            return Turn::Done(run.follow(0) == 1);
        }
        // One step at least, so that a card gets ready however slow it is.
        run.over |= run.painted && Instant::now() >= run.until;
        if run.over {
            return Turn::Later;
        }
        run.painted = true;
        Turn::Now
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
    group(|| {
        paint();
        true
    });
}

/// Paints a group as one step. `paint` tells whether it could; if not, the steps in the group
/// come next. Returns whether there is nothing left to do for the group in this run.
pub(crate) fn group(paint: impl FnOnce() -> bool) -> bool {
    match turn() {
        Turn::Free => paint(),
        Turn::Now => {
            let t0 = std::time::Instant::now();
            let slow = std::env::var_os("SLOWSTEP").is_some();
            if slow {
                crate::pen::span::report();
            }
            let painted = alone(paint);
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            if slow && ms > 10.0 {
                eprintln!("STEP {ms:.1} | {}", crate::pen::span::report());
            }
            RUN.with_borrow_mut(|run| run.as_mut().map(|run| run.follow(painted.into())));
            painted
        }
        Turn::Done(painted) => painted,
        Turn::Later => true,
    }
}

/// Runs `paint` until its time is up. Returns whether all steps are painted.
pub(crate) fn run(progress: &mut Progress, until: Instant, paint: impl FnOnce()) -> bool {
    let outer = RUN.replace(Some(Run {
        until,
        trail: std::mem::take(&mut progress.trail),
        at: 0,
        painted: false,
        over: false,
    }));
    paint();
    RUN.replace(outer).is_none_or(|run| {
        progress.trail = run.trail;
        !run.over
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Steps around a list whose second part is a group that cannot be painted as one, and
    /// that holds two lists of its own. `asked` counts the parts that a run looks at.
    fn card(painted: &mut String, asked: &mut usize) {
        step(|| painted.push('a'));
        walk(4, |part| {
            *asked += 1;
            if part != 1 {
                return step(|| {
                    // Steps inside a step are part of it.
                    walk(2, |half| step(|| painted.push(['b', 'c'][half])));
                });
            }
            if !group(|| false) {
                walk(2, |_| step(|| painted.push('d')));
                walk(1, |_| step(|| painted.push('e')));
            }
        });
        assert!(group(|| {
            painted.push('f');
            true
        }));
    }

    #[test]
    fn runs_without_time_paint_one_step_each_and_none_twice() {
        let mut progress = Progress::default();
        let (mut painted, mut asked, mut runs) = (String::new(), 0, 1);
        while !run(&mut progress, Instant::now(), || {
            card(&mut painted, &mut asked)
        }) {
            runs += 1;
        }
        // The group that answers `false` takes a run too.
        assert_eq!((painted.as_str(), runs), ("abcddebcbcf", 9));
        // No run looks at the parts that are done, only at the open one and the next.
        assert!(asked <= 2 * runs, "{asked}");
    }

    #[test]
    fn a_run_with_time_paints_all() {
        let (mut painted, mut asked) = (String::new(), 0);
        let until = Instant::now() + Duration::from_secs(600);
        assert!(run(&mut Progress::default(), until, || {
            card(&mut painted, &mut asked)
        }));
        assert_eq!(painted, "abcddebcbcf");
        painted.clear();
        card(&mut painted, &mut asked);
        assert_eq!(painted, "abcddebcbcf");
    }
}

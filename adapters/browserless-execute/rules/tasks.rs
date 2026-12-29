//! A queue holds the numeric facts for one document worker. Callback and realm
//! handles live in the host. Taking a firing removes it before a snapshot, and
//! an interval rejoins the back of the queue before its handler can cancel it.
use super::moments::HORIZON_MS;
use std::collections::BTreeMap;

#[path = "tasks/bindings.rs"]
mod bindings;
#[path = "tasks/drive.rs"]
pub mod drive;
#[path = "tasks/kinds.rs"]
pub mod kinds;

#[cfg(test)]
pub(super) use bindings::dui_task_sweep;
pub(super) use bindings::sweeping;
use kinds::Kind;
#[cfg(test)]
#[path = "tasks/tests.rs"]
mod tests;

pub const IDLE_MS: u32 = 50;
pub const MAX_RECURRING: u32 = 512;
pub const MAX_CALLBACKS: u32 = 8192;
const MAX_DISTANT_DEPTH: u32 = 512;

#[derive(Clone, Copy, Default)]
struct Request {
    kind: Kind,
    host_completion: bool,
    delay: f64,
    priority: i32,
    idle: bool,
    blocks_idle: bool,
    repeat: bool,
    frame: bool,
    recurring: bool,
    same_callback: bool,
    scrolling: bool,
    sweeping: bool,
}

#[derive(Clone, Copy)]
struct Job {
    kind: Kind,
    host_completion: bool,
    id: u32,
    order: u64,
    due: f64,
    state_time: f64,
    delay: f64,
    priority: i32,
    idle: bool,
    blocks_idle: bool,
    repeat: bool,
    frame: bool,
    recurring: bool,
    depth: u32,
    scroll_frame: bool,
    swept: bool,
}

impl Job {
    fn preferred(&self, other: &Self) -> bool {
        self.priority > other.priority
            || (self.priority == other.priority && self.order < other.order)
    }

    fn observed(self, settled: Option<f64>) -> Option<f64> {
        (!self.scroll_frame && !self.swept && settled.is_some_and(|at| self.state_time > at))
            .then_some(self.state_time)
    }
}

struct Pass {
    fired: u32,
    recurring: u32,
    limit: u32,
    recurring_limit: u32,
}

impl Default for Pass {
    fn default() -> Self {
        Self {
            fired: 0,
            recurring: 0,
            limit: MAX_CALLBACKS,
            recurring_limit: MAX_RECURRING,
        }
    }
}

impl Pass {
    fn ready(&self) -> bool {
        self.fired < self.limit && self.recurring < self.recurring_limit
    }

    fn count(&mut self, recurring: bool) {
        self.fired += 1;
        self.recurring += u32::from(recurring);
    }
}

#[derive(Default)]
struct Queue {
    journal: bool,
    scrolling: bool,
    sweeping: bool,
    next: u32,
    sequence: u64,
    jobs: BTreeMap<u32, Job>,
    taken: Option<Job>,
    running: Option<Job>,
    pass: Pass,
}

impl Queue {
    fn push(&mut self, now: f64, settled: Option<f64>, req: Request) -> u32 {
        let Some(id) = self.next.checked_add(1) else {
            return 0;
        };
        self.next = id;
        let delay = req.delay.max(0.);
        let due = now + delay;
        let parent = self.running;
        let state_time = parent.filter(|_| delay == 0.).map_or(due, |p| p.state_time);
        let horizon = f64::from(HORIZON_MS);
        // A distant one-shot is allowed. Bound only new distant links in the
        // chain, even when it goes through a fresh closure or a posted message.
        let depth = parent.map_or(0, |p| {
            p.depth
                + u32::from(
                    delay > horizon && settled.is_some_and(|at| p.state_time - at > horizon),
                )
        });
        let in_frame = parent.is_some_and(|p| p.frame);
        self.enqueue(Job {
            kind: req.kind,
            host_completion: req.host_completion,
            id,
            order: 0,
            due,
            state_time,
            delay,
            priority: req.priority,
            idle: req.idle,
            blocks_idle: req.blocks_idle,
            repeat: req.repeat,
            frame: req.frame,
            recurring: req.recurring
                || req.repeat
                || (req.frame && in_frame)
                || (!req.frame && req.same_callback),
            depth,
            scroll_frame: req.frame && req.scrolling && !in_frame,
            swept: (req.scrolling && req.sweeping) || parent.is_some_and(|p| p.swept),
        });
        id
    }

    fn enqueue(&mut self, mut job: Job) {
        self.sequence += 1;
        job.order = self.sequence;
        self.jobs.insert(job.id, job);
    }

    fn choose(&self, now: f64) -> Option<&Job> {
        let mut ready: Option<&Job> = None;
        let mut idle: Option<&Job> = None;
        let mut future: Option<&Job> = None;
        let mut blocker = f64::INFINITY;
        for job in self.jobs.values() {
            if job.idle {
                if idle.is_none_or(|other| job.order < other.order) {
                    idle = Some(job);
                }
            } else if job.due <= now {
                if ready.is_none_or(|other| job.preferred(other)) {
                    ready = Some(job);
                }
            } else {
                if job.blocks_idle {
                    blocker = blocker.min(job.due);
                }
                if future.is_none_or(|other| {
                    job.due < other.due || (job.due == other.due && job.preferred(other))
                }) {
                    future = Some(job);
                }
            }
        }
        ready
            .or_else(|| idle.filter(|_| blocker - now >= f64::from(IDLE_MS)))
            .or(future)
    }

    fn idle_deadline(&self, now: f64) -> f64 {
        // A timeout can shorten the idle period without preventing its start.
        self.jobs
            .values()
            .filter(|task| !task.idle)
            .fold(now + f64::from(IDLE_MS), |end, task| end.min(task.due))
    }

    fn start(&mut self, now: f64, settled: Option<f64>) -> bool {
        let Some(job) = self.taken.take() else {
            return false;
        };
        self.running = Some(job);
        self.pass.count(job.recurring);
        if job.repeat {
            let due = now + job.delay;
            self.enqueue(Job {
                due,
                state_time: due,
                ..job
            });
        }
        !job.scroll_frame && settled.is_some_and(|at| now >= at)
    }
}

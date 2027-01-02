//! The worker supplies live identity comparisons.
//! The Wasm instance owns all deadlines, queue order and execution bounds.
use super::super::{delivery, instants, moments};
use super::{Kind, MAX_DISTANT_DEPTH, Pass, Queue, Request};
use std::cell::RefCell;

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_journal(active: bool) {
    QUEUE.with_borrow_mut(|q| q.journal = active);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_scroll(active: bool) {
    QUEUE.with_borrow_mut(|q| q.scrolling = active);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_sweep(active: bool) {
    if active {
        moments::end_picture();
    }
    QUEUE.with_borrow_mut(|q| q.sweeping = active);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_add(
    callable: bool,
    delay: f64,
    priority: f64,
    blocks_idle: bool,
    repeat: bool,
    recurring: bool,
    timer: bool,
    same_callback: bool,
    host_completion: bool,
    exposed: bool,
) -> u32 {
    if !callable {
        return 0;
    }
    let kind = Kind::read();
    let now = instants::dui_clock_now();
    QUEUE.with_borrow_mut(|q| {
        let req = Request {
            kind,
            host_completion,
            delay,
            priority: if priority.is_nan() {
                super::kinds::DEFAULT_PRIORITY
            } else {
                priority as i32
            },
            idle: kind.is("idle"),
            blocks_idle,
            repeat,
            frame: kind.is("animation-frame"),
            recurring,
            same_callback: timer && same_callback,
            scrolling: q.scrolling,
            sweeping: q.sweeping,
        };
        let id = q.push(now, moments::settlement(), req);
        if exposed
            && q.journal
            && let Some(job) = q.jobs.get(&id)
        {
            delivery::dui_delivery_timer(id, job.repeat, now, job.delay);
        }
        id
    })
}

#[cfg(test)]
pub(super) fn queued(id: u32) -> bool {
    QUEUE.with_borrow(|q| q.jobs.contains_key(&id))
}

pub(super) fn abandon() {
    QUEUE.with_borrow_mut(|q| {
        if q.taken.take().is_some() && q.journal {
            // The host already detached its handle. Neither cancellation
            // nor delivery was observed, so a pending entry would be false.
            delivery::invalidate();
        }
        q.running = None;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_cancel(id: u32, same_realm: bool, dropping: bool) -> bool {
    if !same_realm {
        return false;
    }
    let kind = (!dropping).then(Kind::read);
    QUEUE.with_borrow_mut(|q| {
        if !q
            .jobs
            .get(&id)
            .is_some_and(|job| kind.is_none_or(|k| job.kind.matches(k)))
        {
            return false;
        }
        if q.journal {
            delivery::dui_delivery_finish(0, id, 0, instants::dui_clock_now(), true);
        }
        q.jobs.remove(&id);
        true
    })
}

/// A recorded network response (including its promise reactions) is
/// application input. Its deadline alone is no evidence of an expired
/// request. Preserve the existing late-callback policy for other jobs.
#[unsafe(no_mangle)]
pub extern "C" fn dui_task_defer_abort() -> bool {
    super::drive::dui_task_timed()
        && QUEUE.with_borrow(|q| q.running.is_some_and(|job| !job.kind.is("delivery")))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_repeat() -> bool {
    QUEUE.with_borrow(|q| q.running.is_some_and(|job| job.repeat))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_frame() -> bool {
    QUEUE.with_borrow(|q| q.running.is_some_and(|job| job.frame))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_wait() -> bool {
    QUEUE.with_borrow(|q| q.running.is_some_and(|job| job.host_completion))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_remove(id: u32) {
    QUEUE.with_borrow_mut(|q| q.jobs.remove(&id));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_count() -> usize {
    QUEUE.with_borrow(|q| q.jobs.len()) + instants::pending_focus()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_pending() -> f64 {
    QUEUE.with_borrow(|q| {
        let first = instants::focus_deadlines().map_or(f64::INFINITY, |(first, last)| {
            moments::dui_time_pending(first, last)
        });
        q.jobs.values().fold(first, |time, job| {
            moments::dui_time_pending(time, job.state_time)
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_idle_deadline() -> f64 {
    QUEUE.with_borrow(|q| q.idle_deadline(instants::dui_clock_now()))
}

pub(super) fn dui_task_pass(recurring_limit: u32, limit: u32) {
    QUEUE.with_borrow_mut(|q| {
        q.pass = Pass {
            recurring_limit,
            limit,
            ..Pass::default()
        }
    });
}

pub(super) fn dui_task_fired() -> u32 {
    QUEUE.with_borrow(|q| q.pass.fired)
}

pub(super) fn dui_task_recurring() -> u32 {
    QUEUE.with_borrow(|q| q.pass.recurring)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    Blocked,
    Quiet,
    Rest,
    Empty,
    Focus(u32),
    Callback(u32),
}

/// Hand out one document at a time. The listener can restore focus and
/// request more work either synchronously or in a promise reaction. Debit
/// the pass before it runs and reconsider the queue after its checkpoint.
pub(super) fn next() -> Next {
    QUEUE.with_borrow_mut(|q| {
        if q.jobs.is_empty() && instants::pending_focus() == 0 {
            return Next::Empty;
        }
        if !q.pass.ready() {
            return Next::Blocked;
        }
        let candidate = q.choose(instants::dui_clock_now());
        // A due check can cancel even a depth-limited timer. Never let
        // that timer block earlier work or let a later check overtake it.
        let through = candidate.map_or(f64::INFINITY, |job| job.due);
        let deadline = moments::picture_deadline();
        let document = instants::take_focus(through.min(deadline));
        if document != 0 {
            q.pass.count(true);
            return Next::Focus(document);
        }
        // Leave the first late job queued. A quiet gap before the cutoff
        // still earns the usual settlement and its post-settle choices.
        if through > deadline {
            if moments::settlement().is_none() {
                if instants::dui_clock_mutation() + f64::from(moments::QUIET_MS) <= deadline {
                    return Next::Quiet;
                }
                instants::dui_clock_advance(deadline);
                moments::dui_time_exceeded();
                return Next::Blocked;
            }
            moments::dui_time_exceeded();
            return Next::Rest;
        }
        if candidate.is_some_and(|job| job.depth >= MAX_DISTANT_DEPTH) {
            moments::dui_time_exceeded();
            return Next::Blocked;
        }
        candidate.map_or(Next::Blocked, |job| Next::Callback(job.id))
    })
}

pub(super) fn dui_task_take(id: u32) -> bool {
    QUEUE.with_borrow_mut(|q| {
        q.taken = q.jobs.remove(&id);
        q.taken.is_some_and(|job| {
            moments::settlement().is_none()
                && job.due - instants::dui_clock_mutation() >= f64::from(moments::QUIET_MS)
        })
    })
}

pub(super) fn dui_task_capture_rest() -> bool {
    QUEUE.with_borrow(|q| {
        q.taken
            .is_some_and(|job| moments::dui_time_distant(job.state_time))
    })
}

pub(super) fn dui_task_start() -> bool {
    moments::end_picture();
    QUEUE.with_borrow_mut(|q| {
        if let Some(job) = q.taken {
            instants::dui_clock_advance(job.due);
            if q.journal {
                delivery::dui_delivery_finish(0, job.id, 0, instants::dui_clock_now(), false);
            }
        }
        q.start(instants::dui_clock_now(), moments::settlement())
    })
}

pub(super) fn dui_task_observation() -> f64 {
    QUEUE.with_borrow(|q| {
        let at = if let Some(job) = q.running {
            job.observed(moments::settlement())
        } else if instants::pending_focus() == 0 {
            // Finish a previously observed picture once the last listener
            // and its promises have run. Never invent a focus deadline.
            moments::current_picture(instants::dui_clock_now())
        } else {
            None
        };
        at.unwrap_or(f64::NAN)
    })
}

pub(super) fn dui_task_end() {
    QUEUE.with_borrow_mut(|q| q.running = None);
}

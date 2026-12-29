//! The worker supplies live identity comparisons and current task priorities.
//! The Wasm instance owns all deadlines, queue order and execution bounds.
use super::super::{instants, moments};
use super::{MAX_DISTANT_DEPTH, Pass, Queue, Request};
use std::cell::RefCell;

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_add(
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
) -> u32 {
    let req = Request {
        delay,
        priority,
        idle,
        blocks_idle,
        repeat,
        frame,
        recurring,
        same_callback,
        scrolling,
        sweeping,
    };
    QUEUE.with_borrow_mut(|q| q.push(instants::dui_clock_now(), moments::settlement(), req))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_priority(id: u32, priority: i32) {
    QUEUE.with_borrow_mut(|q| {
        if let Some(task) = q.jobs.get_mut(&id) {
            task.priority = priority;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_remove(id: u32) {
    QUEUE.with_borrow_mut(|q| q.jobs.remove(&id));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_count() -> usize {
    QUEUE.with_borrow(|q| q.jobs.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_pending() -> f64 {
    QUEUE.with_borrow(|q| {
        q.jobs.values().fold(f64::INFINITY, |time, job| {
            moments::dui_time_pending(time, job.state_time)
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_idle_deadline() -> f64 {
    QUEUE.with_borrow(|q| q.idle_deadline(instants::dui_clock_now()))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_pass(recurring_limit: u32, limit: u32) {
    QUEUE.with_borrow_mut(|q| {
        q.pass = Pass {
            recurring_limit,
            limit,
            ..Pass::default()
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_fired() -> u32 {
    QUEUE.with_borrow(|q| q.pass.fired)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_recurring() -> u32 {
    QUEUE.with_borrow(|q| q.pass.recurring)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_focus_fixup() {
    QUEUE.with_borrow_mut(|q| q.pass.count(true));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_next() -> u32 {
    QUEUE.with_borrow(|q| {
        if !q.pass.ready() {
            return 0;
        }
        let Some(job) = q.choose(instants::dui_clock_now()) else {
            return 0;
        };
        // Never skip a distant continuation to run a later job.
        if job.depth >= MAX_DISTANT_DEPTH {
            moments::dui_time_exceeded();
            return 0;
        }
        job.id
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_delay(id: u32) -> f64 {
    QUEUE.with_borrow(|q| q.jobs.get(&id).map_or(f64::NAN, |job| job.delay))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_due(id: u32) -> f64 {
    QUEUE.with_borrow(|q| q.jobs.get(&id).map_or(f64::NAN, |job| job.due))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_take(id: u32) -> bool {
    QUEUE.with_borrow_mut(|q| {
        q.taken = q.jobs.remove(&id);
        q.taken.is_some_and(|job| {
            moments::settlement().is_none()
                && job.due - instants::dui_clock_mutation() >= f64::from(moments::QUIET_MS)
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_capture_rest() -> bool {
    QUEUE.with_borrow(|q| {
        q.taken
            .is_some_and(|job| moments::dui_time_distant(job.state_time))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_start() -> bool {
    QUEUE.with_borrow_mut(|q| {
        if let Some(job) = q.taken {
            instants::dui_clock_advance(job.due);
        }
        q.start(instants::dui_clock_now(), moments::settlement())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_observation() -> f64 {
    QUEUE.with_borrow(|q| {
        q.running
            .and_then(|job| job.observed(moments::settlement()))
            .unwrap_or(f64::NAN)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_task_end() {
    QUEUE.with_borrow_mut(|q| q.running = None);
}

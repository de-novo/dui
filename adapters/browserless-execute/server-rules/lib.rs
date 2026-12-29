//! One virtual timeline per server worker. Only the host can run callbacks
//! and observe Node resources. Neither real time nor I/O advances a deadline.
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

// Native tests link the two rule sets and compile these exports once.
#[cfg(target_arch = "wasm32")]
#[path = "../application_stack.rs"]
mod application_stack;
#[cfg(target_arch = "wasm32")]
#[path = "../memory.rs"]
mod memory;
#[cfg(target_arch = "wasm32")]
#[path = "../utf16.rs"]
pub mod utf16;

#[path = "confine.rs"]
mod confine;

const MAX_IMMEDIATES: u32 = 10_000;
const MAX_RECURRING: u32 = 512;
const MAX_CALLBACKS: u32 = 8192;
const QUIET_LOOKS: u32 = 3;

// Nonpositive results tell the Node binding how to resume the host loop.
const STOP: i32 = 0;
const WAIT_FOR_IO: i32 = -1;
const YIELD_TO_IMMEDIATES: i32 = -2;
const ENDLESS: i32 = -3;

struct Timer {
    due: u64,
    order: u64,
    recurring: bool,
    referenced: bool,
}

#[derive(Default)]
struct Server {
    timers: BTreeMap<u32, Timer>,
    order: u64,
    now: u64,
    // A Node event may be read several virtual turns after its creation.
    beginnings: Vec<(f64, u64)>,
    requests: BTreeSet<u64>,
    promises: u32,
    immediates: u32,
    recurring: u32,
    fired: u32,
}

impl Server {
    fn schedule(&mut self, id: u32, delay: f64, recurring: bool, referenced: bool) {
        let delay = if (1.0..=i32::MAX as f64).contains(&delay) {
            delay as u64
        } else {
            1
        };
        self.order += 1;
        self.timers.insert(
            id,
            Timer {
                due: self.now + delay,
                order: self.order,
                recurring,
                referenced,
            },
        );
    }

    fn working(&self) -> bool {
        !self.requests.is_empty() || self.promises > 0
    }

    fn referenced(&self) -> bool {
        self.timers.values().any(|t| t.referenced)
    }

    fn quiet(&self, previous: u32, immediate: bool) -> u32 {
        if immediate || self.working() || self.referenced() {
            0
        } else {
            previous + 1
        }
    }

    // Positive results are host callback handles. A referenced timer keeps
    // earlier unreferenced callbacks eligible too, including abort signals.
    fn step(&mut self, immediate: bool, host_time: f64) -> i32 {
        if !self.referenced() {
            self.immediates = 0;
            return STOP;
        }
        if self.working() {
            return WAIT_FOR_IO;
        }
        if immediate && self.immediates < MAX_IMMEDIATES {
            self.immediates += 1;
            return YIELD_TO_IMMEDIATES;
        }
        self.immediates = 0;
        // A polling interval may outlive the recurring limit while a separate
        // referenced deadline remains. The total bound always applies.
        let only_recurring = !self.timers.values().any(|t| t.referenced && !t.recurring);
        if self.fired >= MAX_CALLBACKS || (only_recurring && self.recurring >= MAX_RECURRING) {
            return ENDLESS;
        }
        self.recurring = if only_recurring {
            self.recurring + 1
        } else {
            0
        };
        self.fired += 1;
        let (&id, timer) = self
            .timers
            .iter()
            .min_by_key(|(_, t)| (t.due, t.order))
            .expect("referenced timer");
        if timer.due > self.now {
            self.now = timer.due;
            self.beginnings.push((host_time, self.now));
        }
        self.timers.remove(&id);
        id as i32
    }

    fn time_at(&self, host_time: f64) -> u64 {
        let end = self
            .beginnings
            .partition_point(|&(start, _)| start <= host_time);
        self.beginnings[..end].last().map_or(0, |&(_, time)| time)
    }
}

thread_local! { static SERVER: RefCell<Server> = RefCell::default(); }

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_schedule(id: u32, delay: f64, recurring: bool, referenced: bool) {
    SERVER.with_borrow_mut(|s| s.schedule(id, delay, recurring, referenced));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_reference(id: u32, referenced: bool) {
    SERVER.with_borrow_mut(|s| {
        if let Some(timer) = s.timers.get_mut(&id) {
            timer.referenced = referenced;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_cancel(id: u32) {
    SERVER.with_borrow_mut(|s| {
        s.timers.remove(&id);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_stop() {
    SERVER.with_borrow_mut(|s| s.timers.clear());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_step(immediate: bool, host_time: f64) -> i32 {
    SERVER.with_borrow_mut(|s| s.step(immediate, host_time))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_request(id: f64, started: bool) {
    SERVER.with_borrow_mut(|s| {
        if started {
            s.requests.insert(id as u64);
        } else {
            s.requests.remove(&(id as u64));
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_promise(started: bool) {
    SERVER.with_borrow_mut(|s| {
        if started {
            s.promises += 1;
        } else {
            s.promises -= 1;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_quiet(previous: u32, immediate: bool) -> u32 {
    SERVER.with_borrow(|s| s.quiet(previous, immediate))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_idle(quiet: u32) -> bool {
    quiet >= QUIET_LOOKS
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_now() -> f64 {
    SERVER.with_borrow(|s| s.now as f64)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_time_at(host_time: f64) -> f64 {
    SERVER.with_borrow(|s| s.time_at(host_time) as f64)
}

// `process.hrtime` splits the time since an earlier reading. The nanoseconds
// stay positive when that reading lies in the future.
fn elapsed(seconds: f64, nanos: f64) -> (f64, f64) {
    let elapsed = SERVER.with_borrow(|s| s.now as f64) * 1e6 - seconds * 1e9 - nanos;
    ((elapsed / 1e9).floor(), ((elapsed % 1e9) + 1e9) % 1e9)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_elapsed_seconds(seconds: f64, nanos: f64) -> f64 {
    elapsed(seconds, nanos).0
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_server_elapsed_nanos(seconds: f64, nanos: f64) -> f64 {
    elapsed(seconds, nanos).1
}

#[cfg(test)]
mod tests;

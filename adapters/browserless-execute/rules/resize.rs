//! One live resize checkpoint per document. The host holds the DOM
//! references and posts microtasks. Ticket order, validity, batch reuse and
//! admission are properties of this worker, independent of the host realm.

use super::protocol::protocol;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    ops::Bound::{Excluded, Unbounded},
};

#[path = "resize/measurement.rs"]
pub mod measurement;
#[path = "resize/targets.rs"]
pub mod targets;
#[cfg(test)]
#[path = "resize/tests.rs"]
mod tests;
#[path = "resize/watched.rs"]
pub mod watched;

protocol! {
    SKIP=0, BEGIN=1, LOOKUP=2, REJECTED=3, OVER_LIMIT=4,
    FRESH=0, SHARE=1, RESERVE=2, INVALID=3,
    REPLAY=0, LIVE=1, MISSING=2, MARK_LOOKUP=4,
    LIMIT=256,
}

#[derive(Default)]
struct Checkpoint {
    next: u32,
    // One group corresponds to one queued microtask. A later registration
    // can never make an old, cancelled task deliver entries again.
    groups: BTreeMap<u32, BTreeSet<u32>>,
    queued: BTreeMap<u32, u32>,
    delivering: Vec<u32>,
    moved: bool,
    issued: bool,
    rejected_through: u32,
    batch: bool,
    delivered: bool,
    delivered_live: bool,
    plan: targets::Plan,
    watched: watched::Watched,
}

impl Checkpoint {
    fn register(&mut self, group: u32) -> u32 {
        let Some(id) = self.next.checked_add(1) else {
            return 0;
        };
        self.next = id;
        let key = if self.groups.contains_key(&group) {
            group
        } else {
            id
        };
        self.groups.entry(key).or_default().insert(id);
        self.queued.insert(id, key);
        id
    }

    fn remove(&mut self, id: u32) {
        if let Some(key) = self.queued.remove(&id)
            && let Some(ids) = self.groups.get_mut(&key)
        {
            ids.remove(&id);
            if ids.is_empty() {
                self.groups.remove(&key);
            }
        }
    }

    fn gather(&mut self, group: u32) -> usize {
        if !self.delivering.is_empty() {
            return 0;
        }
        self.moved = false;
        self.delivering = self.groups.remove(&group).into_iter().flatten().collect();
        self.delivering.len()
    }

    fn finish(&mut self) -> bool {
        for id in self.delivering.drain(..) {
            self.queued.remove(&id);
        }
        self.release_unused()
    }

    fn release_unused(&mut self) -> bool {
        // disconnect() inside the callback cannot retire the layout still
        // visible to that callback. Its finally block releases the gather.
        if self.queued.is_empty() && self.delivering.is_empty() {
            self.invalidate();
        }
        !self.batch
    }

    fn invalidate(&mut self) {
        self.batch = false;
        self.plan.reset();
    }

    fn request(&mut self, id: u32, connected: bool, moved: bool, capturing: bool) -> u32 {
        if !connected || moved || capturing {
            return SKIP;
        }
        if !self.issued {
            self.issued = true;
            if self.queued.len() > LIMIT as usize {
                self.rejected_through = self.next;
                return OVER_LIMIT;
            }
            return BEGIN;
        }
        if id <= self.rejected_through {
            return REJECTED;
        }
        if self.batch { LOOKUP } else { SKIP }
    }
}

/// Another message of the server allows another checkpoint of an open document.
pub(super) fn renew() {
    DOCUMENT.with_borrow_mut(|c| {
        c.issued = false;
        c.rejected_through = 0;
        c.delivered_live = false;
        c.invalidate();
        // A frame of an earlier message answers nothing in this one.
        c.plan.release();
    });
}

thread_local! {
    static DOCUMENT:RefCell<Checkpoint>=RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_register(group: u32, present: bool, previous: u32) -> u32 {
    if !present || previous != 0 {
        return 0;
    }
    DOCUMENT.with_borrow_mut(|c| c.register(group))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_enqueue(id: u32) -> bool {
    DOCUMENT.with_borrow(|c| c.queued.get(&id) == Some(&id))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_cancel(id: u32) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        c.remove(id);
        c.watched.forget(id);
        c.release_unused()
    })
}

/// Walk all outstanding registrations, including other observers, in
/// registration order. The host resolves each id to the live element.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_next(after: u32) -> u32 {
    DOCUMENT.with_borrow(|c| {
        c.queued
            .range((Excluded(after), Unbounded))
            .next()
            .map_or(0, |(&id, _)| id)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_gather(group: u32) -> usize {
    DOCUMENT.with_borrow_mut(|c| c.gather(group))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_ticket(index: usize) -> u32 {
    DOCUMENT.with_borrow(|c| c.delivering.get(index).copied().unwrap_or(0))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_changed(delivery_read: bool, flow: bool, moved: bool) {
    DOCUMENT.with_borrow_mut(|c| c.moved |= delivery_read || flow || moved);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_live(enabled: bool, aligned: bool) -> bool {
    let open = super::readback::retention::is_open();
    DOCUMENT.with_borrow(|c| enabled && (open || c.issued || !aligned || c.moved))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_requested() -> bool {
    DOCUMENT.with_borrow(|c| c.issued)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_request(
    id: u32,
    connected: bool,
    own: bool,
    element_scroll: bool,
    x: f64,
    y: f64,
    capturing: bool,
) -> u32 {
    DOCUMENT.with_borrow_mut(|c| {
        c.request(
            id,
            connected && own,
            element_scroll || x != 0. || y != 0.,
            capturing,
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_accept(limited: bool) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        c.plan.reset();
        c.batch = !limited;
        if limited {
            c.rejected_through = c.next;
        }
        c.batch
    })
}

/// A change outside any target can change a track, selector, containing
/// block or URL. Once invalidated, moving back cannot make the proof valid.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_current(
    records: bool,
    same_style: bool,
    same_url: bool,
    element_scroll: bool,
    x: f64,
    y: f64,
) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        if records || !same_style || !same_url || element_scroll || x != 0. || y != 0. {
            c.invalidate();
        }
        c.batch
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_invalidate() {
    DOCUMENT.with_borrow_mut(Checkpoint::invalidate);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_delivery_mode(live: bool, measured: bool, id: u32) -> u32 {
    DOCUMENT.with_borrow(|c| {
        if !live {
            REPLAY
        } else if measured {
            LIVE | MARK_LOOKUP
        } else if c.delivered_live && !(c.batch && c.plan.contains(id)) {
            LIVE | MISSING
        } else {
            LIVE
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_enter(count: usize, live: bool) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        if count == 0 {
            return false;
        }
        c.delivered = true;
        c.delivered_live |= live;
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_delivered() -> bool {
    DOCUMENT.with_borrow(|c| c.delivered)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_finish() -> bool {
    DOCUMENT.with_borrow_mut(Checkpoint::finish)
}

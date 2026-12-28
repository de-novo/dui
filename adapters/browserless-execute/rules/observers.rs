//! One Window agent per worker. The live binding supplies node identities
//! and converted Web IDL values. Rust owns registration, matching and the
//! notification boundary shared by page observers and slotchange.
//! https://dom.spec.whatwg.org/#mutation-observers

use super::protocol::protocol;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[path = "observers/registrations.rs"]
mod registrations;
use registrations::{Options, Registrations};

protocol! {
    FILTER_NAME = 1, OBSERVE = 2, DISCONNECT = 3, UNLINK = 4, FORGET = 5,
    ANCESTOR = 6, REMOVED = 7, MUTATE = 8, RECIPIENT = 9, RECORD = 10,
    SIGNAL = 11, BEGIN = 12, NOTIFY = 13, SLOT = 14,
    ATTRIBUTES = 1, CHILD_LIST = 2, CHARACTER_DATA = 4, SUBTREE = 8,
    ATTRIBUTE_FILTER = 16, ATTRIBUTE_OLD = 32, CHARACTER_OLD = 64, NAMESPACED = 128,
    CLEANUP = 0, WITHOUT_OLD = 1, WITH_OLD = 2,
}

type Id = u32;

// A subtree removal can require only cleanup. If several paths also
// request a record, the strongest old-value request wins.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
enum Effect {
    #[default]
    Cleanup = CLEANUP,
    Record = WITHOUT_OLD,
    IncludeOld = WITH_OLD,
}

#[derive(Default)]
struct Notification {
    // Ids increase in creation order, independently of registration and
    // the order in which writes make observers pending.
    observers: BTreeSet<Id>,
    slots: VecDeque<Id>,
}

impl Notification {
    fn empty(&self) -> bool {
        self.observers.is_empty() && self.slots.is_empty()
    }

    fn signal(&mut self, slot: Id) -> bool {
        let enqueue = self.empty();
        if !self.slots.contains(&slot) {
            self.slots.push_back(slot);
        }
        enqueue
    }
}

#[derive(Default)]
struct Agent {
    registrations: Registrations,
    pending: Notification,
    current: Notification,
    // Staging is private to a single synchronous engine call. The host
    // drains all effects before it can invoke any application callback.
    options: Options,
    text: Vec<u16>,
    ancestors: Vec<Id>,
    removed: Vec<Id>,
    unlink: BTreeSet<Id>,
    recipients: BTreeMap<Id, Effect>,
    record: Effect,
}

impl Agent {
    fn mutate(&mut self, kind: u32, target: Id) -> bool {
        self.registrations.collect(
            target,
            &self.ancestors,
            kind,
            &self.text,
            &self.removed,
            &mut self.recipients,
        );
        self.ancestors.clear();
        self.removed.clear();
        // DOM §4.3.2 step 4. No earlier job for an unobserved write.
        if self.recipients.is_empty() {
            return false;
        }
        let enqueue = self.pending.empty();
        self.pending.observers.extend(self.recipients.keys());
        enqueue
    }

    fn step(&mut self, operation: u32, a: Id, b: Id, present: u32, flags: u32) -> u32 {
        match operation {
            FILTER_NAME => {
                self.options.filter.insert(std::mem::take(&mut self.text));
            }
            OBSERVE => {
                let mut options = std::mem::take(&mut self.options);
                if !options.configure(present, flags) {
                    return 0;
                }
                self.registrations.observe(a, b, options);
                return 1;
            }
            DISCONNECT => {
                // Neither disconnect nor taking live records cancels an
                // existing reservation, even when no callback will run.
                self.unlink = self.registrations.disconnect(a);
            }
            UNLINK => return self.unlink.pop_first().unwrap_or_default(),
            FORGET => self.registrations.forget(a),
            ANCESTOR => self.ancestors.push(a),
            REMOVED => self.removed.push(a),
            MUTATE => return self.mutate(a, b).into(),
            RECIPIENT => {
                let Some((id, record)) = self.recipients.pop_first() else {
                    return 0;
                };
                self.record = record;
                return id;
            }
            RECORD => return self.record as u32,
            SIGNAL => return self.pending.signal(a).into(),
            BEGIN => {
                // Writes during callbacks reserve the next job. They can
                // also reach an observer still waiting in this snapshot.
                self.current = std::mem::take(&mut self.pending);
            }
            NOTIFY => {
                let Some(id) = self.current.observers.pop_first() else {
                    return 0;
                };
                self.registrations.clear_transients(id, None);
                return id;
            }
            SLOT => return self.current.slots.pop_front().unwrap_or_default(),
            _ => unreachable!("unknown mutation observer operation"),
        }
        0
    }
}

thread_local! {
    static AGENT: RefCell<Agent> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_observer(op: u32, a: Id, b: Id, present: u32, flags: u32) -> u32 {
    AGENT.with_borrow_mut(|agent| agent.step(op, a, b, present, flags))
}

// DOMString names are exact UTF-16 sequences. Resize only between calls
// and do not retain the host memory view across a Wasm call.
#[unsafe(no_mangle)]
pub extern "C" fn dui_observer_name(length: usize) -> *mut u16 {
    AGENT.with_borrow_mut(|agent| {
        agent.text.resize(length, 0);
        agent.text.as_mut_ptr()
    })
}

#[cfg(test)]
#[path = "observers/tests.rs"]
mod tests;

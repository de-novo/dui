//! HTML message channels, one registry per bounded execution. An endpoint
//! keeps its queue when its wrapper moves, including while it is in transit.
//! Only opaque integers cross the Wasm boundary. The VM owns every object.
//! https://html.spec.whatwg.org/multipage/web-messaging.html#message-ports

use super::protocol::protocol;
use std::{cell::RefCell, collections::VecDeque};

protocol! {
    REGISTER = 1, PAIR = 2, PEER = 3, START = 4, POST = 5, SCHEDULE = 6,
    DELIVER = 7, VALIDATE = 8, SHIP = 9, RECEIVE = 10, CLOSE = 11,
    ABANDON = 12, DISPOSE = 13, RELEASE = 14, FORGET = 15, PREPARE = 16, CANCEL = 17,
    FINISH_TASK = 18,
    NONE = 0, VALID = 1, LIMIT = 2147483647,
}

// Bound even disabled queues, which never consume a virtual callback. The
// pending packet limit matches the job's default virtual callback budget.
// Keep all identifiers positive when WebAssembly returns an i32 to JS.
const MAX_REALMS: usize = 1024;
const MAX_PORTS: u32 = 8192;
const MAX_QUEUED: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Realm(u32),
    Transit,
    Gone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Running,
    Closing,
    Disposed,
}

struct Endpoint {
    handle: u32,
    owner: Owner,
    enabled: bool,
    scheduled: usize,
    queue: VecDeque<u32>,
}

impl Endpoint {
    fn new(handle: u32, realm: u32) -> Self {
        Self {
            handle,
            owner: Owner::Realm(realm),
            enabled: false,
            scheduled: 0,
            queue: VecDeque::new(),
        }
    }

    fn can_ship(&self) -> bool {
        matches!(self.owner, Owner::Realm(_)) && self.handle < LIMIT - MAX_PORTS
    }
}

#[derive(Default)]
struct Channels {
    scopes: Vec<Scope>,
    ends: Vec<Endpoint>,
    next_packet: u32,
    pending: usize,
    // The binding drops only these live wrappers and serialized packets.
    // Releasing a packet can in turn abandon ports it was carrying.
    released: Vec<u32>,
    cancelled: Vec<u32>,
    forgotten: Vec<u32>,
}

impl Channels {
    fn scope(&self, realm: u32) -> Scope {
        self.scopes
            .get(realm.wrapping_sub(1) as usize)
            .copied()
            .unwrap_or(Scope::Disposed)
    }

    fn pair(&mut self, realm: u32) -> u32 {
        // A retained constructor is still callable after its document or
        // worker has gone away. Its products cannot create new tasks.
        if self.scope(realm) == Scope::Disposed {
            return NONE;
        }
        if self.ends.len() >= MAX_PORTS as usize {
            return LIMIT;
        }
        let first = self.ends.len() as u32 + 1;
        self.ends.push(Endpoint::new(first, realm));
        self.ends.push(Endpoint::new(first + 1, realm));
        first
    }

    // Slots are allocated in pairs and never reused. Each transfer changes
    // the generation, so even an old callback cannot consume a new queue.
    fn index(&self, handle: u32) -> Option<usize> {
        let index = (handle.checked_sub(1)? % MAX_PORTS) as usize;
        let port = self.ends.get(index)?;
        (port.handle == handle && port.owner != Owner::Gone).then_some(index)
    }

    fn release(&mut self, index: usize) {
        let port = &self.ends[index];
        if matches!(port.owner, Owner::Realm(_)) {
            self.released.push(port.handle);
            if port.scheduled != 0 {
                self.cancelled.push(port.handle);
            }
        }
    }

    fn close(&mut self, index: usize) {
        self.release(index);
        let port = &mut self.ends[index];
        port.owner = Owner::Gone;
        self.pending -= port.queue.len();
        self.forgotten.extend(std::mem::take(&mut port.queue));
        // Its peer cannot receive new sends, but already written packets
        // there belong to the peer, even if this owner is being torn down.
    }

    // A worker's own close() stops new tasks. Its current task can still
    // write to another realm, including from the microtask checkpoint.
    fn finish_task(&mut self, realm: u32) -> u32 {
        if self.scope(realm) != Scope::Running {
            return NONE;
        }
        self.scopes[realm as usize - 1] = Scope::Closing;
        for port in &mut self.ends {
            if port.owner == Owner::Realm(realm) && port.scheduled != 0 {
                self.cancelled.push(port.handle);
                port.scheduled = 0;
            }
        }
        VALID
    }

    fn dispose(&mut self, realm: u32) {
        if self.scope(realm) == Scope::Disposed {
            return;
        }
        self.scopes[realm as usize - 1] = Scope::Disposed;
        for index in 0..self.ends.len() {
            if self.ends[index].owner == Owner::Realm(realm) {
                self.close(index);
            }
        }
    }

    fn step(&mut self, action: u32, id: u32, arg: u32) -> u32 {
        match action {
            REGISTER => {
                if self.scopes.len() == MAX_REALMS {
                    return LIMIT;
                }
                self.scopes.push(Scope::Running);
                return self.scopes.len() as u32;
            }
            PAIR => return self.pair(id),
            FINISH_TASK => return self.finish_task(id),
            DISPOSE => {
                self.dispose(id);
                return NONE;
            }
            RELEASE => return self.released.pop().unwrap_or(NONE),
            CANCEL => return self.cancelled.pop().unwrap_or(NONE),
            FORGET => return self.forgotten.pop().unwrap_or(NONE),
            _ => {}
        }
        let Some(index) = self.index(id) else {
            return NONE;
        };
        let port = &self.ends[index];
        let owned = matches!(port.owner, Owner::Realm(_));
        match action {
            PEER if owned => {
                let other = &self.ends[index ^ 1];
                if other.owner != Owner::Gone {
                    return other.handle;
                }
            }
            VALIDATE if port.can_ship() && id != arg => return VALID,
            SHIP if port.can_ship() => {
                self.release(index);
                let port = &mut self.ends[index];
                port.handle += MAX_PORTS;
                port.owner = Owner::Transit;
                port.enabled = false;
                port.scheduled = 0;
                return port.handle;
            }
            RECEIVE if port.owner == Owner::Transit => {
                if self.scope(arg) != Scope::Disposed {
                    self.ends[index].owner = Owner::Realm(arg);
                    return id;
                }
                self.close(index);
            }
            ABANDON if port.owner == Owner::Transit => self.close(index),
            CLOSE if owned => self.close(index),
            START if owned => self.ends[index].enabled = true,
            // The destination is selected after application getters but
            // before any detach. A destination in the transfer list is
            // detached along with the other ports, without a delivery.
            PREPARE if arg != 0 => return NONE,
            PREPARE | POST => {
                if self.pending >= MAX_QUEUED || self.next_packet >= LIMIT - 1 {
                    return LIMIT;
                }
                if action == PREPARE {
                    return id;
                }
                self.next_packet += 1;
                self.pending += 1;
                self.ends[index].queue.push_back(self.next_packet);
                return self.next_packet;
            }
            SCHEDULE if owned && port.enabled => {
                if let Owner::Realm(realm) = port.owner
                    && self.scope(realm) != Scope::Running
                {
                    return NONE;
                }
                let port = &mut self.ends[index];
                let count = port.queue.len() - port.scheduled;
                port.scheduled = port.queue.len();
                return count as u32;
            }
            DELIVER if owned && port.scheduled != 0 => {
                let port = &mut self.ends[index];
                port.scheduled -= 1;
                self.pending -= 1;
                return port.queue.pop_front().unwrap_or(NONE);
            }
            _ => {}
        }
        NONE
    }
}

thread_local! {
    static CHANNELS: RefCell<Channels> = RefCell::new(Channels::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_port(action: u32, id: u32, arg: u32) -> u32 {
    CHANNELS.with_borrow_mut(|channels| channels.step(action, id, arg))
}

#[cfg(test)]
#[path = "ports/tests.rs"]
mod tests;

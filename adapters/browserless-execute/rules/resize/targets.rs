//! Reuse a frame only at the original document digest and element
//! position. Planned paths schedule requests, never prove node identity.
use super::super::utf16;
use super::{DOCUMENT, FRESH, INVALID, LIMIT, RESERVE, SHARE};
use std::collections::{BTreeMap, BTreeSet};

type Path = Vec<u16>;

#[derive(Default)]
pub(super) struct Plan {
    prior: BTreeMap<u32, Path>,
    order: Vec<u32>,
    clients: BTreeSet<(u32, Path)>,
    saved: Option<u32>,
    paths: Vec<Path>,
    seen: BTreeSet<Path>,
    matched: usize,
    targets: BTreeMap<u32, Path>,
}

impl Plan {
    fn remember(&mut self, ticket: u32, path: Path, delivery: bool) {
        self.clients.insert((ticket, path.clone()));
        if delivery && self.prior.insert(ticket, path).is_none() {
            self.order.push(ticket);
        }
    }

    pub(super) fn reset(&mut self) {
        self.seen.clear();
        self.paths.clear();
        self.matched = 0;
        self.targets.clear();
    }

    pub(super) fn release(&mut self) {
        self.saved = None;
    }

    pub(super) fn contains(&self, id: u32) -> bool {
        self.targets.contains_key(&id)
    }

    fn push(&mut self, path: Path) -> bool {
        if self.seen.insert(path.clone()) {
            self.paths.push(path);
        }
        self.paths.len() <= LIMIT as usize
    }

    fn planned(&self, id: u32, path: &[u16]) -> bool {
        self.prior.get(&id).is_some_and(|p| p == path)
    }

    fn complete(&mut self, through: u32) -> bool {
        // The previous trace is in request order, even when a registration
        // that was measured before a callback has a larger id.
        for index in 0..self.order.len() {
            let id = self.order[index];
            if id > through && !self.push(self.prior[&id].clone()) {
                return false;
            }
        }
        true
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_previous(id: f64, delivery: bool) {
    // A JS number crossing an i32 binding would be truncated modulo 2^32.
    // A malformed registration must never schedule a real ticket's box.
    let ticket = id as u32;
    if ticket != 0 && f64::from(ticket) == id {
        DOCUMENT.with_borrow_mut(|c| {
            c.plan
                .remember(ticket, utf16::read(<[u16]>::to_vec), delivery)
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_available() -> bool {
    DOCUMENT.with_borrow(|c| {
        c.plan.saved.is_some()
            || (!c.issued
                && !c.plan.prior.is_empty()
                && (1..=LIMIT as usize).contains(&c.queued.len()))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_plan(client: bool) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        if c.issued || c.plan.saved.is_some() {
            return false;
        }
        c.plan.reset();
        if client {
            c.queued.len() == 1
        } else {
            !c.plan.prior.is_empty() && (1..=LIMIT as usize).contains(&c.queued.len())
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_connected(connected: bool, member: bool) -> bool {
    connected && member
}

/// The actual checkpoint re-reads the paths. In particular an earlier
/// rectangle request can have happened before the last synchronous writes.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_capture(id: u32) {
    DOCUMENT.with_borrow_mut(|c| {
        if c.batch && c.queued.contains_key(&id) {
            let path = utf16::read(<[u16]>::to_vec);
            c.plan.push(path.clone());
            c.plan.targets.insert(id, path);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_paths() -> usize {
    DOCUMENT.with_borrow(|c| c.plan.paths.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_target(id: u32, client: bool, same: bool, connected: bool) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        utf16::read(|path| {
            let valid = if client {
                same && c.plan.clients.contains(&(id, path.to_vec()))
            } else {
                connected && c.plan.planned(id, path)
            };
            if !valid || !c.queued.contains_key(&id) {
                return false;
            }
            c.plan.matched += 1;
            c.plan.push(path.to_vec())
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_commit(client: bool) -> usize {
    DOCUMENT.with_borrow_mut(|c| {
        if c.plan.matched == 0
            || c.plan.matched != c.queued.len()
            || c.issued
            || c.plan.saved.is_some()
            || (!client && !c.plan.complete(c.next))
            || c.plan.paths.len() > LIMIT as usize
        {
            return 0;
        }
        // Even a failed exchange spends the observer's one frame.
        c.plan.saved = Some(c.next);
        c.plan.paths.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_path(index: usize) -> usize {
    DOCUMENT.with_borrow(|c| {
        let Some(path) = c.plan.paths.get(index) else {
            return 0;
        };
        if utf16::dui_utf16(path.len()).is_null() {
            return 0;
        }
        utf16::edit(|out| out.copy_from_slice(path));
        path.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_checkpoint(same_url: bool, same_digest: bool, moved: bool) -> u32 {
    DOCUMENT.with_borrow_mut(|c| {
        if !same_url || c.plan.paths.len() > LIMIT as usize {
            return INVALID;
        }
        match c.plan.saved {
            Some(_) if same_digest => SHARE,
            Some(_) => INVALID,
            None if moved => {
                c.plan.saved = Some(c.next);
                RESERVE
            }
            None => FRESH,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_reuse(id: u32, cancelled: bool, same_element: bool) -> bool {
    DOCUMENT.with_borrow_mut(|c| {
        // Tickets are monotonically assigned and cannot be put back. A
        // still-queued ticket from before the exchange is an original.
        let valid = same_element
            && c.plan.targets.get(&id).is_some_and(|path| {
                c.plan
                    .saved
                    .is_some_and(|through| id <= through || !cancelled && c.plan.planned(id, path))
            });
        if !valid {
            c.plan.targets.remove(&id);
        }
        valid
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_has_target(id: u32) -> bool {
    DOCUMENT.with_borrow(|c| c.batch && c.plan.contains(id))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_matches(id: u32) -> bool {
    DOCUMENT.with_borrow(|c| {
        c.batch
            && c.plan
                .targets
                .get(&id)
                .is_some_and(|path| !path.is_empty() && utf16::read(|key| path == key))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_saved(same_digest: bool, same_element: bool) -> bool {
    DOCUMENT.with_borrow(|c| c.plan.saved.is_some() && same_digest && same_element)
}

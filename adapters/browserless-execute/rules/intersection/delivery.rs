//! Registrations outlive individual sweeps. A callback may disconnect or
//! reobserve a target, or start a nested sweep before this one finishes.
//! Only the host keeps the corresponding observer and element alive.
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, VecDeque},
};

#[path = "evidence.rs"]
mod evidence;
use evidence::Evidence;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

type Id = u32;
type Threshold = (bool, u32);

#[derive(Default)]
struct Group {
    targets: BTreeMap<Id, Option<Threshold>>,
    pending: BTreeSet<Id>,
    generation: Id,
}

impl Group {
    fn take_pending(&mut self, generation: Id) -> Option<VecDeque<Id>> {
        if generation == 0 || self.generation != generation {
            return None;
        }
        self.generation = 0;
        Some(std::mem::take(&mut self.pending).into_iter().collect())
    }

    fn remove(&mut self, ticket: Id) {
        self.targets.remove(&ticket);
        self.pending.remove(&ticket);
        if self.pending.is_empty() {
            self.generation = 0;
        }
    }
}

#[derive(Default)]
struct Sweep {
    pending: VecDeque<(Id, VecDeque<Id>)>,
    active: Id,
    targets: VecDeque<Id>,
}

#[derive(Default)]
struct Delivery {
    last_id: Id,
    groups: BTreeMap<Id, Group>,
    order: Vec<Id>,
    sweeps: Vec<Sweep>,
    evidence: Evidence,
}

impl Delivery {
    fn allocate(&mut self) -> Option<Id> {
        self.last_id = self.last_id.checked_add(1)?;
        Some(self.last_id)
    }

    fn enroll(&mut self, id: Id) -> &mut Group {
        self.groups.entry(id).or_insert_with(|| {
            self.order.push(id);
            Group::default()
        })
    }

    fn observer(&mut self) -> Id {
        let Some(id) = self.allocate() else {
            return 0;
        };
        // A registered observer with no targets still participates in scroll
        // sweeps until disconnect. Re-enrollment appends at the end.
        self.enroll(id);
        id
    }

    fn observe(&mut self, id: Id, existing: Id) -> Id {
        if self
            .groups
            .get(&id)
            .is_some_and(|group| group.targets.contains_key(&existing))
        {
            return 0;
        }
        let Some(ticket) = self.allocate() else {
            return 0;
        };
        let group = self.enroll(id);
        if group.pending.is_empty() {
            group.generation = ticket;
        }
        group.targets.insert(ticket, None);
        group.pending.insert(ticket);
        ticket
    }

    fn remove(&mut self, id: Id, ticket: Id) {
        if let Some(group) = self.groups.get_mut(&id) {
            group.remove(ticket);
        }
    }

    fn disconnect(&mut self, id: Id) {
        self.groups.remove(&id);
        self.order.retain(|&next| id != next);
    }

    fn begin(&mut self, id: Id, generation: Id) -> bool {
        let mut sweep = Sweep::default();
        if id == 0 {
            for &target in &self.order {
                let Some(group) = self.groups.get(&target) else {
                    continue;
                };
                if !group.targets.is_empty() {
                    sweep
                        .pending
                        .push_back((target, group.targets.keys().copied().collect()));
                }
            }
        } else {
            let Some(targets) = self
                .groups
                .get_mut(&id)
                .and_then(|group| group.take_pending(generation))
            else {
                return false;
            };
            sweep.pending.push_back((id, targets));
        }
        self.sweeps.push(sweep);
        true
    }

    fn next_group(&mut self) -> Id {
        let Some(sweep) = self.sweeps.last_mut() else {
            return 0;
        };
        while let Some((id, targets)) = sweep.pending.pop_front() {
            if self.groups.contains_key(&id) {
                sweep.active = id;
                sweep.targets = targets;
                return id;
            }
        }
        0
    }

    fn next_target(&mut self) -> Id {
        let Some(sweep) = self.sweeps.last_mut() else {
            return 0;
        };
        let Some(group) = self.groups.get(&sweep.active) else {
            return 0;
        };
        while let Some(ticket) = sweep.targets.pop_front() {
            if group.targets.contains_key(&ticket) {
                return ticket;
            }
        }
        0
    }

    fn changed(&mut self, ticket: Id, next: Threshold) -> bool {
        let Some(group) = self
            .sweeps
            .last()
            .and_then(|sweep| self.groups.get_mut(&sweep.active))
        else {
            return false;
        };
        let Some(last) = group.targets.get_mut(&ticket) else {
            return false;
        };
        last.replace(next) != Some(next)
    }
}

thread_local! {
    static DELIVERY: RefCell<Delivery> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_observer() -> u32 {
    DELIVERY.with_borrow_mut(Delivery::observer)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_active() -> bool {
    DELIVERY.with_borrow(|d| !d.order.is_empty())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_observe(id: u32, existing: u32) -> u32 {
    DELIVERY.with_borrow_mut(|d| d.observe(id, existing))
}

/// Only the first ticket in a new generation requests a JS microtask.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_enqueue(id: u32, ticket: u32) -> bool {
    DELIVERY
        .with_borrow(|d| ticket != 0 && d.groups.get(&id).is_some_and(|g| g.generation == ticket))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_unobserve(id: u32, ticket: u32) {
    DELIVERY.with_borrow_mut(|d| d.remove(id, ticket))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_disconnect(id: u32) {
    DELIVERY.with_borrow_mut(|d| d.disconnect(id))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_begin(id: u32, generation: u32) -> bool {
    DELIVERY.with_borrow_mut(|d| d.begin(id, generation))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_group() -> u32 {
    DELIVERY.with_borrow_mut(Delivery::next_group)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_target() -> u32 {
    DELIVERY.with_borrow_mut(Delivery::next_target)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_end() {
    DELIVERY.with_borrow_mut(|d| {
        d.sweeps.pop();
    });
}

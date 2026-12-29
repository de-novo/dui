//! An observer batch describes both insertions and the subtree at delivery
//! time. Never charge a descendant twice when it has its own insertion
//! record. Original elements can be reinserted repeatedly. A generated
//! element is charged once even if it was disconnected between callbacks.

use std::cell::RefCell;

use super::{
    ELEMENT, FOLLOW, LATE, REMEMBER, TIMER_ADD, TIMER_EDIT, TIMER_REMOVE, TIMER_TEXT, TO_ELEMENT,
    TO_INSERTED, TO_PARENT,
};

pub const FIELDS: [&str; 10] = [
    "addedElementCount",
    "reinsertedElementCount",
    "childListMutationCount",
    "removedElementCount",
    "attributeMutationCount",
    "characterDataMutationCount",
    "shadowHostCount",
    "detachedShippedElementCount",
    "connectedGeneratedCount",
    "detachedGeneratedCount",
];

#[derive(Default)]
struct Mutations {
    generated: u64,
    reinserted: u64,
    lists: u64,
    removed: u64,
    attributes: u64,
    characters: u64,
}

#[derive(Default)]
struct Snapshot {
    shadow: u64,
    generated: u64,
    connected_seen: u64,
}

impl Mutations {
    fn observe(&mut self, name: &[u8], shadow: bool) -> bool {
        // A shadow boundary has its own independently serialized evidence.
        if shadow {
            return false;
        }
        match name {
            b"attributes" => self.attributes += 1,
            b"characterData" => self.characters += 1,
            b"childList" => {
                self.lists += 1;
                return true;
            }
            _ => {}
        }
        false
    }

    fn insert(&mut self, shipped: bool, seen: bool, separate: bool) -> u32 {
        if separate {
            return 0;
        }
        if shipped {
            self.reinserted += 1;
        } else if !seen {
            self.generated += 1;
            return FOLLOW | REMEMBER;
        }
        FOLLOW
    }

    fn values(&self, snapshot: &Snapshot, detached: u32) -> [f64; FIELDS.len()] {
        [
            self.generated + self.reinserted,
            self.reinserted,
            self.lists,
            self.removed,
            self.attributes,
            self.characters,
            snapshot.shadow,
            u64::from(detached),
            snapshot.generated,
            self.generated.saturating_sub(snapshot.connected_seen),
        ]
        .map(|count| count as f64)
    }
}

// There is one instance per worker. No strong or weak DOM handles, tree
// data or application pointers enter the ledger. A new scan only replaces
// connectivity observations, never the cumulative mutation counters.
thread_local! {
    static TOTAL: RefCell<Mutations> = RefCell::default();
    static LIVE: RefCell<Snapshot> = RefCell::default();
}

pub fn observe(name: &[u8], shadow: bool) -> bool {
    TOTAL.with_borrow_mut(|s| s.observe(name, shadow))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_insert(shipped: bool, seen: bool, separate: bool) -> u32 {
    TOTAL.with_borrow_mut(|s| s.insert(shipped, seen, separate))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_remove(descendants: u32) {
    TOTAL.with_borrow_mut(|s| s.removed += 1 + u64::from(descendants));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_scan() {
    LIVE.set(Snapshot::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_live(shipped: bool, seen: bool, shadow: bool) {
    LIVE.with_borrow_mut(|live| {
        live.generated += u64::from(!shipped);
        live.connected_seen += u64::from(seen);
        live.shadow += u64::from(shadow);
    });
}

pub fn values(detached: u32) -> [f64; FIELDS.len()] {
    TOTAL.with_borrow(|s| LIVE.with_borrow(|live| s.values(live, detached)))
}

// Attribute and text changes belong to an existing element. Newly
// inserted element subtrees carry the time of insertion instead.
#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_timer(event: u32, kind: u32, target: u32, late: bool) -> u32 {
    let action = match event {
        TIMER_ADD if kind == ELEMENT => TO_INSERTED,
        TIMER_ADD | TIMER_TEXT => TO_PARENT,
        TIMER_REMOVE if kind == ELEMENT => return 0,
        TIMER_REMOVE | TIMER_EDIT if target == ELEMENT => TO_ELEMENT,
        _ => return 0,
    };
    if late { action | LATE } else { action }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_insertions_count_even_when_a_parent_has_already_been_seen() {
        let mut m = Mutations::default();
        assert!(m.observe(b"childList", false));
        assert!(!m.observe(b"childList", true));
        assert!(!m.observe(b"attributes", true));
        assert!(!m.observe(b"attributes", false));
        assert!(!m.observe(b"characterData", false));
        assert_eq!(m.insert(false, false, false), FOLLOW | REMEMBER);
        assert_eq!(m.insert(true, false, true), 0);
        assert_eq!(m.insert(false, true, false), FOLLOW);
        assert_eq!(m.insert(true, false, false), FOLLOW);
        assert_eq!(m.insert(true, false, false), FOLLOW);
        assert_eq!(
            m.values(&Snapshot::default(), 1),
            [3., 2., 1., 0., 1., 1., 0., 1., 0., 1.]
        );
        let current = Snapshot {
            shadow: 1,
            generated: 2,
            connected_seen: 1,
        };
        assert_eq!(
            m.values(&current, 0),
            [3., 2., 1., 0., 1., 1., 1., 0., 2., 0.]
        );
    }

    #[test]
    fn each_scan_replaces_connectivity_without_resetting_history() {
        TOTAL.set(Mutations::default());
        dui_dom_insert(false, false, false);
        dui_dom_remove(2);
        dui_dom_scan();
        dui_dom_live(true, false, true);
        dui_dom_live(false, true, false);
        assert_eq!(values(0), [1., 0., 0., 3., 0., 0., 1., 0., 1., 0.]);
        dui_dom_scan();
        assert_eq!(values(2), [1., 0., 0., 3., 0., 0., 0., 2., 0., 1.]);
    }

    #[test]
    fn time_marks_distinguish_insertions_from_changes_to_their_parent() {
        use super::super::TEXT;
        assert_eq!(
            dui_dom_timer(TIMER_ADD, ELEMENT, ELEMENT, false),
            TO_INSERTED
        );
        assert_eq!(
            dui_dom_timer(TIMER_ADD, TEXT, ELEMENT, true),
            TO_PARENT | LATE
        );
        assert_eq!(dui_dom_timer(TIMER_TEXT, TEXT, TEXT, false), TO_PARENT);
        assert_eq!(dui_dom_timer(TIMER_REMOVE, ELEMENT, ELEMENT, true), 0);
        assert_eq!(
            dui_dom_timer(TIMER_REMOVE, TEXT, ELEMENT, true),
            TO_ELEMENT | LATE
        );
        assert_eq!(
            dui_dom_timer(TIMER_EDIT, ELEMENT, ELEMENT, false),
            TO_ELEMENT
        );
        assert_eq!(dui_dom_timer(TIMER_EDIT, TEXT, TEXT, false), 0);
    }
}

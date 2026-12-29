//! A save can replace the nodes that made earlier requests. Preserve
//! the opening prefix and any lookup still referenced by a retained read.
use super::{
    dui_read_forget,
    lookup::{dui_lookup_forget, dui_lookup_prior},
    utf16,
};
use std::{cell::RefCell, collections::BTreeSet};

#[derive(Default)]
struct Selection {
    opening: Option<(u32, u32)>,
    /// The caller lays out the document whenever a read asks for it.
    live: bool,
    bound: u32,
    statements: BTreeSet<Vec<u16>>,
    asked: BTreeSet<u32>,
    discarded: u32,
}

impl Selection {
    fn first(&mut self) -> bool {
        utf16::read(|key| {
            if self.statements.contains(key) {
                return false;
            }
            self.statements.insert(key.to_vec())
        })
    }
    fn clear(&mut self) {
        self.statements.clear();
        self.asked.clear();
        self.discarded = 0;
    }
}

thread_local! {
    static SELECTED: RefCell<Selection> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_opened(reads: u32, lookups: u32, live: bool) {
    SELECTED.with_borrow_mut(|selection| {
        selection.opening = Some((reads, lookups));
        selection.live = live;
    });
}

/// Whether the document is open for good and can be laid out at any time. It is
/// not executed again, so no layout of an earlier moment can answer it any more.
pub fn is_open() -> bool {
    SELECTED.with_borrow(|selection| selection.live)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_select() -> bool {
    SELECTED.with_borrow_mut(|s| {
        let Some((_, lookups)) = s.opening else {
            return false;
        };
        s.clear();
        s.bound = lookups.max(dui_lookup_prior());
        true
    })
}

/// A read without a lookup, such as text shaping, carries -1.
#[unsafe(no_mangle)]
pub extern "C" fn dui_read_needed(at: u32, index: i32, removed: bool) -> bool {
    SELECTED.with_borrow_mut(|s| {
        let first = s.first();
        let index = u32::try_from(index).ok();
        let retained = s.opening.is_some_and(|(reads, _)| at < reads)
            || index.is_some_and(|i| i < s.bound)
            || (first && !removed);
        if retained && let Some(i) = index {
            s.asked.insert(i);
        }
        if !retained {
            s.discarded = s.discarded.saturating_add(1);
        }
        retained
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_lookups() {
    // Only commit the discard count after the host has transferred
    // every read. A failing serialization leaves the original list intact.
    SELECTED.with_borrow_mut(|s| {
        dui_read_forget(std::mem::take(&mut s.discarded));
        s.statements.clear();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_needed(index: u32, removed: bool) -> bool {
    SELECTED.with_borrow_mut(|s| {
        let first = s.first();
        let retained = index < s.bound || s.asked.contains(&index) || (first && !removed);
        if !retained {
            dui_lookup_forget();
        }
        retained
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_done() {
    SELECTED.with_borrow_mut(Selection::clear);
}

#[cfg(test)]
mod tests {
    use super::super::{
        KNOWN, LOOKUP_LIMIT, OMIT, READ_LIMIT, UNKNOWN, UNRESOLVED, dui_read_count,
        dui_read_reported, dui_read_sample, dui_read_truncated,
        lookup::{dui_lookup_keep, dui_lookup_next, dui_lookup_reported},
    };
    use super::*;

    #[test]
    fn the_first_report_is_complete_and_later_ones_keep_the_opening_prefix() {
        assert!(!dui_read_select());
        dui_read_opened(1, 2, false);
        assert!(dui_read_select());
        utf16::write("same");
        assert!(dui_read_needed(0, -1, true));
        assert!(dui_read_needed(1, 1, true));
        assert!(!dui_read_needed(2, 3, false));
        utf16::write("live");
        assert!(dui_read_needed(3, 5, false));
        dui_read_lookups();
        assert!(dui_lookup_needed(2, false));
        assert!(!dui_lookup_needed(3, false));
        assert!(dui_lookup_needed(5, true));
        dui_read_done();
        SELECTED.with_borrow(|s| assert!(s.statements.is_empty() && s.asked.is_empty()));
        assert!(dui_read_select());
        assert!(!dui_lookup_needed(5, true));
    }

    #[test]
    fn later_prefix_matches_protect_reads_even_if_the_element_is_gone() {
        dui_read_opened(0, 0, false);
        assert!(super::super::lookup::dui_lookup_advance(
            true, true, false, false
        ));
        assert!(dui_read_select());
        utf16::write("a");
        assert!(dui_read_needed(1, 0, true));
        assert!(!dui_read_needed(2, -1, false));
        utf16::write("b");
        assert!(!dui_read_needed(3, 1, true));
        dui_read_lookups();
        assert!(dui_lookup_needed(0, true));
        assert!(!dui_lookup_needed(1, true));
    }

    #[test]
    fn forgetting_a_removed_node_reopens_both_caps_without_renumbering() {
        for i in 0..READ_LIMIT {
            assert_eq!(dui_read_count(), i + 1);
            assert_eq!(dui_read_sample(i, false, true, false, false), KNOWN);
        }
        for i in 0..LOOKUP_LIMIT {
            assert_eq!(dui_lookup_next(), i);
            assert!(dui_lookup_keep(i));
        }
        // Everything except the last saved node belongs to the opening.
        dui_read_opened(READ_LIMIT - 1, LOOKUP_LIMIT - 1, false);
        assert!(dui_read_select());
        utf16::write("removed");
        assert!(!dui_read_needed(
            READ_LIMIT - 1,
            LOOKUP_LIMIT as i32 - 1,
            true
        ));
        dui_read_lookups();
        assert!(!dui_lookup_needed(LOOKUP_LIMIT - 1, true));
        dui_read_done();

        let replaced = dui_lookup_next();
        assert_eq!(replaced, LOOKUP_LIMIT);
        assert!(dui_lookup_keep(replaced));
        assert_eq!(dui_read_count(), READ_LIMIT + 1);
        assert_eq!(
            dui_read_sample(READ_LIMIT - 1, false, true, false, false),
            KNOWN
        );
        assert!(!dui_lookup_keep(dui_lookup_next()));
        assert_eq!(dui_read_count(), READ_LIMIT + 2);
        assert_eq!(
            dui_read_sample(READ_LIMIT, false, false, false, false),
            OMIT | UNKNOWN | UNRESOLVED
        );
        assert_eq!(dui_read_truncated(), 1);
        assert_eq!(dui_read_reported(), READ_LIMIT + 1);
        assert_eq!(dui_lookup_reported(), LOOKUP_LIMIT + 1);
    }
}

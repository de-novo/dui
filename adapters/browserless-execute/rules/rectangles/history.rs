//! Per-document history for synchronous observations. A known path can
//! request work. Only the full digest can identify a reply, including a
//! failed one. The JS realm retains the reply objects in the assigned slots.
use super::super::{readback::retention, utf16};
use super::{INTERSECTION, MISSING_BOX, NO_REPLY, OBSERVE, RETRY, dui_layout_attempt, wire};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Default)]
struct History {
    scheduled: BTreeSet<Vec<u16>>,
    paths: BTreeSet<Vec<u16>>,
    metrics: BTreeSet<Vec<u16>>,
    intersections: BTreeSet<Vec<u16>>,
    slots: BTreeMap<Vec<u16>, usize>,
    attributes: BTreeSet<u32>,
    large: bool,
    limits: u32,
    missing: u32,
    failed: u32,
    snapshots: u32,
    shared: u32,
    attempts: u32,
    limited: u32,
    skipped: u32,
}

thread_local! { static HISTORY: RefCell<History> = RefCell::default(); }

/// A message of the server starts another bounded piece of work on a document
/// that stays open. What was counted of the work before it stays evidence.
pub(crate) fn renew() {
    super::ATTEMPT.set(0);
    HISTORY.with_borrow_mut(|h| {
        h.slots.clear();
        h.attributes.clear();
        h.large = false;
    });
}

/// Input paths and paths requested by an earlier read have different
/// priority. Both occupy one slot in the same bounded retry set.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_track(kind: u32) {
    utf16::read(|path| {
        HISTORY.with_borrow_mut(|h| match kind {
            super::SCHEDULED => {
                h.scheduled.insert(path.to_vec());
                h.paths.insert(path.to_vec());
            }
            super::LEARNED => {
                h.paths.insert(path.to_vec());
            }
            super::MOVED_METRIC => {
                h.metrics.insert(path.to_vec());
            }
            super::MOVED_TARGET => {
                h.intersections.insert(path.to_vec());
            }
            _ => {}
        })
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_tracked(kind: u32) -> bool {
    utf16::read(|path| {
        HISTORY.with_borrow(|h| match kind {
            super::SCHEDULED => h.scheduled.contains(path),
            super::LEARNED => retention::is_open() || h.paths.contains(path),
            super::MOVED_METRIC => h.metrics.contains(path),
            super::MOVED_TARGET => h.intersections.contains(path),
            _ => false,
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_count(kind: u32) -> usize {
    HISTORY.with_borrow(|h| match kind {
        super::LEARNED => h.paths.len(),
        super::MOVED_TARGET => h.intersections.len(),
        super::REPLIES => h.slots.len(),
        _ => 0,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_compact(enabled: bool) -> bool {
    enabled && HISTORY.with_borrow(|h| !h.large)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_possible(attributes: u32) -> bool {
    HISTORY.with_borrow(|h| h.attributes.contains(&attributes))
}

/// Reserve before sending the message. A failed write or unreadable reply
/// consumes the same layout budget as a successful exchange. Attribute
/// counts from a text probe cannot prove a geometry cache hit.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_slot(reserve: bool, bytes: usize, attributes: f64) -> usize {
    utf16::read(|digest| {
        HISTORY.with_borrow_mut(|h| {
            if let Some(slot) = h.slots.get(digest) {
                return *slot;
            }
            if !reserve || bytes > wire::DECODED || h.slots.len() >= wire::COMPACT_LAYOUTS {
                return 0;
            }
            let slot = h.slots.len() + 1;
            h.slots.insert(digest.to_vec(), slot);
            h.large |= bytes > wire::COMPACT;
            if attributes.is_finite() {
                h.attributes.insert(attributes as u32);
            }
            slot
        })
    })
}

/// A shared answer has already been ruled out. Spend the attempt before
/// asking the host to walk ancestors, even if that walk rejects the read.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_start(purpose: u32) -> u32 {
    if !dui_layout_open(purpose) {
        super::STOP
    } else if super::checks_scroll(purpose) {
        super::CHECK_SCROLL
    } else {
        super::MEASURE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_open(purpose: u32) -> bool {
    let allowed = dui_layout_attempt();
    if purpose == INTERSECTION {
        HISTORY.with_borrow_mut(|h| {
            if allowed {
                h.snapshots += 1;
            } else {
                h.attempts = h.attempts.saturating_add(1);
            }
        });
    }
    allowed
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_share(limited: bool, measured: bool, size_only: bool) -> bool {
    let available = measured && !size_only;
    HISTORY.with_borrow_mut(|h| {
        h.shared = h.shared.saturating_add(1);
        h.limited = h.limited.saturating_add(u32::from(limited && !available));
    });
    available
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_limit(plan: u32, skipped: bool) {
    HISTORY.with_borrow_mut(|h| {
        if plan & OBSERVE != 0 {
            h.limited += 1;
            h.skipped += u32::from(skipped);
        }
        if plan & RETRY != 0 {
            h.limits += 1;
        }
    });
}

pub(super) fn miss(reason: u32) -> u32 {
    HISTORY.with_borrow_mut(|h| {
        if reason == NO_REPLY {
            h.failed += 1;
        } else if reason == MISSING_BOX {
            h.missing += 1;
        }
    });
    reason
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_misses(reason: u32) -> u32 {
    HISTORY.with_borrow(|h| match reason {
        MISSING_BOX => h.missing,
        NO_REPLY => h.failed,
        super::FULL => h.limits,
        _ => 0,
    })
}

pub(crate) fn observations() -> [u32; 5] {
    HISTORY.with_borrow(|h| [h.snapshots, h.shared, h.attempts, h.limited, h.skipped])
}

#[cfg(test)]
mod tests {
    use super::super::{ATTEMPTS, FULL, LEARNED, MOVED_METRIC, MOVED_TARGET, REPLIES, SCHEDULED};
    use super::*;

    #[test]
    fn the_scheduled_set_is_immutable_when_a_metric_learns_another_path() {
        utf16::write("/section");
        dui_layout_track(SCHEDULED);
        dui_layout_track(LEARNED);
        assert_eq!(dui_layout_count(LEARNED), 1);
        assert!(dui_layout_tracked(SCHEDULED));
        assert!(dui_layout_tracked(LEARNED));
        utf16::write("/aside");
        dui_layout_track(LEARNED);
        dui_layout_track(MOVED_METRIC);
        assert!(!dui_layout_tracked(SCHEDULED));
        assert!(dui_layout_tracked(LEARNED));
        assert_eq!(dui_layout_count(LEARNED), 2);
        assert!(!dui_layout_tracked(MOVED_TARGET));
        assert!(dui_layout_tracked(MOVED_METRIC));
        dui_layout_track(MOVED_TARGET);
        assert_eq!(dui_layout_count(MOVED_TARGET), 1);
    }

    #[test]
    fn a_failed_reply_still_owns_its_slot_and_a_large_request_ends_compact_mode() {
        assert!(!dui_layout_compact(false));
        assert!(dui_layout_compact(true));
        utf16::write("probe");
        assert_eq!(dui_layout_slot(true, wire::COMPACT, f64::NAN), 1);
        assert!(!dui_layout_possible(0));
        assert!(dui_layout_compact(true));
        utf16::write("document");
        assert_eq!(dui_layout_slot(true, wire::COMPACT + 1, 0.), 2);
        assert!(dui_layout_possible(0));
        assert!(!dui_layout_compact(true));
        utf16::write("different");
        assert_eq!(dui_layout_slot(false, 0, 0.), 0);
        assert_eq!(dui_layout_slot(true, wire::DECODED + 1, 1.), 0);
        assert!(!dui_layout_possible(1));
        for i in 3..=wire::COMPACT_LAYOUTS {
            utf16::write(&i.to_string());
            assert_eq!(dui_layout_slot(true, 10, 0.), i);
        }
        assert_eq!(dui_layout_count(REPLIES), wire::COMPACT_LAYOUTS);
        utf16::write("over");
        assert_eq!(dui_layout_slot(true, 1, 0.), 0);
        utf16::write("probe");
        assert_eq!(dui_layout_slot(false, 0, 0.), 1);
        assert_eq!(dui_layout_slot(true, 0, 0.), 1);
        assert!(!dui_layout_compact(true));
    }

    #[test]
    fn another_message_renews_the_layouts_and_keeps_what_was_missing() {
        for i in 0..=ATTEMPTS {
            assert_eq!(dui_layout_attempt(), i < ATTEMPTS);
        }
        utf16::write("document");
        assert_eq!(dui_layout_slot(true, wire::COMPACT + 1, 7.), 1);
        miss(NO_REPLY);
        renew();
        assert!(dui_layout_attempt());
        assert_eq!(dui_layout_count(REPLIES), 0);
        assert!(dui_layout_compact(true) && !dui_layout_possible(7));
        utf16::write("document");
        assert_eq!(dui_layout_slot(false, 0, 0.), 0);
        assert_eq!(dui_layout_misses(NO_REPLY), 1);
    }

    #[test]
    fn a_shared_sweep_reports_limits_separately_from_retry_misses() {
        for _ in 0..ATTEMPTS {
            assert!(dui_layout_open(INTERSECTION));
        }
        assert!(!dui_layout_open(INTERSECTION));
        dui_layout_limit(OBSERVE, true);
        dui_layout_limit(RETRY, false);
        assert!(dui_layout_share(true, true, false));
        assert!(!dui_layout_share(true, true, true));
        miss(NO_REPLY);
        miss(MISSING_BOX);
        miss(MISSING_BOX);
        assert_eq!(dui_layout_misses(FULL), 1);
        assert_eq!(dui_layout_misses(NO_REPLY), 1);
        assert_eq!(dui_layout_misses(MISSING_BOX), 2);
        assert_eq!(observations(), [ATTEMPTS, 2, 1, 2, 1]);
    }
}

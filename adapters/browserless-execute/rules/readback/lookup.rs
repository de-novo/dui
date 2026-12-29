//! Replay only the matching prefix. A rejected repeat invalidates its
//! raw path even if the next document has a perfectly valid box there.
use super::{
    CHECK_REPEAT, COUNTS, LIVE_FLOW, LIVE_LATER, LIVE_RECTANGLE, LIVE_SIZE, LOOKUP_LIMIT,
    MISSING_FLOW, NO_FLOW, PRIOR, REMEMBER, STORED, USE_BOX, USE_SIZE, increment, utf16,
};
use std::{cell::RefCell, collections::BTreeSet};

#[derive(Default)]
struct Cursor {
    prior: u32,
    diverged: bool,
    pending_repeat: bool,
    measured: BTreeSet<Vec<u16>>,
    unsafe_paths: BTreeSet<Vec<u16>>,
}

thread_local! {
    static CURSOR: RefCell<Cursor> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_round(round: f64) -> f64 {
    if round.is_finite() { round } else { 0. }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_next() -> u32 {
    COUNTS.with_borrow_mut(|c| {
        let index = c.lookups;
        increment(&mut c.lookups);
        index
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_keep(index: u32) -> bool {
    COUNTS.with_borrow(|c| index.saturating_sub(c.removed_lookups) < LOOKUP_LIMIT)
}

pub(super) fn dui_lookup_forget() {
    COUNTS.with_borrow_mut(|c| {
        increment(&mut c.removed_lookups);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_reported() -> u32 {
    COUNTS.with_borrow(|c| c.lookups.saturating_sub(c.removed_lookups))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_prior() -> u32 {
    CURSOR.with_borrow(|c| c.prior)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_aligned() -> bool {
    CURSOR.with_borrow(|c| !c.diverged)
}

pub(super) fn dui_lookup_advance(
    path: bool,
    attachment: bool,
    live: bool,
    registration: bool,
) -> bool {
    CURSOR.with_borrow_mut(|c| {
        if c.diverged || !path || !attachment || (live && !registration) {
            return false;
        }
        increment(&mut c.prior);
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_displaced(same: bool) {
    if same {
        return;
    }
    CURSOR.with_borrow_mut(|c| {
        utf16::read(|key| {
            c.unsafe_paths.insert(key.to_vec());
        })
    });
}

/// Store a path only for a visible, stable, already measured rectangle.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_remember(
    repeatable: bool,
    measured: bool,
    at_read: bool,
    size_only: bool,
    hidden: bool,
    inline: bool,
) -> bool {
    if !repeatable || !measured || at_read || size_only || hidden || inline {
        return false;
    }
    CURSOR.with_borrow_mut(|c| {
        utf16::read(|key| {
            c.measured.insert(key.to_vec());
        })
    });
    true
}

/// A mismatch after a cached read, or a new read of an already measured
/// path, cannot fall back to a different sibling at the old address.
fn dui_lookup_miss(invalidated: bool, rectangle: bool) -> bool {
    CURSOR.with_borrow_mut(|c| {
        utf16::read(|key| {
            if invalidated || (!c.diverged && rectangle && c.measured.contains(key)) {
                c.unsafe_paths.insert(key.to_vec());
            }
            c.diverged = true;
            c.unsafe_paths.contains(key)
        })
    })
}

fn dui_lookup_candidate(rectangle: bool, prior: bool, sampled: bool) -> bool {
    rectangle && prior && sampled && dui_lookup_aligned()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_repeatable(connected: bool, stationary: bool, through: f64) -> bool {
    connected && stationary && COUNTS.with_borrow(|c| f64::from(c.reads) > through)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_fresh(
    same_style: bool,
    same_url: bool,
    scrolled: bool,
    x: bool,
    y: bool,
) -> bool {
    same_style && same_url && !scrolled && !x && !y
}

/// The host gets the original ordinal from a weak key on the live element.
/// Extra reads reference that ordinal without consuming a prior lookup.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_reuse(read: u32, fresh: bool, path: bool, api: bool) -> bool {
    CURSOR.with_borrow_mut(|c| {
        if c.diverged || read == 0 || !fresh || !path || !api {
            return false;
        }
        c.pending_repeat = true;
        true
    })
}

/// Check the interval *after* an extra read, even for a subsequent
/// non-rectangle lookup. A mutation invalidates the next raw path too.
fn dui_lookup_invalidated(current: bool) -> bool {
    CURSOR.with_borrow_mut(|c| std::mem::take(&mut c.pending_repeat) && !current)
}

/// Run before consulting the public isConnected getter. An invalidated
/// repeat takes precedence over a matching prior occurrence.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_prepare(
    current: bool,
    bounds: bool,
    rects: bool,
    prior: bool,
    sampled: bool,
) -> bool {
    let rectangle = bounds || rects;
    if dui_lookup_invalidated(current) {
        dui_lookup_miss(true, rectangle);
    }
    dui_lookup_candidate(rectangle, prior, sampled)
}

/// Consuming the next prior occurrence wins over a repeat, including
/// when it names the same path with a different settled box.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_route(
    path: bool,
    attachment: bool,
    live: bool,
    registration: bool,
    repeatable: bool,
) -> u32 {
    if dui_lookup_advance(path, attachment, live, registration) {
        if repeatable { PRIOR | REMEMBER } else { PRIOR }
    } else if repeatable && dui_lookup_aligned() {
        CHECK_REPEAT
    } else {
        0
    }
}

/// A rejected repeat or mismatched occurrence ends alignment for all
/// future lookups. Only an unambiguous path can still be queried.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_fallback(bounds: bool, rects: bool) -> bool {
    !dui_lookup_miss(false, bounds || rects)
}

/// Which layout answers a lookup. A document that stays open is laid out at the
/// read itself. An observer asks for its own kind of sample after the lookup,
/// and a resize callback already has the layout of its delivery.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_live(read: bool, allow_size: bool, delivery: bool) -> u32 {
    if delivery || !super::retention::is_open() {
        STORED
    } else if !read {
        LIVE_LATER
    } else if allow_size {
        LIVE_SIZE
    } else {
        LIVE_RECTANGLE
    }
}

/// A settled flow only schedules a live check. A resize registration
/// needs the settled box itself, and delivery already uses its own box.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_flow(delivery: bool, flow: bool, registered: bool, live: bool) -> u32 {
    if delivery || !flow || registered {
        NO_FLOW
    } else if live {
        LIVE_FLOW
    } else {
        MISSING_FLOW
    }
}

/// A delivered size can be used without a matching previous lookup.
/// A size from the prior run requires alignment and never proves position.
fn dui_lookup_geometry(
    size_only: bool,
    finite: bool,
    allow_size: bool,
    delivery: bool,
    bounding: bool,
) -> u32 {
    if !size_only {
        return if finite { USE_BOX } else { 0 };
    }
    if !delivery && !dui_lookup_aligned() {
        return 0;
    }
    let mut result = if allow_size { USE_BOX } else { 0 };
    if !delivery && bounding {
        result |= USE_SIZE;
    }
    result
}

/// A scroll-flow hint is never itself an answer. A callback's box
/// comes directly from the live bridge. Stored feedback requires an
/// explicit boolean sizeOnly marker.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_answer(
    flow: u32,
    has_flow: bool,
    delivery: bool,
    size_marker: bool,
    size_flag: bool,
    finite: bool,
    allow_size: bool,
    bounding: bool,
) -> u32 {
    match flow {
        LIVE_FLOW if has_flow => USE_BOX,
        NO_FLOW => dui_lookup_geometry(
            if delivery { size_flag } else { size_marker },
            finite,
            allow_size,
            delivery,
            bounding,
        ),
        _ => 0,
    }
}

/// Whether a question may be answered with the box that an element has only once the page was
/// drawn for the first time. A browser calls an observer of intersections after that. Any
/// other read can come before, in the same document, and find another size. The box holds for
/// a page that was at its top when it was drawn.
#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_after_frame(intersection: bool) -> bool {
    intersection && !super::super::scroll::scrolled_by_the_page()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_lookup_intersection(
    moved: bool,
    intersection: bool,
    resized: bool,
    connected: bool,
) -> bool {
    moved && (intersection || (resized && connected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_rounds_fall_back_without_rounding_finite_input() {
        for value in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
            assert_eq!(dui_lookup_round(value), 0.);
        }
        for value in [0., -0., -2.5, 1.25] {
            assert_eq!(dui_lookup_round(value).to_bits(), value.to_bits());
        }
    }

    #[test]
    fn only_a_document_that_stays_open_is_laid_out_at_every_read() {
        use super::super::retention::dui_read_opened;
        assert_eq!(dui_lookup_live(true, false, false), STORED);
        dui_read_opened(0, 0, false);
        assert_eq!(dui_lookup_live(true, false, false), STORED);
        dui_read_opened(0, 0, true);
        assert_eq!(dui_lookup_live(true, false, false), LIVE_RECTANGLE);
        assert_eq!(dui_lookup_live(true, true, false), LIVE_SIZE);
        assert_eq!(dui_lookup_live(false, false, false), LIVE_LATER);
        assert_eq!(dui_lookup_live(true, false, true), STORED);
    }

    #[test]
    fn forgetting_a_lookup_does_not_reuse_its_number() {
        for next in 0..=LOOKUP_LIMIT {
            let index = dui_lookup_next();
            assert_eq!(index, next);
            assert_eq!(dui_lookup_keep(index), index < 4096);
        }
        dui_lookup_forget();
        dui_lookup_forget();
        assert_eq!(dui_lookup_reported(), 4095);
        let index = dui_lookup_next();
        assert_eq!(index, 4097);
        assert!(dui_lookup_keep(index));
        assert!(!dui_lookup_keep(dui_lookup_next()));
    }

    #[test]
    fn the_previous_prefix_can_be_consumed_only_once() {
        assert!(dui_lookup_candidate(true, true, true));
        assert!(!dui_lookup_advance(true, true, true, false));
        assert!(!dui_lookup_advance(true, false, false, true));
        assert_eq!(dui_lookup_prior(), 0);
        assert!(dui_lookup_advance(true, true, false, false));
        assert_eq!(dui_lookup_prior(), 1);
        utf16::write("/old");
        dui_lookup_displaced(false);
        utf16::write("/other");
        assert!(!dui_lookup_miss(false, true));
        assert!(!dui_lookup_advance(true, true, true, true));
        assert!(!dui_lookup_candidate(true, true, true));
        utf16::write("/old");
        assert!(dui_lookup_miss(false, false));
        assert_eq!(dui_lookup_prior(), 1);
    }

    #[test]
    fn rejected_repeats_and_scroll_changes_block_reuse() {
        assert!(!dui_lookup_candidate(false, true, true));
        assert!(!dui_lookup_candidate(true, false, true));
        assert!(!dui_lookup_candidate(true, true, false));
        assert!(!dui_lookup_repeatable(true, true, 0.));
        super::super::dui_read_count();
        assert!(dui_lookup_repeatable(true, true, 0.));
        assert!(!dui_lookup_repeatable(true, true, 1.));
        assert!(!dui_lookup_repeatable(false, true, 0.));
        assert!(!dui_lookup_repeatable(true, false, 0.));
        assert!(!dui_lookup_fresh(false, true, false, false, false));
        assert!(!dui_lookup_fresh(true, true, true, false, false));
        assert!(!dui_lookup_fresh(true, true, false, true, false));
        assert!(!dui_lookup_fresh(true, true, false, false, true));
        assert!(!dui_lookup_fresh(true, false, false, false, false));
        assert!(dui_lookup_fresh(true, true, false, false, false));
        utf16::write("/a");
        assert!(!dui_lookup_remember(
            false, true, false, false, false, false
        ));
        assert!(!dui_lookup_remember(
            true, false, false, false, false, false
        ));
        assert!(!dui_lookup_remember(true, true, true, false, false, false));
        assert!(!dui_lookup_remember(true, true, false, true, false, false));
        assert!(!dui_lookup_remember(true, true, false, false, true, false));
        assert!(!dui_lookup_remember(true, true, false, false, false, true));
        assert!(dui_lookup_remember(true, true, false, false, false, false));
        assert!(dui_lookup_miss(false, true));
        utf16::write("/b");
        assert!(dui_lookup_miss(true, false));
    }

    #[test]
    fn only_a_fresh_match_on_the_same_node_path_and_api_can_repeat() {
        assert!(dui_lookup_advance(true, true, true, true));
        let read = super::super::dui_read_count();
        // No WeakMap entry for this element, even at a previously used path.
        assert!(!dui_lookup_reuse(0, true, true, true));
        assert!(!dui_lookup_reuse(read, false, true, true));
        assert!(!dui_lookup_reuse(read, true, false, true));
        assert!(!dui_lookup_reuse(read, true, true, false));
        assert!(!dui_lookup_invalidated(false));
        for _ in 0..2 {
            assert!(dui_lookup_reuse(read, true, true, true));
            super::super::dui_read_count();
            assert!(!dui_lookup_invalidated(true));
            assert_eq!(dui_lookup_prior(), 1);
        }
        assert!(dui_lookup_advance(true, true, true, true));
        assert_eq!(dui_lookup_prior(), 2);
    }

    #[test]
    fn a_change_after_an_extra_read_taints_the_next_path_but_no_others() {
        let read = super::super::dui_read_count();
        assert!(dui_lookup_reuse(read, true, true, true));
        assert!(dui_lookup_invalidated(false));
        assert!(!dui_lookup_invalidated(false));
        utf16::write("/next");
        assert!(dui_lookup_miss(true, false));
        assert!(!dui_lookup_reuse(read, true, true, true));
        assert!(dui_lookup_miss(false, false));
        utf16::write("/unrelated");
        assert!(!dui_lookup_miss(false, false));
    }

    #[test]
    fn flow_hints_request_live_geometry_only_for_ordinary_lookups() {
        assert_eq!(dui_lookup_flow(false, true, false, true), LIVE_FLOW);
        assert_eq!(dui_lookup_flow(false, true, false, false), MISSING_FLOW);
        assert_eq!(dui_lookup_flow(false, true, true, true), NO_FLOW);
        assert_eq!(dui_lookup_flow(true, true, false, true), NO_FLOW);
        assert_eq!(dui_lookup_flow(false, false, false, true), NO_FLOW);
        let source =
            |flow, present| dui_lookup_answer(flow, present, false, false, false, true, true, true);
        assert_eq!(source(LIVE_FLOW, false), 0);
        assert_eq!(source(LIVE_FLOW, true), USE_BOX);
        assert_eq!(source(MISSING_FLOW, true), 0);
        assert_eq!(source(NO_FLOW, false), USE_BOX);
    }

    #[test]
    fn a_box_of_the_drawn_page_is_for_observers_of_a_page_at_its_top() {
        use super::super::super::{scroll, tasks};
        assert!(dui_lookup_after_frame(true));
        assert!(!dui_lookup_after_frame(false));
        tasks::dui_task_sweep(true);
        scroll::dui_scroll_viewport(0., 400., scroll::INSTANT);
        tasks::dui_task_sweep(false);
        assert!(dui_lookup_after_frame(true));
        scroll::dui_scroll_viewport(0., 0., scroll::INSTANT);
        assert!(!dui_lookup_after_frame(true));
    }

    #[test]
    fn a_cached_node_cannot_displace_a_prior_match_or_hide_a_mutation() {
        utf16::write("/a");
        assert!(dui_lookup_prepare(false, true, false, true, true));
        assert_eq!(
            dui_lookup_route(true, true, false, true, true),
            PRIOR | REMEMBER
        );
        assert_eq!(
            dui_lookup_route(false, true, false, true, true),
            CHECK_REPEAT
        );
        assert!(dui_lookup_reuse(1, true, true, true));
        utf16::write("/b");
        assert!(!dui_lookup_prepare(false, false, false, true, true));
        assert_eq!(dui_lookup_route(true, true, false, true, false), 0);
        assert!(!dui_lookup_fallback(false, false));
        assert_eq!(dui_lookup_prior(), 1);
        utf16::write("/c");
        assert!(dui_lookup_fallback(true, false));
    }

    #[test]
    fn size_only_and_detached_observations_never_authorize_a_rectangle() {
        let size = || dui_lookup_geometry(true, false, false, false, true);
        assert_eq!(size(), USE_SIZE);
        assert_eq!(
            dui_lookup_geometry(false, true, false, false, false),
            USE_BOX
        );
        assert!(!dui_lookup_intersection(true, false, true, false));
        assert!(dui_lookup_intersection(true, true, false, false));
        assert!(!dui_lookup_intersection(false, true, true, true));
        dui_lookup_miss(false, false);
        assert_eq!(size(), 0);
        assert_eq!(dui_lookup_geometry(true, false, true, true, false), USE_BOX);
    }
}

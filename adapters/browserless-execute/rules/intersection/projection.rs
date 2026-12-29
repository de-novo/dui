//! Project a measured target into its current viewport. A moved observer
//! may read its own visual sample but cannot update the settled rectangle.
use super::super::readback::retention;
use super::{AFTER_RESIZE, INITIAL, LAYOUT_BOX, LIVE_READ, MARK_INTERSECTION, NO_BOX, VISUAL_BOX};
use std::cell::Cell;

/// A frame can have the same XPath as a measured top-level node. For an
/// explicit root the two boxes alone cannot establish containment, either.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_source(
    target: bool,
    present: bool,
    document: bool,
    own: bool,
    same: bool,
    contains: bool,
) -> u32 {
    if !target && (!present || document) {
        return super::VIEWPORT;
    }
    if present && own && (target || (!same && contains)) {
        LAYOUT_BOX
    } else {
        NO_BOX
    }
}

/// Advance one lookup using only a fact supplied by the previous host
/// operation. The caller owns the step so a reentrant measurement cannot
/// advance an outer request. Missing boxes must stop before margin parsing.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_project(step: u32, fact: i32) -> u32 {
    use super::{
        CHECK_ROOT, CHECK_TARGET, HIT, MARGIN, MEASURE, MISS, READ_ROOT, READ_TARGET,
        READ_VIEWPORT, ROOT, TARGET, VIEWPORT,
    };
    match step {
        CHECK_TARGET if fact == LAYOUT_BOX as i32 => READ_TARGET,
        READ_TARGET if fact == 1 => CHECK_ROOT,
        CHECK_TARGET | READ_TARGET => TARGET,
        CHECK_ROOT if fact == VIEWPORT as i32 => READ_VIEWPORT,
        CHECK_ROOT if fact == LAYOUT_BOX as i32 => READ_ROOT,
        READ_ROOT | READ_VIEWPORT if fact == 1 => MEASURE,
        CHECK_ROOT | READ_ROOT | READ_VIEWPORT => ROOT,
        MEASURE if fact == 1 => HIT,
        MEASURE if fact == 0 => MISS,
        _ => MARGIN,
    }
}

/// Only terminal values can become image and observer evidence.
pub fn outcomes() -> std::collections::BTreeMap<u32, &'static str> {
    use super::{HIT, MARGIN, MISS, ROOT, TARGET};
    std::collections::BTreeMap::from([
        (TARGET, "target"),
        (ROOT, "root"),
        (MARGIN, "margin"),
        (HIT, "intersecting"),
        (MISS, "not-intersecting"),
    ])
}

/// A nonzero margin cannot be propagated through an unmeasured clip.
/// A proven display:none target has no intersection to expand.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_ancestors(margins: bool, hidden: bool) -> bool {
    margins && !hidden
}

/// A box of the settled page has no visual rectangle while an animation moves it. The
/// clock origin is a moment at which its position is exact, so that check asks for the
/// page as it is now.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_read(
    observer: bool,
    resized: bool,
    live: bool,
    moved: bool,
    disconnected: bool,
    delivery: bool,
    flow: bool,
    moving: bool,
    now: f64,
) -> u32 {
    let open = retention::is_open();
    let starting = moving && now == 0.0;
    let mut flags = 0;
    if live && (open || observer && (moved || starting)) && !disconnected && !delivery && !flow {
        flags |= LIVE_READ;
    }
    if observer {
        flags |= MARK_INTERSECTION;
        if resized {
            flags |= AFTER_RESIZE;
        }
    }
    flags
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_sample(
    viewport_x: f64,
    viewport_y: f64,
    anchored: bool,
    now: f64,
    count: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> u32 {
    if (viewport_x != 0.0 || viewport_y != 0.0) && anchored {
        return NO_BOX;
    }
    if now == 0.0 && count == 4 && [x, y, w, h].iter().all(|n| n.is_finite()) {
        return INITIAL;
    }
    LAYOUT_BOX
}

thread_local! {
    static RECT:Cell<[f64;4]>=const{Cell::new([0.0;4])};
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_rect(
    measured: bool,
    hidden: bool,
    visual: bool,
    required: bool,
    unresolved: bool,
    offset: bool,
    scroll_x: f64,
    scroll_y: f64,
    ancestor_x: f64,
    ancestor_y: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    vx: f64,
    vy: f64,
    vw: f64,
    vh: f64,
) -> u32 {
    if hidden {
        RECT.set([0.0; 4]);
        return super::HIDDEN_BOX;
    }
    let use_visual = visual || required;
    if !measured || !offset || use_visual && unresolved {
        return NO_BOX;
    }
    let [left, top, width, height] = if use_visual {
        [vx, vy, vw, vh]
    } else {
        [x, y, w, h]
    };
    RECT.set([
        left - scroll_x - ancestor_x,
        top - scroll_y - ancestor_y,
        width,
        height,
    ]);
    if use_visual { VISUAL_BOX } else { LAYOUT_BOX }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_coordinate(index: usize) -> f64 {
    RECT.get().get(index).copied().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_target_never_reads_the_root_or_the_margin() {
        use super::super::{
            CHECK_ROOT, CHECK_TARGET, MEASURE, READ_ROOT, READ_TARGET, READ_VIEWPORT, ROOT, TARGET,
            VIEWPORT,
        };
        let next = dui_intersection_project;
        assert_eq!(next(CHECK_TARGET, NO_BOX as i32), TARGET);
        assert_eq!(next(CHECK_TARGET, LAYOUT_BOX as i32), READ_TARGET);
        assert_eq!(next(READ_TARGET, 0), TARGET);
        assert_eq!(next(READ_TARGET, 1), CHECK_ROOT);
        assert_eq!(next(CHECK_ROOT, NO_BOX as i32), ROOT);
        assert_eq!(next(CHECK_ROOT, LAYOUT_BOX as i32), READ_ROOT);
        assert_eq!(next(CHECK_ROOT, VIEWPORT as i32), READ_VIEWPORT);
        assert_eq!(next(READ_ROOT, 0), ROOT);
        assert_eq!(next(READ_ROOT, 1), MEASURE);
        assert_eq!(next(READ_VIEWPORT, 1), MEASURE);
        let labels = outcomes();
        assert_eq!(labels[&TARGET], "target");
        assert_eq!(labels[&ROOT], "root");
        assert_eq!(labels[&next(MEASURE, -1)], "margin");
        assert_eq!(labels[&next(MEASURE, 0)], "not-intersecting");
        assert_eq!(labels[&next(MEASURE, 1)], "intersecting");
    }
    #[test]
    fn explicit_roots_require_the_measured_document_and_strict_containment() {
        let source = dui_intersection_source;
        assert_eq!(source(true, true, false, false, false, false), NO_BOX);
        assert_eq!(source(true, true, false, true, false, false), LAYOUT_BOX);
        assert_eq!(
            source(false, false, false, false, false, false),
            super::super::VIEWPORT
        );
        assert_eq!(
            source(false, true, true, false, false, true),
            super::super::VIEWPORT
        );
        for (own, same, contains) in [
            (false, false, true),
            (true, true, true),
            (true, false, false),
        ] {
            assert_eq!(source(false, true, false, own, same, contains), NO_BOX);
        }
        assert_eq!(source(false, true, false, true, false, true), LAYOUT_BOX);
        assert!(dui_intersection_ancestors(true, false));
        assert!(!dui_intersection_ancestors(true, true));
        assert!(!dui_intersection_ancestors(false, false));
    }

    #[test]
    fn only_a_moved_live_observer_without_a_specific_read_needs_a_new_sample() {
        let check = |target, disconnected, delivered, flow| {
            dui_intersection_read(
                target,
                true,
                true,
                true,
                disconnected,
                delivered,
                flow,
                false,
                0.,
            )
        };
        assert_eq!(check(false, false, false, false), 0);
        assert_eq!(
            check(true, false, false, false),
            MARK_INTERSECTION | AFTER_RESIZE | LIVE_READ
        );
        for (d, c, f) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert_eq!(check(true, d, c, f), MARK_INTERSECTION | AFTER_RESIZE);
        }
    }
    #[test]
    fn an_unmoved_target_is_sampled_only_while_it_animates_at_the_clock_origin() {
        let live = |live, moving, now| {
            dui_intersection_read(true, false, live, false, false, false, false, moving, now)
                & LIVE_READ
                != 0
        };
        assert!(live(true, true, 0.));
        assert!(!live(false, true, 0.));
        assert!(!live(true, false, 0.));
        assert!(!live(true, true, 1.));
        assert!(!live(true, true, f64::NAN));
    }
    #[test]
    fn a_document_that_stays_open_is_sampled_at_every_moment_of_its_clock() {
        let read = |observer, moving, now, flow| {
            dui_intersection_read(
                observer, false, true, false, false, false, flow, moving, now,
            )
        };
        assert_eq!(read(true, false, 1., false), MARK_INTERSECTION);
        retention::dui_read_opened(0, 0, true);
        assert_eq!(read(true, false, 1., false), MARK_INTERSECTION | LIVE_READ);
        assert_eq!(read(true, true, 0., false), MARK_INTERSECTION | LIVE_READ);
        assert_eq!(read(false, false, 1., false), LIVE_READ);
        assert_eq!(read(true, true, 0., true), MARK_INTERSECTION);
    }
    #[test]
    fn the_clock_origin_layout_is_local_and_requires_every_visual_dimension() {
        let read = |scroll, now, width| {
            dui_intersection_sample(scroll, 0., true, now, 4, 3., 1., width, 7.)
        };
        assert_eq!(read(1., 0., 2.), NO_BOX);
        assert_eq!(read(0., 1., 2.), LAYOUT_BOX);
        assert_eq!(read(0., 0., f64::NAN), LAYOUT_BOX);
        assert_eq!(read(0., 0., 2.), INITIAL);
    }
    #[test]
    fn unknown_layout_stays_distinct_from_hidden_or_projected_geometry() {
        let project = |hidden, visual, unresolved, offset| {
            dui_intersection_rect(
                true, hidden, visual, false, unresolved, offset, 1., 2., 3., 4., 10., 20., 30.,
                40., 15., 23., 14., 7.,
            )
        };
        assert_eq!(project(false, true, true, true), NO_BOX);
        assert_eq!(project(false, false, false, false), NO_BOX);
        assert_eq!(project(true, true, true, false), super::super::HIDDEN_BOX);
        assert_eq!(RECT.get(), [0.; 4]);
        assert_eq!(project(false, false, false, true), LAYOUT_BOX);
        assert_eq!(RECT.get(), [6., 14., 30., 40.]);
        assert_eq!(project(false, true, false, true), VISUAL_BOX);
        assert_eq!(RECT.get(), [11., 17., 14., 7.]);
    }
}

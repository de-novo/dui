//! Scroll proofs are local to the observed document. Keep the viewport
//! offset here. Event dispatch and the identity of elements stay in the host.
use super::{protocol::protocol, utf16};
use std::cell::Cell;

#[path = "scroll/style.rs"]
pub mod style;

pub const METHODS: &[&str] = &["scroll", "scrollTo", "scrollBy"];
pub const BEHAVIORS: &[&str] = &["auto", "instant", "smooth"];
pub const ALIGNMENTS: &[&str] = &["start", "center", "end", "nearest"];
pub const CONTAINERS: &[&str] = &["all", "nearest"];

protocol! {
    STAY=0, MOVE=1, UNKNOWN=2, INVALID=3,
    AUTO=0, INSTANT=1, SMOOTH=2,
    START=0,CENTER=1,END=2,NEAREST=3,
}

thread_local! {
    static VIEW: Cell<[f64;2]>=const {Cell::new([0.,0.])};
    static UNRESOLVED: Cell<u32>=const {Cell::new(0)};
    static SCROLLED: Cell<bool>=const {Cell::new(false)};
}

/// Whether the page itself has scrolled the viewport. The visit of the whole page for its
/// observers comes after it was drawn and does not count.
pub(super) fn scrolled_by_the_page() -> bool {
    SCROLLED.get()
}

/// Zero arguments use an empty dictionary. The two-coordinate overload
/// must not inspect properties of either argument during overload selection.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_arity(count: usize, empty: bool, object: bool) -> u32 {
    if count >= 2 {
        2
    } else if count == 0 || empty {
        0
    } else if object {
        1
    } else {
        INVALID
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_relative(method: usize) -> bool {
    METHODS.get(method) == Some(&"scrollBy")
}

/// The host transfers the index in the generated enum, with -1 for a
/// supplied unknown member. Omission selects a default only in Rust.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_behavior(given: bool, index: u32) -> u32 {
    if !given {
        AUTO
    } else if index < BEHAVIORS.len() as u32 {
        index
    } else {
        INVALID
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_alignment(
    given: bool,
    index: u32,
    horizontal: bool,
    truthy: bool,
    null_input: bool,
) -> u32 {
    if given {
        index
    } else if horizontal {
        NEAREST
    } else if truthy || null_input {
        START
    } else {
        END
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_container(given: bool, index: u32) -> u32 {
    if given { index } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_target(attached: bool, own_document: bool) -> u32 {
    if attached && own_document { MOVE } else { STAY }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_unresolved() -> u32 {
    let count = UNRESOLVED.get().saturating_add(1);
    UNRESOLVED.set(count);
    count
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_view(axis: usize) -> f64 {
    VIEW.get().get(axis).copied().unwrap_or(f64::NAN)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_viewport(x: f64, y: f64, behavior: u32) -> u32 {
    if !matches!(behavior, AUTO | INSTANT | SMOOTH) {
        return INVALID;
    }
    if !x.is_finite() || !y.is_finite() {
        return UNKNOWN;
    }
    let next = [nonnegative(x), nonnegative(y)];
    if next == VIEW.get() {
        return STAY;
    }
    if behavior == SMOOTH {
        return UNKNOWN;
    }
    VIEW.set(next);
    if !super::tasks::sweeping() {
        SCROLLED.set(true);
    }
    MOVE
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_extent(
    extent: f64,
    hidden: bool,
    inside: bool,
    at: f64,
    size: f64,
) -> f64 {
    if hidden || inside || !at.is_finite() || !size.is_finite() {
        extent
    } else {
        extent.max(at + size)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_bound(scroll: f64, client: f64) -> f64 {
    if client.is_finite() && scroll.is_finite() && client >= 0. && scroll >= client {
        scroll - client
    } else {
        f64::NAN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_aligned(
    flow: bool,
    identical: bool,
    lookups: bool,
    aligned: bool,
) -> bool {
    flow || identical && (!lookups || aligned)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_uses_offset(flow: bool, relative: bool, implicit: bool) -> bool {
    flow && (relative || implicit)
}

/// Current bounds cannot reconstruct an earlier nonzero offset after a
/// resize. If that offset is stale, even a finite delta has no destination.
#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_offset_known(moved: bool, current: bool) -> bool {
    !moved || current
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_coordinate(
    relative: bool,
    omitted: bool,
    current: f64,
    value: f64,
) -> f64 {
    if omitted {
        current
    } else if relative {
        current + value
    } else {
        value
    }
}

// CSSOM View clamps even a negative zero to a positive origin. A page
// can tell the two apart with Object.is.
fn nonnegative(value: f64) -> f64 {
    if value <= 0. { 0. } else { value }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_clip(position: f64, bound: f64) -> f64 {
    if position.is_nan() || bound.is_nan() {
        return f64::NAN;
    }
    nonnegative(position.min(bound))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_move(behavior: u32, known: bool, x: f64, y: f64) -> u32 {
    if behavior == SMOOTH || !known || !x.is_finite() || !y.is_finite() {
        UNKNOWN
    } else {
        MOVE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_options(
    behavior: u32,
    block: u32,
    container: u32,
    inline: u32,
) -> bool {
    behavior < BEHAVIORS.len() as u32
        && container < CONTAINERS.len() as u32
        && block < ALIGNMENTS.len() as u32
        && inline < ALIGNMENTS.len() as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_into(hidden: bool, box_known: bool, behavior: u32) -> u32 {
    if hidden {
        STAY
    } else if !box_known || behavior == SMOOTH {
        UNKNOWN
    } else {
        MOVE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_destination(
    start: f64,
    size: f64,
    current: f64,
    viewport: f64,
    alignment: u32,
    extent: f64,
) -> f64 {
    let end = start + size;
    let position = match alignment {
        START => start,
        END => end - viewport,
        CENTER => start + (size - viewport) / 2.,
        NEAREST => {
            let before = start < current;
            let after = end > current + viewport;
            if before == after {
                current
            } else if (before && size <= viewport) || (after && size > viewport) {
                start
            } else {
                end - viewport
            }
        }
        _ => return f64::NAN,
    };
    dui_scroll_clip(position, extent - viewport)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_scroll_same_bounds(left: f64, top: f64, x: f64, y: f64) -> bool {
    left == x && top == y
}

#[cfg(test)]
mod requests {
    use super::*;

    #[test]
    fn absent_and_invalid_dictionary_arguments_are_distinct_from_a_pair() {
        assert_eq!(dui_scroll_arity(0, true, false), 0);
        assert_eq!(dui_scroll_arity(1, true, false), 0);
        assert_eq!(dui_scroll_arity(1, false, true), 1);
        assert_eq!(dui_scroll_arity(1, false, false), INVALID);
        assert_eq!(dui_scroll_arity(3, false, false), 2);
        assert!(!dui_scroll_relative(0));
        assert!(!dui_scroll_relative(1));
        assert!(dui_scroll_relative(2));
        assert_eq!(dui_scroll_behavior(false, u32::MAX), AUTO);
        assert_eq!(dui_scroll_behavior(true, u32::MAX), INVALID);
        assert_eq!(dui_scroll_behavior(true, SMOOTH), SMOOTH);
        assert_eq!(dui_scroll_target(false, true), STAY);
        assert_eq!(dui_scroll_target(true, false), STAY);
        assert_eq!(dui_scroll_target(true, true), MOVE);
        assert!(dui_scroll_offset_known(false, false));
        assert!(dui_scroll_offset_known(true, true));
        assert!(!dui_scroll_offset_known(true, false));
    }

    #[test]
    fn boolean_and_dictionary_alignment_defaults_do_not_mask_invalid_values() {
        assert_eq!(dui_scroll_alignment(false, 0, true, false, false), NEAREST);
        assert_eq!(dui_scroll_alignment(false, 0, false, false, false), END);
        assert_eq!(dui_scroll_alignment(false, 0, false, false, true), START);
        assert_eq!(dui_scroll_alignment(false, 0, false, true, false), START);
        assert_eq!(
            dui_scroll_alignment(true, CENTER, true, false, false),
            CENTER
        );
        let invalid = dui_scroll_alignment(true, u32::MAX, false, true, false);
        assert!(!dui_scroll_options(AUTO, invalid, 0, NEAREST));
        assert_eq!(dui_scroll_container(false, u32::MAX), 0);
        assert!(!dui_scroll_options(
            AUTO,
            END,
            dui_scroll_container(true, u32::MAX),
            START
        ));
    }
}

#[cfg(test)]
#[path = "scroll/tests.rs"]
mod tests;

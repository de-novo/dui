//! A lookup, a read and a published sample have different ordinals.
//! Storage caps never cut the counts used for replay and uncertainty.
use super::{protocol::protocol, utf16};
use std::{cell::RefCell, collections::BTreeMap};

#[path = "readback/lookup.rs"]
pub mod lookup;
#[path = "readback/retention.rs"]
pub mod retention;

protocol! {
    KNOWN = 0, UNKNOWN = 1, DETERMINISTIC = 2,
    OMIT = 4, UNRESOLVED = 8, STATUS = 3,
    USE_BOX = 16, USE_SIZE = 32,
    NO_FLOW = 0, MISSING_FLOW = 1, LIVE_FLOW = 2,
    PRIOR = 1, CHECK_REPEAT = 2, REMEMBER = 4,
    CURRENT = 0, SNAPSHOT = 1,
    STORED = 0, LIVE_LATER = 1, LIVE_RECTANGLE = 2, LIVE_SIZE = 3,
}

pub const LABELS: &[&str] = &["known", "unknown", "deterministic"];
pub const RECT: &[&str] = &[
    "x", "y", "width", "height", "top", "right", "bottom", "left",
];
pub const SEPARATORS: &[&str] = &[" ", "\u{a0}"];
pub const BOUNDING: &str = "getBoundingClientRect";
pub const RECTS: &str = "getClientRects";
pub const TEXT_LIMIT: usize = 256;
const READ_LIMIT: u32 = 1024;
const LOOKUP_LIMIT: u32 = 4096;

#[derive(Default)]
struct Counts {
    reads: u32,
    removed_reads: u32,
    lookups: u32,
    removed_lookups: u32,
    truncated: u32,
    non_finite: u32,
    last_non_finite: u32,
    label: Vec<u16>,
    by_api: BTreeMap<Vec<u16>, u32>,
    resizes: u32,
    viewport: [u32; 4],
}

thread_local! {
    static COUNTS: RefCell<Counts> = RefCell::default();
}

fn increment(counter: &mut u32) -> u32 {
    *counter = counter.saturating_add(1);
    *counter
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_count() -> u32 {
    COUNTS.with_borrow_mut(|counts| increment(&mut counts.reads))
}

fn dui_read_forget(count: u32) {
    COUNTS.with_borrow_mut(|c| c.removed_reads = c.removed_reads.saturating_add(count));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_reported() -> u32 {
    COUNTS.with_borrow(|c| c.reads.saturating_sub(c.removed_reads))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_sample(
    retained: u32,
    deterministic: bool,
    known: bool,
    probe: bool,
    already_unresolved: bool,
) -> u32 {
    let mut result = if deterministic {
        DETERMINISTIC
    } else if known {
        KNOWN
    } else if probe || already_unresolved {
        UNKNOWN
    } else {
        UNKNOWN | UNRESOLVED
    };
    if retained >= READ_LIMIT {
        COUNTS.with_borrow_mut(|c| increment(&mut c.truncated));
        result |= OMIT;
    }
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_truncated() -> u32 {
    COUNTS.with_borrow(|c| c.truncated)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_resize() -> u32 {
    COUNTS.with_borrow_mut(|c| increment(&mut c.resizes))
}

/// Viewport scroll counters include unsampled reads. The first two slots
/// count width and height, the final two count their unknown answers.
#[unsafe(no_mangle)]
pub extern "C" fn dui_read_viewport(height: bool, value: f64) -> *const u32 {
    COUNTS.with_borrow_mut(|counts| {
        let axis = usize::from(height);
        increment(&mut counts.viewport[axis]);
        if !value.is_finite() {
            increment(&mut counts.viewport[axis + 2]);
        }
        counts.viewport.as_ptr()
    })
}

/// A frame has no box in the owning document. Its unknowns still taint
/// the screen, under a separate name and without issuing a new lookup.
#[unsafe(no_mangle)]
pub extern "C" fn dui_read_nonfinite(frame: bool) -> u32 {
    COUNTS.with_borrow_mut(|counts| {
        increment(&mut counts.non_finite);
        counts.last_non_finite = counts.reads;
        counts.label.clear();
        if frame {
            counts.label.extend("frame ".encode_utf16());
        }
        utf16::read(|api| counts.label.extend_from_slice(api));
        if let Some(total) = counts.by_api.get_mut(&counts.label) {
            return increment(total);
        }
        counts.by_api.insert(counts.label.clone(), 1);
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_label() -> *const u16 {
    COUNTS.with_borrow(|c| c.label.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_label_length() -> usize {
    COUNTS.with_borrow(|c| c.label.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_last_unknown() -> u32 {
    COUNTS.with_borrow(|c| c.last_non_finite)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_first_unknown() -> bool {
    COUNTS.with_borrow(|c| c.non_finite == 1)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_unknown_total() -> u32 {
    COUNTS.with_borrow(|c| c.non_finite)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_finite(x: f64, y: f64, width: f64, height: f64) -> bool {
    [x, y, width, height].into_iter().all(f64::is_finite)
}

/// Round at a thousandth of a CSS pixel, resolving half steps towards
/// positive infinity. Preserve a negative zero in the page's realm.
#[unsafe(no_mangle)]
pub extern "C" fn dui_read_round(value: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    let scaled = value * 1000.;
    let below = scaled.floor();
    let rounded = if scaled - below >= 0.5 {
        below + 1.
    } else {
        below
    };
    (rounded / 1000.).copysign(value)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_read_bind(unknown: bool, at_read: bool, same: bool, moved: bool) -> bool {
    (unknown || at_read) && same && moved
}

/// Undefined evidence at the selected instant must not be filled in
/// from a later observer delivery. Counters retain their live fallback.
#[unsafe(no_mangle)]
pub extern "C" fn dui_read_source(selected: bool, present: bool, follow: bool) -> u32 {
    utf16::read(|field| {
        let named = |name: &str| field.iter().copied().eq(name.encode_utf16());
        if !follow && !retention::is_open() && named("rectangleMisses") {
            OMIT
        } else if selected
            && (present
                || named("intersections")
                || named("deliverySnapshot")
                || named("dimensionWrites"))
        {
            SNAPSHOT
        } else {
            CURRENT
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_unknowns_still_affect_the_document() {
        assert_eq!(dui_read_count(), 1);
        assert_eq!(dui_read_sample(0, false, true, false, false), KNOWN);
        assert_eq!(dui_read_sample(1, true, false, false, false), DETERMINISTIC);
        assert_eq!(dui_read_sample(1022, false, false, false, true), UNKNOWN);
        assert_eq!(dui_read_sample(1023, false, false, true, false), UNKNOWN);
        let result = dui_read_sample(1024, false, false, false, false);
        assert_eq!(result & STATUS, UNKNOWN);
        assert_eq!(result & (UNRESOLVED | OMIT), UNRESOLVED | OMIT);
        assert_eq!(dui_read_truncated(), 1);
        assert_eq!(dui_read_count(), 2);
        dui_read_forget(1);
        assert_eq!(dui_read_reported(), 1);
        assert_eq!(dui_read_count(), 3);
        assert_eq!(dui_read_resize(), 1);
        assert_eq!(dui_read_resize(), 2);
        for (key, want) in [(BOUNDING, 1), (RECTS, 1), (BOUNDING, 2)] {
            utf16::write(key);
            assert_eq!(dui_read_nonfinite(false), want);
            assert_eq!(dui_read_first_unknown(), dui_read_unknown_total() == 1);
        }
        assert_eq!(dui_read_unknown_total(), 3);
        assert_eq!(dui_read_nonfinite(true), 1);
        assert_eq!(dui_read_last_unknown(), 3);
        assert!(!dui_read_first_unknown());
        COUNTS.with_borrow(|c| {
            assert_eq!(
                String::from_utf16_lossy(&c.label),
                "frame getBoundingClientRect"
            )
        });
    }

    #[test]
    fn viewport_counts_and_unknown_totals_are_independent_per_axis() {
        for (height, value) in [
            (false, 0.),
            (true, f64::NAN),
            (true, f64::INFINITY),
            (true, 1.),
        ] {
            dui_read_viewport(height, value);
        }
        COUNTS.with_borrow(|c| assert_eq!(c.viewport, [1, 3, 0, 2]));
    }

    #[test]
    fn an_absent_delivery_stays_absent_at_the_selected_instant() {
        for key in ["deliverySnapshot", "intersections", "dimensionWrites"] {
            utf16::write(key);
            assert_eq!(dui_read_source(true, false, false), SNAPSHOT);
            assert_eq!(dui_read_source(false, false, false), CURRENT);
        }
        utf16::write("measurementReadCount");
        assert_eq!(dui_read_source(true, false, false), CURRENT);
        assert_eq!(dui_read_source(true, true, false), SNAPSHOT);
        utf16::write("rectangleMisses");
        assert_eq!(dui_read_source(true, true, false), OMIT);
        assert_eq!(dui_read_source(false, false, false), OMIT);
        assert_eq!(dui_read_source(true, true, true), SNAPSHOT);
        assert_eq!(dui_read_source(true, false, true), CURRENT);
    }

    #[test]
    fn finite_coordinates_and_rounding_preserve_javascript_half_steps() {
        assert!(dui_read_finite(0., -1., 0., 100.));
        assert!(!dui_read_finite(f64::INFINITY, -1., 0., 100.));
        assert!(!dui_read_finite(0., 0., 1., f64::NAN));
        for (v, want) in [
            (0.0005, 0.001),
            (-0.0005, -0.),
            (-1.1255, -1.125),
            (3.12345, 3.123),
        ] {
            assert_eq!(dui_read_round(v).to_bits(), f64::to_bits(want));
        }
        assert!(dui_read_round(f64::NEG_INFINITY).is_nan());
    }

    #[test]
    fn only_an_unknown_or_live_read_can_change_its_reported_path() {
        assert!(dui_read_bind(true, false, true, true));
        assert!(dui_read_bind(false, true, true, true));
        assert!(!dui_read_bind(false, false, true, true));
        assert!(!dui_read_bind(true, true, false, true));
        assert!(!dui_read_bind(true, true, true, false));
        assert_eq!(LABELS[UNKNOWN as usize], "unknown");
        assert_eq!(LABELS[DETERMINISTIC as usize], "deterministic");
        assert_eq!(RECT.len(), 8);
        assert_eq!(CODES.len(), 20);
        assert_eq!(TEXT_LIMIT, 256);
        assert_eq!(SEPARATORS, &[" ", "\u{a0}"]);
    }
}

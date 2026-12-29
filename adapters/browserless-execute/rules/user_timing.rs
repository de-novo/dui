//! Timing data supplied to a built document. Entries remain live page
//! objects, so the binding reads marks again for each measurement.
use super::protocol::protocol;

protocol! {
    EXPLICIT = 0, START_AND_DURATION = 1, END_AND_DURATION = 2,
    DEFAULT = 3, NUMBER = 4, LOOKUP = 5,
    BY_TYPE = 6, BY_NAME = 7, CLEAR = 8, FIND_MARK = 9,
    FIRST = 10, CHECK_NAME = 11, CHECK_TYPE = 12, MATCH = 13, SKIP = 14,
    HOST_DIFFERENCE = 15, HOST_ADD = 16, HOST_SUBTRACT = 17,
}

pub const MARK: &str = "mark";
pub const MEASURE: &str = "measure";
pub const RESOURCE: &str = "resource";

// Keep the insertion order observable through Object.keys and toJSON.
// The page supplies the URL. None is a numeric zero, including counts.
// The offline runtime observes no transport or server timestamps.
pub const NAVIGATION: &[(&str, Option<&str>)] = &[
    ("entryType", Some("navigation")),
    ("startTime", None),
    ("duration", None),
    ("initiatorType", Some("navigation")),
    ("nextHopProtocol", Some("")),
    ("workerStart", None),
    ("redirectStart", None),
    ("redirectEnd", None),
    ("fetchStart", None),
    ("domainLookupStart", None),
    ("domainLookupEnd", None),
    ("connectStart", None),
    ("secureConnectionStart", None),
    ("connectEnd", None),
    ("requestStart", None),
    ("responseStart", None),
    ("responseEnd", None),
    ("transferSize", None),
    ("encodedBodySize", None),
    ("decodedBodySize", None),
    ("unloadEventStart", None),
    ("unloadEventEnd", None),
    ("domInteractive", None),
    ("domContentLoadedEventStart", None),
    ("domContentLoadedEventEnd", None),
    ("domComplete", None),
    ("loadEventStart", None),
    ("loadEventEnd", None),
    ("type", Some("navigate")),
    ("redirectCount", None),
];

/// The same subtraction gives a child realm's origin at installation
/// and its timestamp for an event whose creation time is already fixed.
#[unsafe(no_mangle)]
pub extern "C" fn dui_event_relative(timestamp: f64, origin: f64) -> f64 {
    timestamp - origin
}

/// Decide which live field to read next. A name conversion can reenter the
/// timeline, remove a mark or throw. Do not ask for it when the type already
/// excludes this entry. The cursor is local to the caller, including nested
/// queries triggered from a getter.
#[unsafe(no_mangle)]
pub extern "C" fn dui_timing_query(query: u32, qualified: bool, cursor: u32, equal: bool) -> u32 {
    if cursor != FIRST && !equal {
        return SKIP;
    }
    match (query, cursor) {
        (BY_NAME, FIRST) => CHECK_NAME,
        (BY_TYPE | CLEAR | FIND_MARK, FIRST) => CHECK_TYPE,
        (BY_NAME, CHECK_NAME) if qualified => CHECK_TYPE,
        (FIND_MARK, CHECK_TYPE) => CHECK_NAME,
        (CLEAR, CHECK_TYPE) if qualified => CHECK_NAME,
        (BY_NAME, CHECK_NAME) | (BY_TYPE | CLEAR, CHECK_TYPE) => MATCH,
        (BY_NAME, CHECK_TYPE) if qualified => MATCH,
        (FIND_MARK, CHECK_NAME) => MATCH,
        (CLEAR, CHECK_NAME) if qualified => MATCH,
        _ => SKIP,
    }
}

/// A name is resolved against the newest mark and then the navigation
/// record. No numeric conversion of strings, objects or nonfinite numbers.
#[unsafe(no_mangle)]
pub extern "C" fn dui_timing_source(named: bool, number: f64) -> u32 {
    if named {
        LOOKUP
    } else if number.is_finite() {
        NUMBER
    } else {
        DEFAULT
    }
}

/// Read duration again only when a single bound needs completing. An
/// accessor for the other bound may have changed it in the meantime.
#[unsafe(no_mangle)]
pub extern "C" fn dui_timing_mode(start: bool, end: bool, duration: f64) -> u32 {
    match (duration.is_finite(), start, end) {
        (true, true, false) => START_AND_DURATION,
        (true, false, true) => END_AND_DURATION,
        _ => EXPLICIT,
    }
}

/// A page can replace a mark's startTime or change the duration on its
/// final read. Coercing those values to f64 on entry would lose identity,
/// reorder getters and turn JS concatenation into arithmetic. Only the
/// operands actually consumed by this mode determine the host operation.
#[unsafe(no_mangle)]
pub extern "C" fn dui_timing_operands(mode: u32, start: bool, end: bool, duration: bool) -> u32 {
    match mode {
        START_AND_DURATION if !start || !duration => HOST_ADD,
        END_AND_DURATION if !end || !duration => HOST_SUBTRACT,
        EXPLICIT if !start || !end => HOST_DIFFERENCE,
        _ => NUMBER,
    }
}

fn span(mode: u32, start: f64, end: f64, duration: f64) -> [f64; 2] {
    let (from, to) = match mode {
        START_AND_DURATION => (start, start + duration),
        END_AND_DURATION => (end - duration, end),
        _ => (start, end),
    };
    // Subtract the actual endpoints. Rounding can make the elapsed time
    // differ from the requested duration at large start times.
    [from, to - from]
}

thread_local! {
    static MEASURED: std::cell::RefCell<[f64; 2]> = const { std::cell::RefCell::new([0.; 2]) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_timing_measure(mode: u32, start: f64, end: f64, duration: f64) -> *const f64 {
    MEASURED.with_borrow_mut(|output| {
        *output = span(mode, start, end, duration);
        output.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn entry_searches_only_read_the_fields_that_can_still_change_the_answer() {
        for (query, qualified, path) in [
            (BY_NAME, false, &[CHECK_NAME][..]),
            (BY_NAME, true, &[CHECK_NAME, CHECK_TYPE]),
            (BY_TYPE, false, &[CHECK_TYPE]),
            (CLEAR, false, &[CHECK_TYPE]),
            (CLEAR, true, &[CHECK_TYPE, CHECK_NAME]),
            (FIND_MARK, false, &[CHECK_TYPE, CHECK_NAME]),
        ] {
            let mut cursor = dui_timing_query(query, qualified, FIRST, false);
            for field in path {
                assert_eq!(cursor, *field);
                assert_eq!(dui_timing_query(query, qualified, cursor, false), SKIP);
                cursor = dui_timing_query(query, qualified, cursor, true);
            }
            assert_eq!(cursor, MATCH);
            assert_eq!(dui_timing_query(query, qualified, cursor, true), SKIP);
        }
    }

    #[test]
    fn navigation_keeps_order_and_uses_no_wall_clock() {
        let keys = NAVIGATION
            .iter()
            .map(|pair| pair.0)
            .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), 30);
        assert_eq!(keys.len(), NAVIGATION.len());
        assert!(!keys.contains("name"));
        assert_eq!(NAVIGATION[0], ("entryType", Some("navigation")));
        assert_eq!(NAVIGATION[29], ("redirectCount", None));
        assert_eq!(NAVIGATION.iter().filter(|p| p.1.is_none()).count(), 26);
        assert_eq!([MARK, MEASURE, RESOURCE], ["mark", "measure", "resource"]);
        assert_eq!(CODES.len(), 18);
        for (expected, (_, code)) in CODES.iter().enumerate() {
            assert_eq!(*code as usize, expected);
        }
    }

    #[test]
    fn only_a_finite_number_can_be_a_direct_bound() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(dui_timing_source(false, value), DEFAULT);
            assert_eq!(dui_timing_mode(true, false, value), EXPLICIT);
        }
        assert_eq!(dui_timing_source(true, f64::NAN), LOOKUP);
        assert_eq!(dui_timing_source(false, -1.5), NUMBER);
    }

    #[test]
    fn only_used_non_numeric_operands_need_realm_coercion() {
        for (mode, numeric, changing, effect) in [
            (
                EXPLICIT,
                [true, true, false],
                [false, true, false],
                HOST_DIFFERENCE,
            ),
            (
                START_AND_DURATION,
                [true, false, true],
                [true, false, false],
                HOST_ADD,
            ),
            (
                END_AND_DURATION,
                [false, true, true],
                [false, false, true],
                HOST_SUBTRACT,
            ),
        ] {
            let operation =
                |[start, end, length]: [bool; 3]| dui_timing_operands(mode, start, end, length);
            assert_eq!(operation(numeric), NUMBER);
            assert_eq!(operation(changing), effect);
        }
    }

    #[test]
    fn explicit_bounds_and_duration_do_not_clamp_negative_ranges() {
        for (start, end, expected) in [
            (true, true, [6., -3.]),
            (false, false, [6., -3.]),
            (true, false, [6., 4.]),
            (false, true, [-1., 4.]),
        ] {
            let mode = dui_timing_mode(start, end, 4.);
            assert!(!dui_timing_measure(mode, 6., 3., 4.).is_null());
            MEASURED.with_borrow(|data| assert_eq!(*data, expected));
        }
        assert_eq!(span(START_AND_DURATION, 1e18, 0., 1.), [1e18, 0.]);
    }

    #[test]
    fn relative_creation_time_survives_delivery_in_a_later_turn() {
        let child = dui_event_relative(27., 7.);
        assert_eq!(dui_event_relative(27., child), 7.);
        assert_eq!(dui_event_relative(40., child), 20.);
        assert_eq!(dui_event_relative(12., child), -8.);
    }
}

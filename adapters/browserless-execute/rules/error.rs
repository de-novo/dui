//! Classify observations at the host boundary. Only the loader can attest
//! a missing dependency. The JS host owns object identity and event delivery.
use super::{protocol::protocol, utf16};

protocol! {
    ERROR_CAUGHT = 1,
    ERROR_THROWN = 2,
    ERROR_UNCAUGHT = 3,
    ERROR_REPORTED = 4,
    ERROR_DEDICATED = 5,
    ERROR_RAISED_LIST = 1,
    ERROR_UNCAUGHT_LIST = 2,
    ERROR_REPORTED_LIST = 4,
    ERROR_LOGGED_LIST = 8,
    ERROR_FAULT_LIST = 16,
}

const MAX_CAUGHT: usize = 50;

/// A rejected promise may be delivered entirely by the platform with no
/// application stack. A missing module always affects the execution.
#[unsafe(no_mangle)]
pub extern "C" fn dui_error_fault(loader: bool, rejection: bool, stack: bool) -> bool {
    loader
        || (stack
            && !rejection
            && !utf16::read(|s| {
                s.windows(8).any(|w| {
                    w.iter()
                        .copied()
                        .eq(b"\n    at ".iter().copied().map(u16::from))
                })
            }))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_error_lists(
    event: u32,
    cancelled: bool,
    fault: bool,
    known: bool,
    logged: usize,
) -> u32 {
    let caught = if !known && logged < MAX_CAUGHT {
        ERROR_LOGGED_LIST
    } else {
        0
    };
    let raised = if cancelled { caught } else { ERROR_RAISED_LIST };
    match event {
        ERROR_CAUGHT => caught,
        ERROR_THROWN => raised,
        ERROR_UNCAUGHT if fault => ERROR_RAISED_LIST | ERROR_UNCAUGHT_LIST | ERROR_FAULT_LIST,
        ERROR_UNCAUGHT if cancelled => caught,
        ERROR_UNCAUGHT | ERROR_DEDICATED => ERROR_RAISED_LIST | ERROR_UNCAUGHT_LIST,
        ERROR_REPORTED => raised | ERROR_REPORTED_LIST,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_can_combine_destinations_without_conflating_events() {
        let mut flags = 0;
        let mut events = std::collections::BTreeSet::new();
        for &(name, value) in CODES {
            if name.ends_with("_LIST") {
                assert!(value.is_power_of_two());
                assert_eq!(flags & value, 0, "duplicate destination {name}");
                flags |= value;
            } else {
                assert!(events.insert(value), "duplicate event {name}");
            }
        }
        let mut reachable = 0;
        for event in events {
            for cancelled in [false, true] {
                for fault in [false, true] {
                    let mask = dui_error_lists(event, cancelled, fault, false, 0);
                    assert_ne!(mask, 0);
                    reachable |= mask;
                }
            }
        }
        assert_eq!(reachable, flags);
    }

    #[test]
    fn loading_a_missing_dependency_is_not_a_page_exception() {
        utf16::write("Error\n    at load (entry.js:1:8)");
        assert!(!dui_error_fault(false, false, true));
        assert!(dui_error_fault(true, true, true));
        assert!(dui_error_fault(true, false, false));
        utf16::write("Error");
        assert!(dui_error_fault(false, false, true));
        assert!(!dui_error_fault(false, false, false));
        assert!(!dui_error_fault(false, true, true));
        assert_eq!(
            dui_error_lists(ERROR_UNCAUGHT, true, true, false, 0),
            ERROR_RAISED_LIST | ERROR_UNCAUGHT_LIST | ERROR_FAULT_LIST
        );
    }

    #[test]
    fn handled_repeated_and_reported_errors_are_distinct() {
        for event in [ERROR_CAUGHT, ERROR_UNCAUGHT, ERROR_THROWN] {
            assert_eq!(
                dui_error_lists(event, true, false, false, 49),
                ERROR_LOGGED_LIST
            );
            assert_eq!(dui_error_lists(event, true, false, true, 0), 0);
            assert_eq!(dui_error_lists(event, true, false, false, 50), 0);
        }
        assert_eq!(
            dui_error_lists(ERROR_THROWN, false, false, false, 0),
            ERROR_RAISED_LIST
        );
        assert_eq!(
            dui_error_lists(ERROR_REPORTED, false, false, true, 50),
            ERROR_RAISED_LIST | ERROR_REPORTED_LIST
        );
        assert_eq!(
            dui_error_lists(ERROR_REPORTED, true, false, true, 50),
            ERROR_REPORTED_LIST
        );
        assert_eq!(
            dui_error_lists(ERROR_REPORTED, true, false, false, 0),
            ERROR_LOGGED_LIST | ERROR_REPORTED_LIST
        );
        assert_eq!(
            dui_error_lists(ERROR_DEDICATED, false, false, false, 50),
            ERROR_RAISED_LIST | ERROR_UNCAUGHT_LIST
        );
    }
}

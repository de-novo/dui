//! Value sources for range controls. The host owns control identity and DOM calls.
use super::protocol::protocol;

protocol! {
    VALUE = 0, RANGE = 1, REFLECTED = 2,
    WRITE = 3, BEFORE_CHANGE = 4, AFTER_CHANGE = 5, RESET = 6, CLONE = 7,
    IGNORE = 8, MARK_DIRTY = 9, CLEAR_DIRTY = 10, REMEMBER = 11,
    RESTORE = 12, CURRENT = 13, PREVIOUS = 14,
    REJECT_NUMBER = 15, NATIVE = 16, MONTH = 17,
}

/// The DOM type getter already normalizes case and unknown types.
pub fn classify(input_type: Option<&[u8]>) -> u32 {
    match input_type {
        Some(b"range") => RANGE,
        Some(b"month") => MONTH,
        Some(
            b"button" | b"checkbox" | b"file" | b"hidden" | b"image" | b"radio" | b"reset"
            | b"submit",
        ) => REFLECTED,
        _ => VALUE,
    }
}

/// HTML checks for infinity before checking that valueAsNumber applies.
/// NaN instead follows the input type's empty value handling.
pub fn number_write(mode: u32, value: f64) -> u32 {
    if value.is_infinite() {
        REJECT_NUMBER
    } else if mode == RANGE {
        RANGE
    } else {
        NATIVE
    }
}

/// Read mode and dirty afresh after native steps.
pub fn action(
    operation: u32,
    mode: u32,
    name: Option<&[u8]>,
    namespaced: bool,
    dirty: bool,
    remembered: bool,
) -> u32 {
    match operation {
        WRITE if matches!(mode, VALUE | RANGE | MONTH) => MARK_DIRTY,
        CLONE if dirty => MARK_DIRTY,
        RESET if mode == RANGE => RESTORE,
        RESET => CLEAR_DIRTY,
        BEFORE_CHANGE | AFTER_CHANGE if namespaced => IGNORE,
        BEFORE_CHANGE if mode == RANGE && name == Some(b"type") && dirty => REMEMBER,
        AFTER_CHANGE if mode == REFLECTED && name == Some(b"type") => CLEAR_DIRTY,
        AFTER_CHANGE if mode == RANGE => match name {
            Some(b"type" | b"value" | b"min" | b"max" | b"step") => {
                if !dirty {
                    RESTORE
                } else if remembered {
                    PREVIOUS
                } else {
                    CURRENT
                }
            }
            _ => IGNORE,
        },
        _ => IGNORE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_select_the_value_source_across_type_changes() {
        let codes = CODES
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(codes.len(), CODES.len());
        let mode = classify(Some(b"range"));
        let step = |op, saved| action(op, mode, Some(b"type"), false, true, saved);
        assert_eq!(mode, codes["RANGE"]);
        assert_eq!(step(codes["BEFORE_CHANGE"], false), codes["REMEMBER"]);
        assert_eq!(step(codes["AFTER_CHANGE"], true), codes["PREVIOUS"]);
        assert_eq!(number_write(mode, f64::INFINITY), codes["REJECT_NUMBER"]);
    }

    #[test]
    fn infinity_precedes_the_input_type_check_but_nan_uses_its_value_rules() {
        for mode in [RANGE, MONTH, VALUE, REFLECTED] {
            for value in [f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(number_write(mode, value), REJECT_NUMBER);
            }
        }
        for value in [f64::NAN, 0., f64::MAX] {
            assert_eq!(number_write(RANGE, value), RANGE);
            assert_eq!(number_write(VALUE, value), NATIVE);
            assert_eq!(number_write(MONTH, value), NATIVE);
            assert_eq!(number_write(REFLECTED, value), NATIVE);
        }
    }

    #[test]
    fn dirty_value_survives_range_entry_until_reflected_mode() {
        for kind in ["text", "number", "month"] {
            let mode = classify(Some(kind.as_bytes()));
            assert_eq!(action(WRITE, mode, None, false, false, false), MARK_DIRTY);
        }
        assert_eq!(classify(Some(b"month")), MONTH);
        let range = classify(Some(b"range"));
        let change = |op, mode, dirty, saved| action(op, mode, Some(b"type"), false, dirty, saved);
        assert_eq!(change(BEFORE_CHANGE, range, true, false), REMEMBER);
        assert_eq!(change(AFTER_CHANGE, range, true, true), PREVIOUS);
        assert_eq!(change(AFTER_CHANGE, VALUE, true, false), IGNORE);
        for kind in [
            "button", "checkbox", "file", "hidden", "image", "radio", "reset", "submit",
        ] {
            let mode = classify(Some(kind.as_bytes()));
            assert_eq!(change(AFTER_CHANGE, mode, true, false), CLEAR_DIRTY);
            assert_eq!(action(WRITE, mode, None, false, false, false), IGNORE);
        }
        assert_eq!(change(BEFORE_CHANGE, range, false, false), IGNORE);
        assert_eq!(change(AFTER_CHANGE, range, false, false), RESTORE);
    }

    #[test]
    fn even_same_value_writes_mark_dirty_and_clones_inherit_it_until_reset() {
        let run = |op, dirty| action(op, RANGE, None, false, dirty, false);
        assert_eq!(run(WRITE, false), MARK_DIRTY);
        assert_eq!(run(CLONE, true), MARK_DIRTY);
        assert_eq!(run(CLONE, false), IGNORE);
        assert_eq!(run(RESET, true), RESTORE);
        assert_eq!(action(RESET, VALUE, None, false, true, false), CLEAR_DIRTY);
        for name in ["value", "min", "max", "step"] {
            let edit = |dirty| {
                action(
                    AFTER_CHANGE,
                    RANGE,
                    Some(name.as_bytes()),
                    false,
                    dirty,
                    false,
                )
            };
            assert_eq!(edit(true), CURRENT);
            assert_eq!(edit(false), RESTORE);
        }
    }

    #[test]
    fn unrelated_and_namespaced_changes_leave_control_alone() {
        for op in [BEFORE_CHANGE, AFTER_CHANGE] {
            for mode in [RANGE, REFLECTED] {
                for (name, ns) in [
                    ("type", true),
                    ("min", true),
                    ("disabled", false),
                    ("class", false),
                ] {
                    assert_eq!(
                        action(op, mode, Some(name.as_bytes()), ns, true, false),
                        IGNORE
                    );
                }
            }
        }
    }
}

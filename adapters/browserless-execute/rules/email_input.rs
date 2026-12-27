//! HTML email inputs keep the host's address grammar and validation state.
//! https://html.spec.whatwg.org/multipage/input.html#email-state-(type%3Demail)
//! https://infra.spec.whatwg.org/#split-on-commas

// The host checks each member, including leading and interior empty ones.
// Infra stops after advancing past a final comma. All three engines retain
// that separator and reject the missing address. Inspect the last UTF-16
// unit of the sanitized value, even for lists larger than the Wasm buffer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_email_valid(parsed: bool, multiple: bool, last: u32) -> bool {
    parsed && !(multiple && last == u32::from(b','))
}

// The single-address sanitizer already strips newlines. In multiple mode
// the engines also strip embedded CR and LF before trimming the members.
#[unsafe(no_mangle)]
pub extern "C" fn dui_email_strip_newlines(email: bool, multiple: bool) -> bool {
    email && multiple
}

// Only a change in presence switches modes. Avoid a value write when
// normalization is a no-op, especially while parsing attributes in order.
#[unsafe(no_mangle)]
pub extern "C" fn dui_email_resanitize(was_multiple: bool, multiple: bool, changed: bool) -> bool {
    was_multiple != multiple && changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_final_separator_adds_a_failure_without_overriding_the_parser() {
        let comma = u32::from(b',');
        for multiple in [false, true] {
            for last in [0, comma, u32::from(b'b'), 0xff0c, 0xd800] {
                assert!(!dui_email_valid(false, multiple, last));
                assert_eq!(
                    dui_email_valid(true, multiple, last),
                    !multiple || last != comma
                );
            }
        }
    }

    #[test]
    fn only_email_lists_need_the_extra_newline_pass() {
        assert!(dui_email_strip_newlines(true, true));
        assert!(!dui_email_strip_newlines(true, false));
        assert!(!dui_email_strip_newlines(false, true));
        assert!(!dui_email_strip_newlines(false, false));
    }

    #[test]
    fn unchanged_values_and_repeated_boolean_attributes_need_no_write() {
        for before in [false, true] {
            assert!(dui_email_resanitize(before, !before, true));
            assert!(!dui_email_resanitize(before, !before, false));
            assert!(!dui_email_resanitize(before, before, true));
        }
    }
}

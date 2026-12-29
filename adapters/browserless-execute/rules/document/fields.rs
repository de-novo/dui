//! Determine which live IDL fields can be observed and where they came
//! from. No control values, form names or file paths cross this boundary.
use super::{
    FORM_CHECKED, FORM_EMPTY, FORM_INDEX, FORM_INPUT, FORM_MIXED, FORM_NONE, FORM_OPTION,
    FORM_SELECT, FORM_SELECTED, FORM_TEXTAREA, FORM_VALUE,
};

fn fields(kind: u32, input: &[u16]) -> u32 {
    match kind {
        FORM_INPUT => match String::from_utf16(input).as_deref() {
            Ok("file") => FORM_EMPTY,
            Ok("checkbox") => FORM_CHECKED | FORM_MIXED,
            Ok("radio") => FORM_CHECKED,
            Ok(_) => FORM_VALUE,
            Err(_) => FORM_NONE,
        },
        FORM_TEXTAREA => FORM_VALUE,
        FORM_SELECT => FORM_INDEX,
        FORM_OPTION => FORM_SELECTED,
        _ => FORM_NONE,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_form_fields(kind: u32) -> u32 {
    super::super::utf16::read(|input| fields(kind, input))
}

/// The selectedness of an option is relative to a freshly parsed select.
/// An option outside that ownership chain has no comparable selection.
#[unsafe(no_mangle)]
pub extern "C" fn dui_form_owner(select: bool, group: bool, enclosing_select: bool) -> u32 {
    if select {
        1
    } else if group && enclosing_select {
        2
    } else {
        0
    }
}

/// Live and parsed strings are compared by the host. Only the equality
/// observation reaches Rust. Indeterminate is an IDL-only flag whose fresh
/// value is always false, even if the control could not be cloned.
#[unsafe(no_mangle)]
pub extern "C" fn dui_form_markup(field: u32, present: bool, equal: bool, set: bool) -> bool {
    match field {
        FORM_MIXED => !set,
        FORM_VALUE | FORM_CHECKED | FORM_INDEX | FORM_SELECTED => present && equal,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_masks_preserve_checkbox_state_and_never_read_file_values() {
        for (kind, name, expected) in [
            (FORM_INPUT, "file", FORM_EMPTY),
            (FORM_INPUT, "radio", FORM_CHECKED),
            (FORM_INPUT, "checkbox", FORM_CHECKED | FORM_MIXED),
            (FORM_INPUT, "password", FORM_VALUE),
            (FORM_INPUT, "text", FORM_VALUE),
            (FORM_TEXTAREA, "", FORM_VALUE),
            (FORM_SELECT, "", FORM_INDEX),
            (FORM_OPTION, "", FORM_SELECTED),
            (99, "", FORM_NONE),
        ] {
            super::super::super::utf16::write(name);
            assert_eq!(dui_form_fields(kind), expected);
        }
        assert_eq!(fields(FORM_INPUT, &[0xd800]), FORM_NONE);
        assert_eq!(FORM_EMPTY & FORM_VALUE, 0);
    }

    #[test]
    fn markup_provenance_requires_the_corresponding_fresh_state() {
        assert_eq!(dui_form_owner(true, false, false), 1);
        assert_eq!(dui_form_owner(false, true, true), 2);
        assert_eq!(dui_form_owner(false, true, false), 0);
        assert_eq!(dui_form_owner(false, false, true), 0);
        for field in [FORM_CHECKED, FORM_INDEX, FORM_SELECTED, FORM_VALUE] {
            assert!(!dui_form_markup(field, false, true, false));
            assert!(!dui_form_markup(field, true, false, true));
            assert!(dui_form_markup(field, true, true, false));
        }
        assert!(dui_form_markup(FORM_MIXED, false, false, false));
        assert!(!dui_form_markup(FORM_MIXED, true, true, true));
        assert!(!dui_form_markup(FORM_EMPTY, true, true, false));
    }
}

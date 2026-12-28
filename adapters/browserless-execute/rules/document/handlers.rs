//! Event handler attributes processed by the generic document observer.
//! The live formdata slot is installed when the attribute changes. An
//! insertion or dispatch can happen after a later IDL replacement or clear.

use super::super::utf16;
use super::{HANDLER_CLEAR, HANDLER_COMPILE, HANDLER_IGNORE};

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_handler(remove: bool) -> u32 {
    utf16::read(|name| {
        if name.len() <= 2
            || !name.starts_with(&[u16::from(b'o'), u16::from(b'n')])
            || name.iter().copied().eq("onformdata".encode_utf16())
        {
            HANDLER_IGNORE
        } else if remove {
            HANDLER_CLEAR
        } else {
            HANDLER_COMPILE
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_attribute_owner_may_overwrite_a_live_slot() {
        for name in ["", "on", "data-onformdata", "click", "onformdata"] {
            utf16::write(name);
            assert_eq!(dui_dom_handler(false), HANDLER_IGNORE);
            assert_eq!(dui_dom_handler(true), HANDLER_IGNORE);
        }
        for name in ["onclick", "onload", "onformdatachange", "onreset"] {
            utf16::write(name);
            assert_eq!(dui_dom_handler(false), HANDLER_COMPILE);
            assert_eq!(dui_dom_handler(true), HANDLER_CLEAR);
        }
    }
}

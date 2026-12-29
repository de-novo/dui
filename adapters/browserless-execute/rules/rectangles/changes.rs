//! What changed in the document since its scripts began that a selector or a style can depend
//! on. It proves that a CSS transition cannot have started. The host passes the names. A log
//! that is full, or that met something it cannot name, ends and proves nothing.
use super::super::{protocol::protocol, utf16};
use std::{cell::RefCell, collections::BTreeSet};

protocol! {
    NAMED=0, CLASSES=1, STYLE=2,
    FOCUS=1, CONTROLS=2, STRUCTURE=4, SHEETS=8,
}

const ENTRIES: usize = 256;
const UNITS: usize = 16 * 1024;

#[derive(Default)]
struct Log {
    open: bool,
    states: u32,
    entries: BTreeSet<Vec<u16>>,
    units: usize,
    text: Vec<u16>,
}
thread_local! {static LOG:RefCell<Log>=RefCell::default();}

impl Log {
    /// The first unit of an entry says what it is: `.` a class token, `@` an attribute, `=` the
    /// text of a style attribute.
    fn add(&mut self, kind: char, name: &[u16]) {
        let whole =
            !name.contains(&0) && char::decode_utf16(name.iter().copied()).all(|c| c.is_ok());
        let mut entry = vec![kind as u16];
        entry.extend(name);
        let size = entry.len();
        if whole && self.open && self.entries.insert(entry) {
            self.units += size;
        }
        self.open &= whole && self.entries.len() <= ENTRIES && self.units <= UNITS;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_start() {
    LOG.replace(Log {
        open: true,
        ..Log::default()
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_end() {
    LOG.take();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_state(states: u32) {
    LOG.with_borrow_mut(|log| log.states |= states);
}

/// Takes the name of a changed attribute. The host passes the values of `class` and `style`.
#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_attribute(sheet_owner: bool, namespaced: bool) -> u32 {
    LOG.with_borrow_mut(|log| {
        if sheet_owner {
            log.states |= SHEETS;
        }
        utf16::read(|name| {
            if !namespaced && name.iter().copied().eq("class".encode_utf16()) {
                return CLASSES;
            }
            if !namespaced && name.iter().copied().eq("style".encode_utf16()) {
                return STYLE;
            }
            log.add('@', name);
            NAMED
        })
    })
}

/// Takes an earlier value of `class` followed by the current one. Each earlier value comes
/// here, so a token that came and went is in one of them and not in the current value.
#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_classes(old_length: usize) {
    LOG.with_borrow_mut(|log| {
        utf16::read(|text| match text.split_at_checked(old_length) {
            Some((old, new)) => {
                for token in super::equivalence::tokens(old)
                    .symmetric_difference(&super::equivalence::tokens(new))
                {
                    log.add('.', token);
                }
            }
            None => log.open = false,
        });
    });
}

/// Takes one value that a `style` attribute had.
#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_style() {
    LOG.with_borrow_mut(|log| utf16::read(|text| log.add('=', text)));
}

/// The length of the log, zero when it proves nothing. A digit names the states, then every
/// entry follows a NUL.
#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_length() -> usize {
    LOG.with_borrow_mut(|log| {
        log.text.clear();
        if log.open {
            log.text.extend(format!("{:x}", log.states).encode_utf16());
            for entry in &log.entries {
                log.text.push(0);
                log.text.extend(entry);
            }
        }
        log.text.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_changes_units() -> *const u16 {
    LOG.with_borrow(|log| log.text.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        let length = dui_changes_length();
        LOG.with_borrow(|log| String::from_utf16_lossy(&log.text[..length]))
    }
    fn attribute(name: &str) -> u32 {
        utf16::write(name);
        dui_changes_attribute(false, false)
    }
    fn classes(old: &str, new: &str) {
        utf16::write(&format!("{old}{new}"));
        dui_changes_classes(old.encode_utf16().count());
    }

    #[test]
    fn the_log_names_what_changed_and_what_came_back() {
        assert_eq!(text(), "", "nothing is proven before the start");
        dui_changes_start();
        assert_eq!(text(), "0");
        assert_eq!(attribute("data-on"), NAMED);
        assert_eq!(attribute("class"), CLASSES);
        // `a b` became `a c` and then `a` again.
        classes("a b", "a");
        classes("a c", "a");
        assert_eq!(attribute("style"), STYLE);
        utf16::write("color: red;");
        dui_changes_style();
        dui_changes_state(FOCUS | STRUCTURE);
        assert_eq!(text(), "5\0.b\0.c\0=color: red;\0@data-on");
        utf16::write("media");
        dui_changes_attribute(true, false);
        assert!(text().starts_with('d'));
        dui_changes_end();
        attribute("data-on");
        assert_eq!(text(), "");
    }

    #[test]
    fn a_full_log_and_an_unnameable_change_prove_nothing_afterwards() {
        dui_changes_start();
        for index in 0..ENTRIES {
            classes(&format!("c{index}"), "");
        }
        assert_ne!(text(), "");
        classes("c0", "");
        assert_ne!(text(), "", "a known name takes no room");
        classes("last", "");
        assert_eq!(text(), "");
        classes("c0", "");
        assert_eq!(text(), "");
        for name in [&[0xd800][..], &[97, 0]] {
            dui_changes_start();
            assert!(!utf16::dui_utf16(name.len()).is_null());
            utf16::edit(|units| units.copy_from_slice(name));
            dui_changes_attribute(false, false);
            assert_eq!(text(), "");
        }
        dui_changes_start();
        utf16::write(&"x".repeat(UNITS));
        dui_changes_style();
        assert_eq!(text(), "");
    }
}

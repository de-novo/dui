//! Reusable transfer storage for DOM strings. Resolve all live handles
//! before writing. A caller never keeps a view across a WebAssembly call.
use std::cell::RefCell;

thread_local! {
    static UNITS: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_utf16(length: usize) -> *mut u16 {
    UNITS.with_borrow_mut(|units| {
        if units
            .try_reserve(length.saturating_sub(units.len()))
            .is_err()
        {
            return std::ptr::null_mut();
        }
        units.resize(length, 0);
        units.as_mut_ptr()
    })
}

pub fn read<T>(f: impl FnOnce(&[u16]) -> T) -> T {
    UNITS.with_borrow(|units| f(units))
}

/// Transform the current units without moving their backing allocation.
pub fn edit<T>(f: impl FnOnce(&mut [u16]) -> T) -> T {
    UNITS.with_borrow_mut(|units| f(units))
}

#[cfg(test)]
pub fn write(name: &str) {
    assert!(!dui_utf16(name.encode_utf16().count()).is_null());
    UNITS.with_borrow_mut(|units| {
        for (unit, value) in units.iter_mut().zip(name.encode_utf16()) {
            *unit = value;
        }
    });
}

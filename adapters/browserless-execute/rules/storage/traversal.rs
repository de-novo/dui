//! IndexedDB path and cursor traversal over an immutable snapshot.
//! The host owns the object graph, property access and cloned records.
use super::utf16;
use std::cell::RefCell;

thread_local! {
    static PATH: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

// The first word counts the exclusive end offsets that follow it. Offsets
// index JS code units directly, including isolated surrogates. The host copies
// them before invoking any property trap that could overwrite this buffer.
fn path_ends(units: &[u16], out: &mut Vec<u32>) {
    out.clear();
    out.push(0);
    for (i, &unit) in units.iter().enumerate() {
        if unit == u16::from(b'.') {
            out.push(i as u32);
        }
    }
    out.push(units.len() as u32);
    out[0] = (out.len() - 1) as u32;
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_path() -> *const u32 {
    PATH.with_borrow_mut(|out| {
        utf16::read(|units| path_ends(units, out));
        out.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_reverse() -> bool {
    utf16::read(|units| {
        ["prev", "prevunique"]
            .iter()
            .any(|name| units.iter().copied().eq(name.encode_utf16()))
    })
}

/// -2 cancels the callback, -1 delivers an exhausted cursor. Keep fractional
/// positions from advance() as invalid property lookups in either direction.
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_position(index: f64, size: usize, reverse: bool, aborted: bool) -> f64 {
    if aborted {
        return -2.;
    }
    if index.is_nan() || index >= size as f64 {
        return -1.;
    }
    if reverse && index.fract() == 0. {
        size as f64 - 1. - index
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_paths_keep_empty_components_and_utf16_offsets() {
        for (path, expected) in [
            ("", vec![1, 0]),
            (".a..", vec![4, 0, 2, 3, 4]),
            ("a.🦀.b", vec![3, 1, 4, 6]),
        ] {
            utf16::write(path);
            dui_idb_path();
            assert_eq!(PATH.with_borrow(Clone::clone), expected);
        }
        let mut out = vec![];
        path_ends(&[0xd800, 46, 0xdc00], &mut out);
        assert_eq!(out, [2, 1, 3]);
    }

    #[test]
    fn cursor_direction_and_terminal_callbacks() {
        for name in [
            "prev",
            "prevunique",
            "next",
            "nextunique",
            "PREV",
            "prev ",
            "",
        ] {
            utf16::write(name);
            let reverse = dui_idb_reverse();
            let positions = (0..4)
                .map(|i| dui_idb_position(i as f64, 3, reverse, false))
                .collect::<Vec<_>>();
            let expected = match name {
                "prev" | "prevunique" => [2., 1., 0., -1.],
                _ => [0., 1., 2., -1.],
            };
            assert_eq!(positions, expected);
        }
        for index in [0., 1., f64::NAN, f64::INFINITY] {
            assert_eq!(dui_idb_position(index, 0, false, false), -1.);
            assert_eq!(dui_idb_position(index, 0, true, true), -2.);
        }
        assert_eq!(dui_idb_position(1.5, 4, true, false), 1.5);
        assert_eq!(dui_idb_position(f64::NAN, 4, true, false), -1.);
        assert_eq!(dui_idb_position(1., 4, false, true), -2.);
    }
}

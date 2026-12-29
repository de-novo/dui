//! Decisions over ephemeral storage. The worker retains the realm's values,
//! getters, events and live transaction objects. Never retain stored values.
#[path = "storage/transaction.rs"]
mod transaction;
#[path = "storage/traversal.rs"]
mod traversal;
use super::utf16;
use std::{cell::RefCell, collections::BTreeMap};

const MAX_READS: usize = 512;
#[derive(Default)]
struct Reads {
    // The order of the entries in the report is the order of the first reads.
    indices: BTreeMap<Vec<u16>, usize>,
}
impl Reads {
    fn observe(&mut self, key: &[u16]) -> i32 {
        if let Some(&index) = self.indices.get(key) {
            return index as i32;
        }
        let next = self.indices.len();
        if next >= MAX_READS {
            return -2;
        }
        self.indices.insert(key.to_vec(), next);
        -1
    }
}
thread_local! {static READS:RefCell<Reads>=RefCell::default();}
/// A nonnegative result identifies a prior observation, -1 appends a new
/// observation and -2 omits a new observation at capacity.
#[unsafe(no_mangle)]
pub extern "C" fn dui_storage_read() -> i32 {
    utf16::read(|key| READS.with_borrow_mut(|reads| reads.observe(key)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_storage_named() -> bool {
    utf16::read(|property| {
        ![
            "constructor",
            "key",
            "getItem",
            "setItem",
            "removeItem",
            "clear",
            "length",
        ]
        .iter()
        .any(|standard| property.iter().copied().eq(standard.encode_utf16()))
    })
}
/// The jar separates entries on "; " and only the first '=' splits a pair.
/// Offsets use JS code units, including unpaired surrogates.
#[unsafe(no_mangle)]
pub extern "C" fn dui_storage_cookie(start: usize) -> usize {
    utf16::read(|jar| {
        let mut end = start;
        while end < jar.len() && !jar[end..].starts_with(&[59, 32]) {
            end += 1
        }
        end
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_storage_equals(start: usize, end: usize) -> i32 {
    utf16::read(|jar| {
        jar.get(start..end)
            .and_then(|s| s.iter().position(|&u| u == 61))
            .map_or(-1, |i| (i + start) as i32)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_number(a: f64, b: f64) -> i32 {
    // Preserve the existing comparator even for invalid dates and NaN.
    if a == b {
        0
    } else if a < b {
        -1
    } else {
        1
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_units(split: usize) -> i32 {
    utf16::read(|data| {
        let (a, b) = data.split_at(split.min(data.len()));
        a.cmp(b) as i32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_bound(order: i32, lower: bool, open: bool) -> bool {
    match order.cmp(&0) {
        std::cmp::Ordering::Equal => !open,
        std::cmp::Ordering::Less => !lower,
        std::cmp::Ordering::Greater => lower,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_advance(index: f64, count: f64) -> f64 {
    if count.is_nan() {
        return f64::NAN;
    }
    index + (count - 1.).max(0.)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_idb_slice(size: usize, count: f64) -> usize {
    let count = count.trunc();
    if count < 0. {
        size.saturating_sub((-count) as usize)
    } else {
        size.min(count as usize)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_keys_still_count_at_capacity() {
        let mut reads = Reads::default();
        for key in 0..512 {
            assert_eq!(reads.observe(&[key]), -1)
        }
        assert_eq!(reads.observe(&[700]), -2);
        assert_eq!(reads.observe(&[0]), 0);
        assert_eq!(reads.observe(&[511]), 511);
    }
    #[test]
    fn compare_code_units_and_prefixes() {
        utf16::write("𐀀\u{e000}");
        assert_eq!(dui_idb_units(2), -1);
        utf16::write("aab");
        assert_eq!(dui_idb_units(1), -1);
        assert_eq!(dui_idb_number(f64::NAN, 0.), 1);
        assert_eq!(dui_idb_number(-0., 0.), 0);
    }
    #[test]
    fn inclusive_and_exclusive_bounds() {
        for lower in [true, false] {
            assert!(dui_idb_bound(0, lower, false));
            assert!(!dui_idb_bound(0, lower, true));
            assert_eq!(dui_idb_bound(-1, lower, false), !lower);
            assert_eq!(dui_idb_bound(1, lower, false), lower);
        }
    }
    #[test]
    fn first_equals_and_cookie_delimiters() {
        utf16::write("n=a=b; token; x=;");
        assert_eq!(dui_storage_cookie(0), 5);
        assert_eq!(dui_storage_equals(0, 5), 1);
        assert_eq!(dui_storage_cookie(7), 12);
        assert_eq!(dui_storage_equals(7, 12), -1);
        assert_eq!(dui_storage_cookie(14), 17);
    }
    #[test]
    fn cursor_and_query_coercions() {
        assert!(dui_idb_advance(1., f64::NAN).is_nan());
        assert_eq!(dui_idb_advance(3., 0.), 3.);
        assert_eq!(dui_idb_slice(4, -1.8), 3);
        assert_eq!(dui_idb_slice(4, f64::NAN), 0);
        assert_eq!(dui_idb_slice(4, f64::INFINITY), 4);
    }
}

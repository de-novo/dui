//! HTML innerText and outerText. Keep offsets in UTF-16 code units so
//! DOMString values, including unpaired surrogates, round-trip unchanged.
use super::super::utf16;
use super::{TEXT_CONTENT, TEXT_EMPTY, TEXT_FRAME, TEXT_MEASURE, TEXT_UNKNOWN};
use std::cell::RefCell;

#[unsafe(no_mangle)]
pub extern "C" fn dui_text_read(children: bool, connected: bool, view: bool, local: bool) -> u32 {
    if !children {
        TEXT_EMPTY
    } else if !connected || !view {
        TEXT_CONTENT
    } else if !local {
        TEXT_FRAME
    } else {
        TEXT_MEASURE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_text_measured(hidden: bool) -> u32 {
    if hidden { TEXT_CONTENT } else { TEXT_UNKNOWN }
}

// A positive endpoint emits the substring since the previous endpoint.
// A negative endpoint consumes a whole line ending and emits one br.
// Zero denotes the empty Text required when replacing an outer element.
thread_local! {
    static RUNS:RefCell<Vec<i32>>=const{RefCell::new(Vec::new())};
}
fn split(input: &[u16], outer: bool, runs: &mut Vec<i32>) {
    runs.clear();
    let mut start = 0;
    let mut pos = 0;
    while pos < input.len() {
        let c = input[pos];
        if !matches!(c, 10 | 13) {
            pos += 1;
            continue;
        }
        if start < pos {
            runs.push(pos as i32);
        }
        pos += 1;
        if c == 13 && input.get(pos) == Some(&10) {
            pos += 1;
        }
        runs.push(-(pos as i32));
        start = pos;
    }
    if start < pos || (outer && input.is_empty()) {
        runs.push(pos as i32);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_text_split(outer: bool) -> usize {
    RUNS.with_borrow_mut(|runs| {
        utf16::read(|input| split(input, outer, runs));
        runs.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_text_runs() -> *const i32 {
    RUNS.with_borrow(|runs| runs.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries_use_original_units() {
        let mut runs = Vec::new();
        split(&[0xd800, 13, 10, 10, 13, 0xdc00], false, &mut runs);
        assert_eq!(runs, [1, -3, -4, -5, 6]);
        split(&[], true, &mut runs);
        assert_eq!(runs, [0]);
        split(&[], false, &mut runs);
        assert!(runs.is_empty());
        split(&[10, 13, 13, 10], true, &mut runs);
        assert_eq!(runs, [-1, -2, -4]);
    }
    #[test]
    fn only_non_rendering_proves_descendant_text() {
        assert_eq!(dui_text_read(false, true, true, true), TEXT_EMPTY);
        assert_eq!(dui_text_read(true, false, true, true), TEXT_CONTENT);
        assert_eq!(dui_text_read(true, true, false, false), TEXT_CONTENT);
        assert_eq!(dui_text_read(true, true, true, false), TEXT_FRAME);
        assert_eq!(dui_text_read(true, true, true, true), TEXT_MEASURE);
        assert_eq!(dui_text_measured(false), TEXT_UNKNOWN);
        assert_eq!(dui_text_measured(true), TEXT_CONTENT);
    }
}

//! Each document worker records only repeated paths. Scheduled text can
//! request a measurement, but a caller must obtain the box from the live
//! snapshot again. Retain exact UTF-16, including lone surrogate units.
use super::super::{
    protocol::protocol,
    readback::{SEPARATORS, TEXT_LIMIT},
    rectangles::wire,
    utf16,
};
use std::{cell::RefCell, collections::BTreeSet};

protocol! {
    PATHS=1, OBSERVED=2, LIVE=3,
    CURRENT_ONLY=1, PREVIOUS=2,
    MAX_PATH=512, MAX_TEXT=128,
    SKIP=0, TRACK=1, OBSERVE=2,
    STYLE=1, CHILDREN=2, CHARACTER=3,
    COMPACT=1, LARGE=2, SAMPLING_LAYOUTS=4, OTHER_LAYOUTS=6,
}
pub const LEAVES: [&str; 3] = ["span", "div", "p"];

#[derive(Default)]
struct Probes {
    scheduled: BTreeSet<Vec<u16>>,
    seen: BTreeSet<Vec<u16>>,
    repeated: Vec<Vec<u16>>,
    /// The paths of texts that no live layout answered.
    open: BTreeSet<Vec<u16>>,
    observed: Vec<Vec<u16>>,
    words: Vec<Vec<u16>>,
    live: Vec<Vec<u16>>,
    next: usize,
    end: usize,
    asked: usize,
}

fn split(unit: &u16) -> bool {
    matches!(*unit, 9 | 10 | 13 | 32)
}

fn add(target: &mut Vec<Vec<u16>>, run: &[u16]) {
    if target.len() < TEXT_LIMIT && !target.iter().any(|item| item == run) {
        target.push(run.to_vec());
    }
}
fn add_words(target: &mut Vec<Vec<u16>>, phrase: &[u16]) {
    for word in phrase.split(split).filter(|s| !s.is_empty()) {
        if target.len() >= TEXT_LIMIT {
            break;
        }
        add(target, word);
    }
}
fn extend(target: &mut Vec<Vec<u16>>, other: &[Vec<u16>]) {
    for item in other {
        if target.len() >= TEXT_LIMIT {
            break;
        }
        add(target, item);
    }
}
fn separators_and_words(target: &mut Vec<Vec<u16>>, words: &[Vec<u16>]) {
    for sep in SEPARATORS {
        add(target, &sep.encode_utf16().collect::<Vec<_>>());
    }
    extend(target, words);
}

impl Probes {
    fn path(&mut self, key: &[u16]) -> bool {
        if key.len() > MAX_PATH as usize {
            return false;
        }
        if self.seen.insert(key.to_vec()) {
            return true;
        }
        if self.repeated.iter().any(|entry| entry == key) {
            return true;
        }
        if self.repeated.len() >= TEXT_LIMIT && !self.scheduled.contains(key) {
            return false;
        }
        self.repeated.push(key.to_vec());
        true
    }

    fn observe(&mut self, text: &[u16]) {
        if text.len() <= MAX_TEXT as usize && self.observed.len() < TEXT_LIMIT {
            add(&mut self.observed, text);
            add_words(&mut self.words, text);
        }
    }

    fn report(&mut self) -> bool {
        if !self.repeated.iter().any(|key| self.open.contains(key)) {
            return false;
        }
        if !self.observed.is_empty() {
            separators_and_words(&mut self.observed, &self.words);
        }
        true
    }

    fn start(&mut self, current: &[u16]) {
        self.next = 0;
        self.end = TEXT_LIMIT * 2;
        self.live.clear();
        add(&mut self.live, current);
        extend(&mut self.live, &self.observed);
        separators_and_words(&mut self.live, &self.words);
    }

    /// A partial dictionary has room for the current text and every old run.
    /// Start directly in the whole-run pass.
    fn start_partial(&mut self, current: &[u16], previous: usize) {
        self.next = TEXT_LIMIT;
        self.end = TEXT_LIMIT + previous;
        self.live.clear();
        add(&mut self.live, current);
    }

    /// Ask for each old phrase once for its words, then once for the
    /// entire run. Stop requesting transfer as soon as the list is full.
    fn next_run(&self) -> i32 {
        if self.next >= self.end || self.live.len() >= TEXT_LIMIT {
            return -1;
        }
        (self.next % TEXT_LIMIT) as i32
    }

    fn extra(&mut self, input: &[u16]) {
        if self.next < TEXT_LIMIT {
            if input.iter().any(split) {
                add_words(&mut self.live, input);
            }
        } else {
            add(&mut self.live, input);
        }
        self.next += 1;
    }

    fn list(&self, which: u32) -> &[Vec<u16>] {
        match which {
            PATHS => &self.repeated,
            OBSERVED => &self.observed,
            LIVE => &self.live,
            _ => &[],
        }
    }
}

thread_local! {
    static PROBES: RefCell<Probes> = RefCell::new(Probes::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_schedule() {
    utf16::read(|key| {
        PROBES.with_borrow_mut(|p| {
            p.scheduled.insert(key.to_vec());
        })
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_scheduled() -> bool {
    utf16::read(|key| PROBES.with_borrow(|p| p.scheduled.contains(key)))
}

/// Avoid transferring an oversized run. Its path may still be repeated.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_track(path: usize, text: usize, lookup: bool) -> u32 {
    if !lookup || path > MAX_PATH as usize {
        SKIP
    } else if text <= MAX_TEXT as usize {
        OBSERVE
    } else {
        TRACK
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_path() -> bool {
    utf16::read(|key| PROBES.with_borrow_mut(|p| p.path(key)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_observe() {
    utf16::read(|text| PROBES.with_borrow_mut(|p| p.observe(text)));
}
/// Only a text without an answer needs another run that is told of it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_open() {
    utf16::read(|key| {
        PROBES.with_borrow_mut(|p| {
            p.open.insert(key.to_vec());
        })
    });
}

/// Whether a text that nobody announced is measured when the script asks for it. A run
/// that was told nothing or that repeats a failed start cannot do so. A box that is known
/// for the element does not count: it can be the one of an earlier text.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_unannounced(live: bool, told: bool, recovers: bool) -> bool {
    live && told && !recovers
}

/// A message of the server starts another bounded piece of work.
pub(crate) fn renew() {
    PROBES.with_borrow_mut(|p| p.asked = 0);
}

/// A key with no size is still a previous attempt. A batch with no reply cannot be extended.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_further(has_boxes: bool, attempted: bool) -> bool {
    has_boxes && !attempted
}

/// Only a completed exchange returning no answer asks for a fresh snapshot.
/// An empty object is an answer, and a thrown exchange leaves the size unknown.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_retry(completed: bool, answered: bool) -> bool {
    completed && !answered
}

/// Reserves a question of `bytes` for one more text in a page that the caller has laid out
/// already. The caller has the same limits.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_ask(bytes: usize) -> bool {
    PROBES.with_borrow_mut(|p| {
        let allowed = bytes <= wire::TEXT && p.asked < wire::TEXTS;
        p.asked += usize::from(allowed);
        allowed
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_report() -> bool {
    PROBES.with_borrow_mut(Probes::report)
}

/// Select the strings to send, retaining an oversized dictionary unchanged.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_batch(previous: usize) -> u32 {
    if previous == 0 {
        CURRENT_ONLY
    } else if dui_glyph_start(previous) {
        LIVE
    } else {
        PREVIOUS
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_start(previous: usize) -> bool {
    if previous == 0 || previous > TEXT_LIMIT {
        return false;
    }
    utf16::read(|input| {
        PROBES.with_borrow_mut(|p| {
            if previous == TEXT_LIMIT {
                p.start(input);
            } else {
                p.start_partial(input, previous);
            }
        })
    });
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_next() -> i32 {
    PROBES.with_borrow(Probes::next_run)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_add() {
    utf16::read(|input| PROBES.with_borrow_mut(|p| p.extra(input)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_count(which: u32) -> usize {
    PROBES.with_borrow(|p| p.list(which).len())
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_length(which: u32, index: usize) -> usize {
    PROBES.with_borrow(|p| p.list(which).get(index).map_or(0, Vec::len))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_run(which: u32, index: usize) -> *const u16 {
    PROBES.with_borrow(|p| {
        p.list(which)
            .get(index)
            .map_or(std::ptr::null(), Vec::as_ptr)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_valid() -> bool {
    utf16::read(|text| {
        text.len() <= MAX_TEXT as usize && !text.iter().any(|unit| matches!(*unit, 9 | 10 | 13))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_leaf(body: bool, supported: bool, html: bool) -> bool {
    body && supported && html
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_content(children: u32, first: bool, text: bool) -> bool {
    children <= 1 && (!first || text)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_eligible(absolute: bool, pre: bool, left: bool, top: bool) -> bool {
    absolute && pre && left && top
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_live(
    enabled: bool,
    length: usize,
    capturing: bool,
    scrolled: bool,
) -> bool {
    enabled && length <= MAX_TEXT as usize && !capturing && !scrolled
}

/// Only these mutations can leave other strings in the batch valid.
/// The corresponding getter or node comparison must run in the host.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_mutation(
    target: bool,
    attributes: bool,
    style: bool,
    children: bool,
    character: bool,
) -> u32 {
    if target && attributes && style {
        STYLE
    } else if target && children {
        CHILDREN
    } else if character {
        CHARACTER
    } else {
        SKIP
    }
}

/// Query only the live value requested by the mutation classifier. A
/// text-only edit is local to the probed leaf. Other descendants and
/// unrelated mutations invalidate that snapshot even at the same path.
#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_changed(check: u32, same: bool, nodes: usize, texts: usize) -> bool {
    match check {
        STYLE | CHARACTER => !same,
        CHILDREN => nodes != texts,
        _ => true,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_reuse(
    node: bool,
    path: bool,
    changed: bool,
    revision: bool,
    url: bool,
    x: bool,
    y: bool,
) -> bool {
    node && path && !changed && revision && url && x && y
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_layout(
    attempt: bool,
    count: u32,
    requested: bool,
    measured: bool,
) -> bool {
    attempt
        && count
            < if requested && !measured {
                SAMPLING_LAYOUTS
            } else {
                OTHER_LAYOUTS
            }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_glyph_frame(bytes: usize) -> u32 {
    if bytes > wire::DECODED {
        SKIP
    } else if bytes <= wire::COMPACT {
        COMPACT
    } else {
        LARGE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn capacity_is_shared_by_different_repeated_paths() {
        let mut p = Probes::default();
        assert!(!p.path(&vec![0; 513]));
        assert_eq!(dui_glyph_track(513, 1, true), SKIP);
        assert_eq!(dui_glyph_track(1, 1, false), SKIP);
        assert_eq!(dui_glyph_track(512, 129, true), TRACK);
        assert_eq!(dui_glyph_track(512, 128, true), OBSERVE);
        for id in 0..TEXT_LIMIT {
            let path = &[id as u16];
            assert!(p.path(path));
            p.open.insert(path.to_vec());
            if id == 0 {
                assert!(!p.report());
            }
            assert!(p.path(path));
        }
        assert!(p.path(&[0]));
        assert!(p.path(&[900]));
        assert!(!p.path(&[900]));
        p.scheduled.insert(vec![900]);
        assert!(p.path(&[900]));
        assert_eq!(p.repeated.len(), TEXT_LIMIT + 1);
    }

    #[test]
    fn saturated_runs_are_distinct_and_keep_the_live_string_first() {
        let mut p = Probes::default();
        p.observe(&units("old words"));
        p.start(&units("latest"));
        let mut previous: Vec<_> = (0..TEXT_LIMIT).map(|n| units(&n.to_string())).collect();
        previous[TEXT_LIMIT - 1] = units("late phrase");
        while let Ok(i) = usize::try_from(p.next_run()) {
            p.extra(&previous[i]);
        }
        assert_eq!(p.live.len(), TEXT_LIMIT);
        let first = &[
            "latest",
            "old words",
            " ",
            "\u{a0}",
            "old",
            "words",
            "late",
            "phrase",
        ]
        .map(units);
        assert_eq!(&p.live[..first.len()], first);
        p.start(&[0xd801, 0, 0xdc00]);
        assert_eq!(p.live[0], [0xd801, 0, 0xdc00]);
        assert!(!p.live.contains(&units("late")));
    }

    #[test]
    fn a_replacement_batch_includes_the_missing_text_and_keeps_old_runs() {
        for count in [1, TEXT_LIMIT - 1] {
            let old: Vec<_> = (0..count).map(|i| i.to_string()).collect();
            for current in ["new label", "0"] {
                utf16::write(current);
                assert!(dui_glyph_start(count));
                for (index, text) in old.iter().enumerate() {
                    assert_eq!(dui_glyph_next(), index as i32);
                    utf16::write(text);
                    dui_glyph_add();
                }
                assert_eq!(dui_glyph_next(), -1);
                PROBES.with_borrow(|p| {
                    assert_eq!(p.live[0], units(current));
                    assert_eq!(p.live.len(), count + usize::from(current != "0"));
                    for text in &old {
                        assert!(p.live.contains(&units(text)));
                    }
                });
            }
        }
    }

    #[test]
    fn limits_count_utf16_units_and_do_not_split_nonbreaking_spaces() {
        let mut p = Probes::default();
        p.observe(&units("a\u{a0}b\tc"));
        p.observe(&[0; 129]);
        assert_eq!(p.words, [units("a\u{a0}b"), units("c")]);
        assert_eq!(p.observed.len(), 1);
        for (text, valid) in [
            ("🍋".repeat(64), true),
            ("🍋".repeat(65), false),
            ("a\rb".into(), false),
        ] {
            utf16::write(&text);
            assert_eq!(dui_glyph_valid(), valid);
        }
    }
    #[test]
    fn a_single_lookup_never_proves_a_second_read() {
        utf16::write("key");
        assert!(!dui_glyph_scheduled());
        dui_glyph_schedule();
        assert!(dui_glyph_scheduled());
        assert!(dui_glyph_path());
        utf16::write("hi there");
        dui_glyph_observe();
        assert!(!dui_glyph_report());
        utf16::write("key");
        assert!(dui_glyph_path());
        assert!(!dui_glyph_report(), "every text was answered");
        dui_glyph_open();
        assert!(dui_glyph_report());
        assert_eq!(dui_glyph_count(OBSERVED), 5);
        assert_eq!(dui_glyph_length(PATHS, 0), 3);
        assert_eq!(dui_glyph_length(99, 0), 0);
        assert!(!dui_glyph_run(PATHS, 0).is_null());
        assert!(dui_glyph_run(PATHS, 1).is_null());
        assert!(!dui_glyph_start(0));
        assert!(!dui_glyph_start(TEXT_LIMIT + 1));
        assert!(dui_glyph_start(TEXT_LIMIT));
        assert_eq!(dui_glyph_next(), 0);
        dui_glyph_add();
        assert_eq!(dui_glyph_next(), 1);
        assert_eq!(dui_glyph_length(LIVE, 0), 3);
    }
    #[test]
    fn a_probe_reuses_only_its_own_leaf_and_same_style() {
        for check in [STYLE, CHARACTER] {
            assert!(!dui_glyph_changed(check, true, 0, 0));
            assert!(dui_glyph_changed(check, false, 0, 0));
        }
        assert!(dui_glyph_changed(SKIP, true, 0, 0));
        assert!(!dui_glyph_changed(CHILDREN, false, 0, 0));
        assert!(!dui_glyph_changed(CHILDREN, false, 2, 2));
        assert!(dui_glyph_changed(CHILDREN, true, 2, 1));
        assert!(dui_glyph_changed(CHILDREN, false, 1, 2));
    }

    #[test]
    fn different_urls_or_scroll_positions_invalidate_the_batch() {
        let reuse = |[node, path, changed, revision, url, x, y]: [bool; 7]| {
            dui_glyph_reuse(node, path, changed, revision, url, x, y)
        };
        let original = [true, true, false, true, true, true, true];
        assert!(reuse(original));
        for index in 0..original.len() {
            let mut changed = original;
            changed[index] = !changed[index];
            assert!(!reuse(changed));
        }
        assert!(dui_glyph_layout(true, 3, true, false));
        assert!(!dui_glyph_layout(true, 4, true, false));
        assert!(dui_glyph_layout(true, 5, false, false));
        assert!(dui_glyph_layout(true, 5, true, true));
        assert!(!dui_glyph_layout(true, 6, false, false));
        assert!(!dui_glyph_layout(false, 0, false, false));
        assert_eq!(dui_glyph_frame(wire::COMPACT), COMPACT);
        assert_eq!(dui_glyph_frame(wire::COMPACT + 1), LARGE);
        assert_eq!(dui_glyph_frame(wire::DECODED), LARGE);
        assert_eq!(dui_glyph_frame(wire::DECODED + 1), SKIP);
    }

    #[test]
    fn only_positioned_text_leaves_can_use_a_live_dictionary() {
        assert!(dui_glyph_leaf(true, true, true));
        assert!(!dui_glyph_leaf(true, false, true));
        assert!(!dui_glyph_leaf(false, true, true));
        assert!(!dui_glyph_leaf(true, true, false));
        assert!(dui_glyph_content(0, false, false));
        assert!(dui_glyph_content(1, true, true));
        assert!(!dui_glyph_content(2, true, true));
        assert!(!dui_glyph_content(1, true, false));
        assert!(dui_glyph_eligible(true, true, true, true));
        assert!(!dui_glyph_eligible(true, true, false, true));
        assert!(dui_glyph_live(true, 128, false, false));
        assert!(!dui_glyph_live(true, 129, false, false));
        assert!(!dui_glyph_live(false, 12, false, false));
        assert!(!dui_glyph_live(true, 12, true, false));
        assert!(!dui_glyph_live(true, 12, false, true));
        assert_eq!(LEAVES.len(), 3);
        assert!(CODES.contains(&("COMPACT", COMPACT)));
    }

    #[test]
    fn a_further_text_retries_only_after_a_null_reply() {
        utf16::write("current");
        assert_eq!(dui_glyph_batch(0), CURRENT_ONLY);
        assert_eq!(dui_glyph_batch(1), LIVE);
        assert_eq!(dui_glyph_batch(TEXT_LIMIT), LIVE);
        assert_eq!(dui_glyph_batch(TEXT_LIMIT + 1), PREVIOUS);
        for (boxes, attempted, ask) in [
            (false, false, false),
            (false, true, false),
            (true, true, false),
            (true, false, true),
        ] {
            assert_eq!(dui_glyph_further(boxes, attempted), ask);
        }
        assert!(!dui_glyph_retry(true, true), "empty object or measured box");
        assert!(dui_glyph_retry(true, false), "null");
        assert!(!dui_glyph_retry(false, false), "exception");
    }

    #[test]
    fn an_unannounced_text_is_measured_only_in_a_run_that_was_told_sizes() {
        assert!(dui_glyph_unannounced(true, true, false));
        for [live, told, recovers] in [
            [false, true, false],
            [true, false, false],
            [true, true, true],
        ] {
            let at_once = dui_glyph_unannounced(live, told, recovers);
            assert!(!at_once);
        }
        for _ in 0..2 {
            assert!(!dui_glyph_ask(wire::TEXT + 1));
            let asked = (0..300).filter(|_| dui_glyph_ask(wire::TEXT)).count();
            assert_eq!(asked, wire::TEXTS);
            renew();
        }
    }

    #[test]
    fn unrelated_mutations_have_no_exception_even_when_they_look_like_text_changes() {
        assert_eq!(dui_glyph_mutation(true, true, true, false, false), STYLE);
        assert_eq!(dui_glyph_mutation(false, true, true, false, false), SKIP);
        assert_eq!(dui_glyph_mutation(true, true, false, false, false), SKIP);
        assert_eq!(
            dui_glyph_mutation(true, false, false, true, false),
            CHILDREN
        );
        assert_eq!(dui_glyph_mutation(false, false, false, true, false), SKIP);
        assert_eq!(
            dui_glyph_mutation(false, false, false, false, true),
            CHARACTER
        );
    }
}

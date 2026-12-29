//! Ordered set membership during one loading cycle, including detached faces.
//! Only numeric face handles live here. The host dispatches events and promises.
use super::super::protocol::protocol;
use super::{FIELDS, utf16};
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Batch {
    loading: Vec<u32>,
    loaded: Vec<u32>,
    failed: Vec<u32>,
    busy: bool,
    stuck: bool,
    fulfilled: bool,
}

protocol! {
    INIT=0, BEGIN=1, LOADED=2, FAILED=3, REMOVE=4, CLEAR=5, READY=6, FULFILLED=7,
    START=1, REPLACE=2, FINISH=4,
    ACCEPT=0, UNAVAILABLE=1, ORIGIN=2, CORS=3,
    DATA=1, ARTIFACT=2, RECORDED=3, LOCAL=4, UNSUPPORTED=5, INVALID=6,
    UNLOADED=0, LOADING=1, SUCCESS=2, ERROR=3,
    CALL=1, BINARY=2, RESOLVE=3, REJECT=4, SYNTAX=5,
}

pub const STATUS: [&str; 4] = ["unloaded", "loading", "loaded", "error"];

/// load() is idempotent. A binary source starts by task even if nobody
/// called load(), whereas a syntax error is terminal from construction.
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_transition(status: u32, event: u32, css: bool) -> u32 {
    match (status, event) {
        (UNLOADED, CALL) if css => LOADING,
        (UNLOADED, BINARY) if !css => LOADING,
        (LOADING, RESOLVE) => SUCCESS,
        (LOADING, REJECT) | (UNLOADED, SYNTAX) => ERROR,
        _ => status,
    }
}

impl Batch {
    fn update(&mut self, op: u32, id: u32, ready: bool) -> u32 {
        match op {
            INIT => {
                self.busy = !ready;
                self.stuck = !ready;
                return 0;
            }
            BEGIN => {
                if self.loading.contains(&id) {
                    return 0;
                }
                self.loading.push(id);
                if self.busy {
                    return 0;
                }
                self.busy = true;
                return START
                    | if std::mem::take(&mut self.fulfilled) {
                        REPLACE
                    } else {
                        0
                    };
            }
            LOADED | FAILED => {
                let Some(index) = self.loading.iter().position(|v| *v == id) else {
                    return 0;
                };
                self.loading.remove(index);
                if op == LOADED {
                    self.loaded.push(id)
                } else {
                    self.failed.push(id)
                }
            }
            REMOVE => {
                for list in [&mut self.loading, &mut self.loaded, &mut self.failed] {
                    if let Some(index) = list.iter().position(|v| *v == id) {
                        list.remove(index);
                    }
                }
            }
            CLEAR => {
                self.loaded.clear();
                self.failed.clear();
                if self.loading.is_empty() {
                    return 0;
                }
                self.loading.clear();
            }
            READY => {}
            FULFILLED => {
                self.fulfilled = true;
                return 0;
            }
            _ => return 0,
        }
        if !self.busy || (!self.loading.is_empty() && !(op == READY && self.stuck)) {
            return 0;
        }
        if !ready {
            self.stuck = true;
            return 0;
        }
        self.stuck = false;
        self.busy = false;
        self.fulfilled = true;
        FINISH
    }
}
thread_local! {
    static SETS: RefCell<Vec<Batch>> = const { RefCell::new(Vec::new()) };
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_set(ready: bool) -> usize {
    SETS.with_borrow_mut(|sets| {
        let mut set = Batch::default();
        set.update(INIT, 0, ready);
        sets.push(set);
        sets.len() - 1
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_update(set: usize, op: u32, id: u32, ready: bool) -> u32 {
    SETS.with_borrow_mut(|sets| sets.get_mut(set).map_or(0, |s| s.update(op, id, ready)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_busy(set: usize) -> bool {
    SETS.with_borrow(|sets| sets.get(set).is_some_and(|s| s.busy))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_events(set: usize) -> usize {
    SETS.with_borrow_mut(|sets| {
        FIELDS.with_borrow_mut(|out| {
            out.clear();
            if let Some(s) = sets.get_mut(set) {
                out.push(s.loaded.len() as u32);
                out.append(&mut s.loaded);
                out.append(&mut s.failed);
            }
            out.len()
        })
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_sources() -> usize {
    16
}
// A report or time snapshot gets its own allowance. A body that does
// not fit must not consume space needed by a later, smaller source.
const BODY_LIMIT: usize = 12 * 1024 * 1024;
thread_local! { static REMAINING:Cell<usize>=const{Cell::new(BODY_LIMIT)}; }

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_snapshot() {
    REMAINING.set(BODY_LIMIT);
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_evidence(len: usize) -> bool {
    let Some(left) = REMAINING.get().checked_sub(len) else {
        return false;
    };
    REMAINING.set(left);
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_reportable(added: bool, requested: bool) -> bool {
    added || requested
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_id(sequence: u32) -> usize {
    super::DESCRIPTION.with_borrow_mut(|text| {
        *text = format!("browserless-runtime-fontface/fontface-{sequence:06}");
        text.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_css_length(len: usize) -> usize {
    len.min(256 * 1024)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_tech() -> bool {
    utf16::read(|s| {
        !matches!(
            String::from_utf16_lossy(s).to_ascii_lowercase().as_str(),
            "incremental" | "features-graphite"
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_hint() -> bool {
    utf16::read(|s| {
        let text = String::from_utf16_lossy(s);
        text.split_once('\0')
            .is_some_and(|(format, hint)| hint.is_empty() || format.eq_ignore_ascii_case(hint))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_remote(fetched: bool, origin: bool, wildcard: bool) -> u32 {
    if !fetched {
        UNAVAILABLE
    } else if !origin {
        ORIGIN
    } else if !wildcard {
        CORS
    } else {
        ACCEPT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_route(
    local: bool,
    supported: bool,
    valid: bool,
    data: bool,
    same_origin: bool,
    file: bool,
) -> u32 {
    if local {
        LOCAL
    } else if !supported {
        UNSUPPORTED
    } else if !valid {
        INVALID
    } else if data {
        DATA
    } else if same_origin || file {
        ARTIFACT
    } else {
        RECORDED
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_font_stop(loaded: bool, pending: bool) -> bool {
    loaded || pending
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_font_keyword() -> bool {
    utf16::read(|s| {
        matches!(
            String::from_utf16_lossy(s).to_ascii_lowercase().as_str(),
            "inherit" | "initial" | "revert" | "revert-layer" | "unset"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_cannot_restart_or_complete_twice() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        assert_eq!(
            STATUS[dui_font_transition(UNLOADED, CALL, false) as usize],
            "unloaded"
        );
        assert_eq!(dui_font_transition(UNLOADED, BINARY, false), LOADING);
        assert_eq!(dui_font_transition(UNLOADED, CALL, true), LOADING);
        for (event, result) in [(RESOLVE, SUCCESS), (REJECT, ERROR)] {
            assert_eq!(dui_font_transition(LOADING, event, true), result);
            assert_eq!(dui_font_transition(result, CALL, true), result);
            assert_eq!(dui_font_transition(result, RESOLVE, true), result);
        }
        assert_eq!(dui_font_transition(UNLOADED, SYNTAX, true), ERROR);
    }

    #[test]
    fn removing_a_face_before_dispatch_drops_its_event_handle() {
        let set = dui_font_set(true);
        let update = |op, id| dui_font_update(set, op, id, true);
        update(FULFILLED, 0);
        assert_eq!(update(BEGIN, 7), START | REPLACE);
        assert_eq!(update(BEGIN, 7), 0);
        update(BEGIN, 8);
        update(BEGIN, 9);
        assert_eq!(update(FAILED, 8), 0);
        assert_eq!(update(LOADED, 7), 0);
        assert_eq!(update(LOADED, 9), FINISH);
        update(REMOVE, 7);
        assert_eq!(dui_font_events(set), 3);
        FIELDS.with_borrow(|ids| assert_eq!(ids, &[1, 9, 8]));
        assert_eq!(dui_font_events(set), 1);
        assert_eq!(update(BEGIN, 9), START | REPLACE);
        assert_eq!(update(CLEAR, 0), FINISH);
        assert_eq!(update(FAILED, 9), 0);
    }

    #[test]
    fn ready_waits_for_the_document_and_releases_once() {
        let set = dui_font_set(false);
        assert!(dui_font_busy(set));
        assert_eq!(dui_font_update(set, BEGIN, 2, false), 0);
        assert_eq!(dui_font_update(set, LOADED, 2, false), 0);
        assert_eq!(dui_font_update(set, READY, 0, true), FINISH);
        assert_eq!(dui_font_update(set, READY, 0, true), 0);
        assert!(!dui_font_busy(set));
    }

    #[test]
    fn source_priority_and_evidence_bounds_are_independent() {
        assert_eq!(
            dui_font_route(true, false, false, false, false, false),
            LOCAL
        );
        assert_eq!(
            dui_font_route(false, false, true, true, false, false),
            UNSUPPORTED
        );
        assert_eq!(
            dui_font_route(false, true, true, false, false, true),
            ARTIFACT
        );
        assert_eq!(
            dui_font_route(false, true, true, false, false, false),
            RECORDED
        );
        assert_eq!(dui_font_remote(false, false, false), UNAVAILABLE);
        assert_eq!(dui_font_remote(true, false, false), ORIGIN);
        assert_eq!(dui_font_remote(true, true, false), CORS);
        assert_eq!(dui_font_remote(true, true, true), ACCEPT);
        assert!(dui_font_stop(false, true));
        assert!(!dui_font_stop(false, false));
        dui_font_snapshot();
        assert!(dui_font_evidence(BODY_LIMIT - 1));
        assert!(!dui_font_evidence(usize::MAX));
        assert!(dui_font_evidence(1));
        assert!(!dui_font_evidence(1));
        dui_font_snapshot();
        assert!(dui_font_evidence(BODY_LIMIT));
        assert!(!dui_font_reportable(false, false));
        assert!(dui_font_reportable(false, true));
        assert!(dui_font_reportable(true, false));
        for (n, suffix) in [(1, "000001"), (1000000, "1000000")] {
            let len = dui_font_id(n);
            super::super::DESCRIPTION.with_borrow(|text| {
                assert_eq!(text.len(), len);
                assert!(text.ends_with(suffix));
            });
        }
        assert_eq!(dui_font_css_length(usize::MAX), 262144);
        assert_eq!(dui_font_sources(), 16);
        let grammars: std::collections::BTreeMap<_, _> =
            super::super::GRAMMARS.into_iter().collect();
        for (name, _) in super::super::INITIAL {
            assert_eq!(grammars.contains_key(name), name != "unicodeRange");
        }
    }
}

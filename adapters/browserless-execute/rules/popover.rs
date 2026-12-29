//! HTML popover steps. Live nodes, task callbacks and DOM exceptions belong to
//! the owning realm. Never hold a Rust borrow across a dispatch or focus call.
use super::{protocol::protocol, utf16};
use std::cell::RefCell;

protocol! {
 NONE=0, AUTO=1, HINT=2, MANUAL=3,
 CHECK=0, SHOW=1, HIDE=2, TOGGLE=3,
 SKIP=0, VALID=1, MISSING=2, DISCONNECTED=3, ADOPTED=4, MODAL=5, FULLSCREEN=6,
 BUTTON=1, SUBMIT=2, RESET=3, INERT=4,
 SELF=1, DESCENDANT=2, DIALOG=3,
 ADD=1, REMOVE=2, DEFER=3, FLUSH=4,
 CLOSED=0, OPEN=1, PENDING=2,
 PARENT=1, ANCESTORS=2, CHILDREN=3, DESCENDANTS=4, PREVIOUS=5, BEFORE=6, NEXT=7, AFTER=8,
}

pub const MODES: [Option<&str>; 4] = [None, Some("auto"), Some("hint"), Some("manual")];
pub const ACTIONS: [&str; 4] = ["", "show", "hide", "toggle"];
pub const ERRORS: [&str; 7] = [
    "",
    "",
    "The element does not have a popover attribute.",
    "The popover element is not connected.",
    "The popover document changed.",
    "A modal dialog cannot be shown as a popover.",
    "A fullscreen element cannot be shown as a popover.",
];

pub fn toggle_states(state: u32) -> (&'static str, &'static str) {
    let name = |open: bool| if open { "open" } else { "closed" };
    (name(state & OPEN != 0), name(state & 4 != 0))
}

fn keyword(f: impl FnOnce(&str) -> u32) -> u32 {
    utf16::read(|s| f(&String::from_utf16_lossy(s).to_ascii_lowercase()))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_mode() -> u32 {
    keyword(|v| match v {
        "" | "auto" => AUTO,
        "hint" => HINT,
        _ => MANUAL,
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_action() -> u32 {
    keyword(|v| match v {
        "show" => SHOW,
        "hide" => HIDE,
        _ => TOGGLE,
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_button(input: bool, command: bool, in_select: bool) -> u32 {
    keyword(|v| match v {
        "submit" => SUBMIT,
        "image" if input => SUBMIT,
        "reset" => RESET,
        "button" => BUTTON,
        _ if input => NONE,
        _ if command || in_select => INERT,
        _ => SUBMIT,
    })
}

/// A repeated method call is a no-op even on a disconnected element. Check
/// attribute presence first, including after a beforetoggle callback.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_inspect(present: bool, showing: bool, expected: bool) -> bool {
    present && showing == expected
}

pub fn exception(code: u32) -> &'static str {
    if code == MISSING {
        "NotSupportedError"
    } else {
        "InvalidStateError"
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_valid(
    present: bool,
    showing: bool,
    expected: bool,
    connected: bool,
    same_document: bool,
    modal: bool,
    fullscreen: bool,
) -> u32 {
    if !present {
        MISSING
    } else if !dui_popover_inspect(present, showing, expected) {
        SKIP
    } else if !expected && !connected {
        DISCONNECTED
    } else if !same_document {
        ADOPTED
    } else if modal {
        MODAL
    } else if fullscreen {
        FULLSCREEN
    } else {
        VALID
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_request(showing: bool, action: u32, invoker: bool) -> u32 {
    match (showing, action) {
        (true, HIDE | TOGGLE) => HIDE,
        (false, SHOW | TOGGLE) => SHOW,
        (true, SHOW) if !invoker => SHOW,
        _ => CHECK,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_focus(dialog: bool, autofocus: bool) -> u32 {
    if dialog {
        DIALOG
    } else if autofocus {
        SELF
    } else {
        DESCENDANT
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_candidate(
    disabled: bool,
    href: bool,
    editable: bool,
    index: bool,
) -> bool {
    keyword(|tag| match tag {
        "input" | "select" | "textarea" | "button" => u32::from(!disabled),
        "summary" => 1,
        _ => u32::from((tag == "a" && href) || editable || index),
    }) != 0
}

/// A queued toggle retains the first old state, even if the element returns to
/// that state before the virtual queue drains. Its source is always the last.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_toggle(previous: u32, opening: bool) -> u32 {
    PENDING
        | (u32::from(opening) << 2)
        | if previous & PENDING != 0 {
            previous & OPEN
        } else if opening {
            CLOSED
        } else {
            OPEN
        }
}

#[derive(Clone, Copy)]
struct Entry {
    id: u32,
    mode: u32,
    pending: bool,
}
#[derive(Default)]
struct Layer {
    entries: Vec<Entry>,
    showing: bool,
    hiding: Vec<u32>,
    hint_parent: u32,
}
impl Layer {
    fn update(&mut self, op: u32, id: u32, mode: u32, ancestor: u32) {
        match op {
            ADD => {
                self.entries.retain(|e| e.id != id);
                if mode == HINT && self.list(AUTO).any(|p| p == ancestor) {
                    self.hint_parent = ancestor;
                }
                self.entries.push(Entry {
                    id,
                    mode,
                    pending: false,
                });
            }
            REMOVE => self.entries.retain(|e| e.id != id),
            DEFER => {
                if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
                    e.pending = true;
                }
            }
            FLUSH => self.entries.retain(|e| !e.pending),
            _ => return,
        }
        if (op != ADD && id == self.hint_parent) || self.list(HINT).next().is_none() {
            self.hint_parent = 0;
        }
    }
    fn list(&self, mode: u32) -> impl DoubleEndedIterator<Item = u32> + '_ {
        self.entries
            .iter()
            .filter(move |e| !e.pending && (mode == NONE || e.mode == mode))
            .map(|e| e.id)
    }
    fn snapshot(&self, mode: u32, until: u32) -> Vec<u32> {
        if mode == NONE {
            return self.list(AUTO).chain(self.list(HINT)).collect();
        }
        self.list(mode)
            .rev()
            .take_while(|&id| id != until)
            .collect()
    }
    fn start(&mut self, id: u32) -> bool {
        if id == 0 {
            if self.showing || !self.hiding.is_empty() {
                return false;
            }
            self.showing = true;
        } else {
            let nested = self.hiding.contains(&id);
            self.hiding.push(id);
            return !nested;
        }
        true
    }
}
thread_local! {
 static DOCUMENTS:RefCell<Vec<Layer>>=const{RefCell::new(Vec::new())};
 static SNAPSHOT:RefCell<Vec<u32>>=const{RefCell::new(Vec::new())};
}
fn layer<T>(doc: usize, f: impl FnOnce(&mut Layer) -> T) -> T {
    DOCUMENTS.with_borrow_mut(|docs| f(&mut docs[doc]))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_document() -> usize {
    DOCUMENTS.with_borrow_mut(|docs| {
        docs.push(Layer::default());
        docs.len() - 1
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_visible(doc: usize, id: u32) -> bool {
    layer(doc, |d| d.list(NONE).any(|v| v == id))
}
/// Zero begins a show. A nested hide must still unwind but dispatches no events.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_start(doc: usize, id: u32) -> bool {
    layer(doc, |d| d.start(id))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_end(doc: usize, opening: bool) {
    layer(doc, |d| {
        if opening {
            d.showing = false;
        } else {
            d.hiding.pop();
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_layer(doc: usize, op: u32, id: u32, mode: u32, ancestor: u32) {
    layer(doc, |d| d.update(op, id, mode, ancestor));
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_stack(doc: usize, mode: u32, until: u32) -> usize {
    SNAPSHOT.with_borrow_mut(|s| {
        *s = layer(doc, |d| d.snapshot(mode, until));
        s.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_ids() -> usize {
    SNAPSHOT.with_borrow(|s| s.as_ptr() as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_effective(doc: usize, mode: u32, ancestor: u32) -> u32 {
    layer(doc, |d| {
        if mode == AUTO && d.list(HINT).any(|id| id == ancestor) {
            HINT
        } else {
            mode
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_hide_stacks(doc: usize, id: u32) -> u32 {
    layer(doc, |d| {
        if id == d.hint_parent {
            AUTO | HINT
        } else if d.list(AUTO).any(|p| p == id) {
            AUTO
        } else if d.list(HINT).any(|p| p == id) {
            HINT
        } else {
            NONE
        }
    })
}

/// Ordinary selectors walk from the subject toward the left. A relative
/// selector in :has() starts at the anchor and walks the other way. It may
/// start at a shadow host, but an ancestor walk must never climb past it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_axis(relative: bool, host: bool) -> u32 {
    if host && !relative {
        return NONE;
    }
    keyword(|relation| match (relation, relative) {
        ("||", _) => NONE,
        ("+", true) => NEXT,
        ("+", false) => PREVIOUS,
        ("~", true) => AFTER,
        ("~", false) => BEFORE,
        (">", true) => CHILDREN,
        (">", false) => PARENT,
        (_, true) => DESCENDANTS,
        (_, false) => ANCESTORS,
    })
}

/// Parsed CSS remains in jsdom. Only the popover-specific selector
/// operations run here, ordinary selectors use the original matcher.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_nth(a: f64, b: f64, index: f64) -> bool {
    if a == 0.0 {
        index == b
    } else {
        (index - b) / a >= 0.0 && (index - b) % a == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_names_match_the_public_reflection_and_exception_order() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        assert_eq!(MODES[codes["NONE"] as usize], None);
        for (raw, mode, action) in [
            ("", "auto", "toggle"),
            ("HiNt", "hint", "toggle"),
            ("SHOW", "manual", "show"),
            ("hide", "manual", "hide"),
        ] {
            utf16::write(raw);
            assert_eq!(MODES[dui_popover_mode() as usize], Some(mode));
            assert_eq!(ACTIONS[dui_popover_action() as usize], action);
        }
        assert_eq!(exception(MISSING), "NotSupportedError");
        for code in DISCONNECTED..=FULLSCREEN {
            assert_eq!(exception(code), "InvalidStateError");
        }
        assert!(ERRORS[..MISSING as usize].iter().all(|s| s.is_empty()));
        assert!(
            ERRORS[MISSING as usize..=FULLSCREEN as usize]
                .iter()
                .all(|s| !s.is_empty())
        );
    }
    #[test]
    fn traversal_respects_direction_and_shadow_scope() {
        for (token, forward, backward) in [
            (">", CHILDREN, PARENT),
            (" ", DESCENDANTS, ANCESTORS),
            ("+", NEXT, PREVIOUS),
            ("~", AFTER, BEFORE),
            ("||", NONE, NONE),
        ] {
            utf16::write(token);
            assert_eq!(dui_popover_axis(true, true), forward);
            assert_eq!(dui_popover_axis(false, false), backward);
            assert_eq!(dui_popover_axis(false, true), NONE);
        }
    }
    #[test]
    fn validity_preserves_exception_order_and_detached_hide() {
        assert_eq!(
            dui_popover_valid(false, true, false, false, false, true, true),
            MISSING
        );
        assert_eq!(
            dui_popover_valid(true, true, false, false, false, true, true),
            SKIP
        );
        assert_eq!(
            dui_popover_valid(true, true, true, false, true, false, false),
            VALID
        );
        assert_eq!(
            dui_popover_valid(true, false, false, false, false, true, true),
            DISCONNECTED
        );
        assert_eq!(
            dui_popover_valid(true, false, false, true, false, true, true),
            ADOPTED
        );
        assert_eq!(
            dui_popover_valid(true, false, false, true, true, true, true),
            MODAL
        );
        assert_eq!(
            dui_popover_valid(true, false, false, true, true, false, true),
            FULLSCREEN
        );
    }
    #[test]
    fn reentrancy_across_beforetoggle_and_nested_hides() {
        let d = dui_popover_document();
        assert!(dui_popover_start(d, 0));
        assert!(!dui_popover_start(d, 0));
        assert!(dui_popover_start(d, 1));
        assert!(!dui_popover_start(d, 1));
        dui_popover_end(d, true);
        dui_popover_end(d, false);
        assert!(!dui_popover_start(d, 0));
        dui_popover_end(d, false);
        assert!(dui_popover_start(d, 0));
    }
    #[test]
    fn auto_under_a_hint_and_deferred_removal_preserve_the_ancestor() {
        let doc = dui_popover_document();
        for (id, mode, parent) in [(1, AUTO, 0), (2, MANUAL, 0), (3, HINT, 1), (4, HINT, 3)] {
            dui_popover_layer(doc, ADD, id, mode, parent);
        }
        assert!(dui_popover_visible(doc, 2));
        assert_eq!(dui_popover_effective(doc, AUTO, 3), HINT);
        assert_eq!(dui_popover_hide_stacks(doc, 1), HINT | AUTO);
        assert_eq!(layer(doc, |d| d.snapshot(HINT, 3)), vec![4]);
        assert_eq!(layer(doc, |d| d.snapshot(NONE, 0)), vec![1, 3, 4]);
        dui_popover_layer(doc, DEFER, 4, 0, 0);
        assert!(!dui_popover_visible(doc, 4));
        dui_popover_layer(doc, ADD, 4, HINT, 3);
        dui_popover_layer(doc, FLUSH, 0, 0, 0);
        assert_eq!(layer(doc, |d| d.snapshot(HINT, 0)), vec![4, 3]);
        dui_popover_layer(doc, REMOVE, 4, 0, 0);
        dui_popover_layer(doc, REMOVE, 3, 0, 0);
        assert_eq!(dui_popover_hide_stacks(doc, 1), AUTO);
    }
    #[test]
    fn coalescing_keeps_first_old_state() {
        for opening in [true, false] {
            let first = dui_popover_toggle(0, opening);
            assert_eq!(first & OPEN, u32::from(!opening));
            let next = dui_popover_toggle(first, !opening);
            assert_eq!(next & OPEN, first & OPEN);
            assert_eq!(next >> 2, u32::from(!opening));
            let (old, new) = if opening {
                ("closed", "open")
            } else {
                ("open", "closed")
            };
            assert_eq!(toggle_states(first), (old, new));
            assert_eq!(toggle_states(next), (old, old));
        }
    }
    #[test]
    fn focus_controls_and_nth_matching() {
        utf16::write("input");
        assert!(!dui_popover_candidate(true, false, true, true));
        assert!(dui_popover_candidate(false, false, false, false));
        assert_eq!(dui_popover_focus(true, true), DIALOG);
        assert_eq!(dui_popover_focus(false, false), DESCENDANT);
        assert!(dui_popover_nth(-2., 5., 3.));
        assert!(!dui_popover_nth(-2., 5., 7.));
        assert!(dui_popover_nth(0., 2., 2.));
    }
}

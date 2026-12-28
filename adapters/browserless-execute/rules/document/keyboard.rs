//! Decide each default after the live dispatch has completed. The realm
//! reports cancellation, focus, control membership and form ownership.
use super::{
    KEY_ACTIVATE, KEY_ARM, KEY_BUTTON, KEY_CANCELLED, KEY_DOWN, KEY_IMPLICIT, KEY_NONE, KEY_OTHER,
    KEY_PRESS, KEY_PRESSED, KEY_TEXT, KEY_TOGGLE, KEY_TRAVERSE, KEY_UNSUPPORTED, KEY_UP,
    REPLAY_KEY, REPLAY_NOT_FOCUSED, TAB_LIMIT,
};
use std::{cell::RefCell, collections::BTreeMap};

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_keyboard_target(focused: bool) -> u32 {
    if focused {
        REPLAY_KEY
    } else {
        REPLAY_NOT_FOCUSED
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_key_code() -> u32 {
    super::super::utf16::read(|units| match String::from_utf16(units).as_deref() {
        Ok("Tab") => 9,
        Ok("Enter") => 13,
        Ok("Space") => 32,
        Ok(key) if matches!(key.as_bytes(), [b'a'..=b'z']) => {
            u32::from(key.as_bytes()[0].to_ascii_uppercase())
        }
        _ => 0,
    })
}

/// A changed focus can still receive keyup but must not activate the old button.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_key_default(
    phase: u32,
    code: u32,
    cancelled: bool,
    focused: bool,
    control: u32,
) -> u32 {
    if cancelled {
        return KEY_CANCELLED;
    }
    if !focused {
        return KEY_NONE;
    }
    match (phase, code, control) {
        (KEY_DOWN, 9, _) => KEY_TRAVERSE,
        (KEY_DOWN, 13 | 32, _) => KEY_PRESS,
        (KEY_PRESSED, 13, KEY_BUTTON) | (KEY_UP, 32, KEY_BUTTON | KEY_TOGGLE) => KEY_ACTIVATE,
        (KEY_PRESSED, 13, KEY_TEXT) => KEY_IMPLICIT,
        (KEY_PRESSED, 32, KEY_BUTTON | KEY_TOGGLE) => KEY_ARM,
        (KEY_PRESSED, 13, KEY_TOGGLE) => KEY_NONE,
        _ => KEY_UNSUPPORTED,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_key_control() -> u32 {
    super::super::utf16::read(|units| match String::from_utf16(units).as_deref() {
        Ok("button" | "submit" | "reset") => KEY_BUTTON,
        Ok("checkbox" | "radio") => KEY_TOGGLE,
        Ok(
            "text" | "search" | "tel" | "url" | "email" | "password" | "date" | "month" | "week"
            | "time" | "datetime-local" | "number",
        ) => KEY_TEXT,
        _ => KEY_OTHER,
    })
}

/// A disabled first submitter cannot be skipped in favour of a later one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_implicit(
    has_button: bool,
    image: bool,
    disabled: bool,
    fields: usize,
) -> u32 {
    if disabled {
        KEY_NONE
    } else if image {
        KEY_UNSUPPORTED
    } else if has_button {
        KEY_ACTIVATE
    } else if fields <= 1 {
        KEY_IMPLICIT
    } else {
        KEY_NONE
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    position: usize,
    index: i32,
    group: usize,
    checked: bool,
}
impl Candidate {
    fn order(self) -> (bool, i32, usize) {
        (self.index <= 0, self.index.max(0), self.position)
    }
}

thread_local! {
    static TABS:RefCell<Vec<Candidate>>=const{RefCell::new(Vec::new())};
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_tab_begin() {
    TABS.with_borrow_mut(Vec::clear);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_tab_add(index: i32, group: usize, checked: bool) {
    TABS.with_borrow_mut(|items| {
        let position = items.len();
        if position < TAB_LIMIT as usize {
            items.push(Candidate {
                index,
                group,
                checked,
                position,
            });
        }
    });
}

fn next(items: &[Candidate], position: usize, reverse: bool) -> Option<usize> {
    let current = *items.get(position)?;
    let mut groups = BTreeMap::new();
    for c in items.iter().filter(|c| c.index >= 0 && c.group != 0) {
        let selected = groups.entry(c.group).or_insert(*c);
        if c.checked || !selected.checked && (c.order() < selected.order()) != reverse {
            *selected = *c;
        }
    }
    let mut best: Option<Candidate> = None;
    for c in items {
        if c.index < 0
            || c.position == position
            || (c.order() < current.order()) != reverse
            || (c.group != 0
                && (c.group == current.group || groups[&c.group].position != c.position))
        {
            continue;
        }
        if best.is_none_or(|prior| (c.order() < prior.order()) != reverse) {
            best = Some(*c);
        }
    }
    best.map(|c| c.position)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_tab_target(position: usize, reverse: bool) -> usize {
    // One-based. A zero result leaves traversal outside this document unverified.
    TABS.with_borrow(|items| next(items, position, reverse).map_or(0, |index| index + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activate_in_the_correct_phase_and_only_after_uncancelled_dispatch() {
        let decide = dui_replay_key_default;
        assert_eq!(decide(KEY_DOWN, 9, false, true, KEY_TEXT), KEY_TRAVERSE);
        assert_eq!(decide(KEY_DOWN, 32, true, true, KEY_BUTTON), KEY_CANCELLED);
        assert_eq!(
            decide(KEY_PRESSED, 13, false, true, KEY_BUTTON),
            KEY_ACTIVATE
        );
        assert_eq!(decide(KEY_PRESSED, 13, false, true, KEY_TEXT), KEY_IMPLICIT);
        assert_eq!(decide(KEY_PRESSED, 32, false, true, KEY_TOGGLE), KEY_ARM);
        assert_eq!(decide(KEY_UP, 32, false, true, KEY_BUTTON), KEY_ACTIVATE);
        assert_eq!(decide(KEY_UP, 32, false, false, KEY_BUTTON), KEY_NONE);
        assert_eq!(decide(KEY_DOWN, 75, false, true, KEY_TEXT), KEY_UNSUPPORTED);
        assert_eq!(dui_replay_implicit(true, false, true, 1), KEY_NONE);
        assert_eq!(dui_replay_implicit(false, false, false, 2), KEY_NONE);
        assert_eq!(dui_replay_implicit(false, false, false, 1), KEY_IMPLICIT);
        assert_eq!(dui_replay_implicit(true, true, false, 1), KEY_UNSUPPORTED);
    }
    #[test]
    fn positive_indices_precede_document_order_and_a_radio_group_has_one_stop() {
        dui_replay_tab_begin();
        for (index, group, checked) in [
            (0, 0, false),
            (2, 0, false),
            (-1, 0, false),
            (1, 0, false),
            (0, 1, false),
            (0, 1, true),
            (0, 0, false),
        ] {
            dui_replay_tab_add(index, group, checked);
        }
        let tab = dui_replay_tab_target;
        assert_eq!(tab(3, false), 2);
        assert_eq!(tab(1, false), 1);
        assert_eq!(tab(0, false), 6);
        assert_eq!(tab(6, true), 6);
        assert_eq!(tab(5, true), 1);
        assert_eq!(tab(6, false), 0);
        assert_eq!(tab(3, true), 0);
    }
}

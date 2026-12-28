//! Order the eligible controls of one live document. A form or name
//! token represents equality in the current scan and has no stable meaning.
use super::{TAB_ACTIVE, TAB_EXCLUDE, TAB_LIMIT, TAB_STYLE};
use std::{cell::RefCell, collections::BTreeMap};

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_tab_check(
    active: bool,
    index: i32,
    disabled: bool,
    hidden: bool,
) -> u32 {
    if active {
        // Keep the starting position even for a programmatically focused node.
        TAB_ACTIVE
    } else if index < 0
        || disabled
        || hidden
        || super::super::utf16::read(|name| name.iter().copied().eq("hidden".encode_utf16()))
    {
        TAB_EXCLUDE
    } else {
        TAB_STYLE
    }
}

fn radio_group(owner: usize, name: usize) -> Option<(usize, usize)> {
    (name != 0 && super::super::utf16::read(|kind| kind.iter().copied().eq("radio".encode_utf16())))
        .then_some((owner, name))
}

#[derive(Clone, Copy)]
struct Candidate {
    position: usize,
    index: i32,
    group: Option<(usize, usize)>,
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
pub extern "C" fn dui_replay_tab_add(index: i32, owner: usize, name: usize, checked: bool) -> bool {
    let group = radio_group(owner, name);
    TABS.with_borrow_mut(|items| {
        let position = items.len();
        if position < TAB_LIMIT as usize {
            items.push(Candidate {
                index,
                group,
                checked,
                position,
            });
            true
        } else {
            false
        }
    })
}

fn next(items: &[Candidate], position: usize, reverse: bool) -> Option<usize> {
    let current = *items.get(position)?;
    let mut groups = BTreeMap::new();
    for c in items.iter().filter(|c| c.index >= 0) {
        let Some(group) = c.group else {
            continue;
        };
        let selected = groups.entry(group).or_insert(*c);
        if c.checked || !selected.checked && (c.order() < selected.order()) != reverse {
            *selected = *c;
        }
    }
    let mut best: Option<Candidate> = None;
    for c in items {
        if c.index < 0
            || c.position == position
            || (c.order() < current.order()) != reverse
            || c.group.is_some_and(|group| {
                Some(group) == current.group || groups[&group].position != c.position
            })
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
    use super::super::super::utf16;
    use super::*;

    #[test]
    fn the_start_is_preserved_and_only_eligible_candidates_need_styles() {
        utf16::write("hidden");
        assert_eq!(dui_replay_tab_check(false, 0, false, false), TAB_EXCLUDE);
        assert_eq!(dui_replay_tab_check(true, -1, true, true), TAB_ACTIVE);
        utf16::write("text");
        assert_eq!(dui_replay_tab_check(false, 0, true, false), TAB_EXCLUDE);
        assert_eq!(dui_replay_tab_check(false, 0, false, true), TAB_EXCLUDE);
        assert_eq!(dui_replay_tab_check(false, -1, false, false), TAB_EXCLUDE);
        assert_eq!(dui_replay_tab_check(false, 0, false, false), TAB_STYLE);
    }

    #[test]
    fn radio_names_do_not_cross_form_owners_or_group_unrelated_fields() {
        dui_replay_tab_begin();
        utf16::write("radio");
        for (form, name, checked) in [
            (0, 0, false),
            (1, 1, false),
            (1, 1, true),
            (2, 1, false),
            (2, 0, false),
        ] {
            assert!(dui_replay_tab_add(0, form, name, checked));
        }
        utf16::write("text");
        assert!(dui_replay_tab_add(0, 2, 1, false));
        let tab = dui_replay_tab_target;
        assert_eq!(tab(0, false), 3);
        assert_eq!(tab(2, false), 4);
        assert_eq!(tab(3, false), 5);
        assert_eq!(tab(4, false), 6);
        for _ in 6..TAB_LIMIT {
            assert!(dui_replay_tab_add(0, 0, 0, false));
        }
        assert!(!dui_replay_tab_add(0, 0, 0, false));
    }
    #[test]
    fn positive_indices_precede_document_order_and_a_radio_group_has_one_stop() {
        dui_replay_tab_begin();
        utf16::write("radio");
        for (index, group, checked) in [
            (0, 0, false),
            (2, 0, false),
            (-1, 0, false),
            (1, 0, false),
            (0, 1, false),
            (0, 1, true),
            (0, 0, false),
        ] {
            assert!(dui_replay_tab_add(index, 1, group, checked));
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

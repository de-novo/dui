//! What one walk over the live trees may visit, name and offer. The host
//! walks and keeps the nodes. Only short ids and counts enter this state.
use super::super::utf16;
use super::{
    CONTROL_LIMIT, OMIT_ADDRESS, OMIT_CLOSED_SHADOW, OMIT_COLLISION, OMIT_FRAME, OMIT_HIDDEN,
    OMIT_INERT, OMIT_LIMIT, OMIT_UNASSIGNED, OMIT_UNSUPPORTED, TARGET_DEPTH, TARGET_ID_UNITS,
    TARGET_LIMIT, targets::dui_replay_identifier,
};
use std::{cell::RefCell, collections::BTreeMap};

pub const OMISSIONS: &[(u32, &str)] = &[
    (OMIT_LIMIT, "limit"),
    (OMIT_INERT, "inert"),
    (OMIT_HIDDEN, "hidden"),
    (OMIT_UNASSIGNED, "unassigned"),
    (OMIT_CLOSED_SHADOW, "closed-shadow"),
    (OMIT_FRAME, "inaccessible-frame"),
    (OMIT_ADDRESS, "address"),
    (OMIT_COLLISION, "collision"),
    (OMIT_UNSUPPORTED, "unsupported"),
];

/// The ids of one tree, and whether more than one node has each. An id that is
/// too long for a target is never addressed, so it is not kept.
#[derive(Default)]
struct Ids(BTreeMap<Vec<u16>, bool>);
impl Ids {
    fn note(&mut self, id: &[u16]) {
        if !id.is_empty() && id.len() <= TARGET_ID_UNITS as usize {
            self.0
                .entry(id.to_vec())
                .and_modify(|repeated| *repeated = true)
                .or_insert(false);
        }
    }
    fn repeats(&self, id: &[u16]) -> bool {
        self.0.get(id).copied().unwrap_or(false)
    }
}

#[derive(Default)]
struct Survey {
    remaining: u32,
    ids: Ids,
    /// In the order in which each reason came up first.
    omitted: Vec<(u32, u32)>,
}
impl Survey {
    fn omit(&mut self, reason: u32) {
        match self.omitted.iter_mut().find(|(known, _)| *known == reason) {
            Some((_, count)) => *count += 1,
            None => self.omitted.push((reason, 1)),
        }
    }
}

/// The options that one selection may show.
#[derive(Default)]
struct Choice {
    surveyed: bool,
    left: u32,
    omitted: u32,
}

thread_local! {
    static SURVEY: RefCell<Survey> = RefCell::new(Survey::default());
    static TREE: RefCell<Ids> = RefCell::new(Ids::default());
    static CHOICE: RefCell<Choice> = RefCell::new(Choice::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_begin() {
    SURVEY.with_borrow_mut(|survey| {
        *survey = Survey {
            remaining: TARGET_LIMIT,
            ..Survey::default()
        };
    });
}

/// Whether to walk the children of a node this deep.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_enters(depth: usize, children: bool) -> bool {
    let enters = depth < TARGET_DEPTH as usize;
    if !enters && children {
        dui_survey_omit(OMIT_LIMIT);
    }
    enters
}

/// Whether the walk may take in one more element.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_takes() -> bool {
    SURVEY.with_borrow_mut(|survey| {
        let takes = survey.remaining > 0;
        if takes {
            survey.remaining -= 1;
        } else {
            survey.omit(OMIT_LIMIT);
        }
        takes
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_omit(reason: u32) {
    SURVEY.with_borrow_mut(|survey| survey.omit(reason));
}

/// Notes the id of an element of the main document.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_id() {
    SURVEY.with_borrow_mut(|survey| utf16::read(|id| survey.ids.note(id)));
}

/// Whether the id alone names the element. Otherwise its place does.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_literal() -> bool {
    dui_replay_identifier()
        && SURVEY.with_borrow(|survey| utf16::read(|id| !survey.ids.repeats(id)))
}

/// Whether the address of a place can name it. An element of the main
/// document may have an id that reads the same.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_scoped() -> bool {
    SURVEY.with_borrow_mut(|survey| {
        let reason = utf16::read(|address| {
            if address.is_empty() {
                Some(OMIT_ADDRESS)
            } else if survey.ids.0.contains_key(address) {
                Some(OMIT_COLLISION)
            } else {
                None
            }
        });
        if let Some(reason) = reason {
            survey.omit(reason);
        }
        reason.is_none()
    })
}

/// Whether to list a control after `count` others.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_lists(supported: bool, count: usize) -> bool {
    let reason = if !supported {
        OMIT_UNSUPPORTED
    } else if count >= CONTROL_LIMIT as usize {
        OMIT_LIMIT
    } else {
        return true;
    };
    dui_survey_omit(reason);
    false
}

/// The reason at this position, or zero after the last one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_reason(index: usize) -> u32 {
    SURVEY.with_borrow(|survey| survey.omitted.get(index).map_or(0, |(reason, _)| *reason))
}

/// How many elements one reason left out. Zero stands for every reason.
#[unsafe(no_mangle)]
pub extern "C" fn dui_survey_omitted(reason: u32) -> u32 {
    SURVEY.with_borrow(|survey| {
        survey
            .omitted
            .iter()
            .filter(|(known, _)| reason == 0 || *known == reason)
            .map(|(_, count)| count)
            .sum()
    })
}

/// Why nothing at or below this ancestor takes input, or zero.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_hidden(
    depth: u32,
    inert: bool,
    hidden: bool,
    unassigned: bool,
) -> u32 {
    if depth >= TARGET_DEPTH {
        OMIT_LIMIT
    } else if inert {
        OMIT_INERT
    } else if hidden {
        OMIT_HIDDEN
    } else {
        u32::from(unassigned) * OMIT_UNASSIGNED
    }
}

/// Whether the page itself could read a frame at this address.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_frame(blank: bool, opaque: bool, same_origin: bool) -> bool {
    blank || !opaque && same_origin
}

/// Starts to collect the ids of another tree than the surveyed one.
#[unsafe(no_mangle)]
pub extern "C" fn dui_tree_begin() {
    TREE.with_borrow_mut(|ids| ids.0.clear());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_tree_id() {
    TREE.with_borrow_mut(|ids| utf16::read(|id| ids.note(id)));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_choice_begin(surveyed: bool, limit: u32) {
    CHOICE.with_borrow_mut(|choice| {
        *choice = Choice {
            surveyed,
            left: limit,
            omitted: 0,
        };
    });
}

/// Whether to show an option with this id.
#[unsafe(no_mangle)]
pub extern "C" fn dui_choice_shows(hidden: bool) -> bool {
    CHOICE.with_borrow_mut(|choice| {
        let named = if choice.surveyed {
            dui_survey_literal()
        } else {
            dui_replay_identifier() && TREE.with_borrow(|ids| utf16::read(|id| !ids.repeats(id)))
        };
        let shows = choice.left > 0 && named && !hidden;
        if shows {
            choice.left -= 1;
        } else {
            choice.omitted += 1;
        }
        shows
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_choice_omitted() -> u32 {
    CHOICE.with_borrow(|choice| choice.omitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(text: &str, rule: extern "C" fn() -> bool) -> bool {
        utf16::write(text);
        rule()
    }
    fn note(id: &str, rule: extern "C" fn()) {
        utf16::write(id);
        rule();
    }

    #[test]
    fn a_target_is_named_by_a_single_id_or_by_its_place() {
        dui_survey_begin();
        for id in ["save", "row", "row", "", "@1.2~1", "a b"] {
            note(id, dui_survey_id);
        }
        assert!(with("save", dui_survey_literal));
        for id in ["row", "", "a b"] {
            assert!(!with(id, dui_survey_literal), "{id}");
        }
        assert!(with("@1.3~1", dui_survey_scoped));
        assert!(!with("@1.2~1", dui_survey_scoped));
        assert!(!with("", dui_survey_scoped));
        assert_eq!(
            [
                dui_survey_reason(0),
                dui_survey_reason(1),
                dui_survey_reason(2)
            ],
            [OMIT_COLLISION, OMIT_ADDRESS, 0]
        );
        dui_survey_begin();
        assert!(with("row", dui_survey_literal));
        assert_eq!(dui_survey_omitted(0), 0);
    }

    #[test]
    fn a_walk_ends_at_its_depth_and_its_number_of_elements() {
        dui_survey_begin();
        assert!(dui_survey_enters(TARGET_DEPTH as usize - 1, true));
        assert!(!dui_survey_enters(TARGET_DEPTH as usize, false));
        assert_eq!(dui_survey_omitted(OMIT_LIMIT), 0);
        assert!(!dui_survey_enters(TARGET_DEPTH as usize, true));
        for _ in 0..TARGET_LIMIT {
            assert!(dui_survey_takes());
        }
        assert!(!dui_survey_takes());
        assert!(!dui_survey_lists(false, CONTROL_LIMIT as usize));
        assert!(!dui_survey_lists(true, CONTROL_LIMIT as usize));
        assert!(dui_survey_lists(true, CONTROL_LIMIT as usize - 1));
        assert_eq!(dui_survey_omitted(OMIT_LIMIT), 3);
        assert_eq!(dui_survey_omitted(0), 4);
    }

    #[test]
    fn a_choice_counts_the_options_it_leaves_out() {
        dui_survey_begin();
        note("b", dui_survey_id);
        note("b", dui_survey_id);
        dui_tree_begin();
        note("a", dui_tree_id);
        note("a", dui_tree_id);
        let shows = |id: &str, hidden| {
            utf16::write(id);
            dui_choice_shows(hidden)
        };
        dui_choice_begin(true, 1);
        assert_eq!(
            [
                shows("b", false),
                shows("a", true),
                shows("a", false),
                shows("c", false)
            ],
            [false, false, true, false]
        );
        assert_eq!(dui_choice_omitted(), 3);
        dui_choice_begin(false, 2);
        assert!(shows("b", false) && !shows("a", false) && !shows("", false));
        assert_eq!(dui_choice_omitted(), 2);
    }

    #[test]
    fn the_first_reason_that_applies_hides_a_target() {
        assert_eq!(
            dui_target_hidden(TARGET_DEPTH, true, true, true),
            OMIT_LIMIT
        );
        assert_eq!(dui_target_hidden(0, true, true, true), OMIT_INERT);
        assert_eq!(dui_target_hidden(0, false, true, true), OMIT_HIDDEN);
        assert_eq!(dui_target_hidden(0, false, false, true), OMIT_UNASSIGNED);
        assert_eq!(dui_target_hidden(0, false, false, false), 0);
        assert!(dui_target_frame(true, true, false));
        assert!(dui_target_frame(false, false, true));
        assert!(!dui_target_frame(false, true, true));
        for reason in OMIT_LIMIT..=OMIT_UNSUPPORTED {
            assert!(OMISSIONS.iter().any(|(code, _)| *code == reason));
        }
    }
}

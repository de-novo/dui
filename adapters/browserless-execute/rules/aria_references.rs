//! ARIAMixin on Element and ElementInternals. The binding supplies only facts
//! about live objects. Each call carries its own continuation, so an iterator
//! or a custom element callback can reenter any accessor.
//! https://w3c.github.io/aria/#ARIAMixin
//! https://html.spec.whatwg.org/multipage/common-dom-interfaces.html#reflect
//! https://webidl.spec.whatwg.org/#create-sequence-from-iterable

use super::protocol::protocol;

protocol! {
    SINGLE = 1, LIST = 2,
    GET = 3, SET = 4, READ_ONE = 5, READ_LIST = 6,
    INPUT_ONE = 7, INPUT_LIST = 8, ITERATOR_METHOD = 9, OPEN = 10,
    NEXT_METHOD = 11, NEXT = 12, DONE = 13, ITEM = 14, STAGE = 15,
    STAGE_ONE = 16, TYPE_ERROR = 17,
    CLEAR = 18, REMOVE = 19, SET_EMPTY = 20, INSTALL = 21,
    CHANGE = 22, EXPLICIT = 23, LITERAL = 24, TOKENS = 25, MISSING = 26,
    ANCESTOR = 27, PARENT = 28, HOST = 29, STOP = 30, VISIBLE = 31,
    TOKEN = 32, START = 33, END = 34, INDEX = 35, MATCH = 36,
    TAKE = 37, SKIP = 38, RESULT = 39, RETURN_ONE = 40,
    COMPARE = 41, CACHE = 42, REUSE = 43, FREEZE = 44, INVALID = 45,
    UNDEFINED = 0, NULL = 1, OBJECT = 2, CALLABLE = 3, ELEMENT = 4, OTHER = 5,
    EOF = 65536,
}

// All eight declarations are nullable, reflected and [CEReactions]. The
// generator exports the same names and cardinalities to both prototypes.
pub const MEMBERS: &[(&str, &str, u32)] = &[
    (
        "ariaActiveDescendantElement",
        "aria-activedescendant",
        SINGLE,
    ),
    ("ariaControlsElements", "aria-controls", LIST),
    ("ariaDescribedByElements", "aria-describedby", LIST),
    ("ariaDetailsElements", "aria-details", LIST),
    ("ariaErrorMessageElements", "aria-errormessage", LIST),
    ("ariaFlowToElements", "aria-flowto", LIST),
    ("ariaLabelledByElements", "aria-labelledby", LIST),
    ("ariaOwnsElements", "aria-owns", LIST),
];

// No setter effect until the entire Web IDL conversion has succeeded.
// IteratorStepValue tests done before reading value. An abrupt completion
// propagates directly, without reading another property (including return).
fn convert(operation: u32, fact: u32) -> u32 {
    match (operation, fact) {
        (INPUT_ONE | INPUT_LIST, NULL | UNDEFINED) => CLEAR,
        (INPUT_ONE, ELEMENT) => STAGE_ONE,
        (INPUT_LIST, OBJECT | CALLABLE | ELEMENT) => ITERATOR_METHOD,
        (ITERATOR_METHOD, CALLABLE) => OPEN,
        (OPEN, OBJECT | CALLABLE | ELEMENT) => NEXT_METHOD,
        (NEXT_METHOD, CALLABLE) | (STAGE, 0) => NEXT,
        (NEXT, OBJECT | CALLABLE | ELEMENT) => DONE,
        (DONE, 0) => ITEM,
        (ITEM, ELEMENT) => STAGE,
        (DONE, 1) | (STAGE_ONE, 0) => SET_EMPTY,
        _ => TYPE_ERROR,
    }
}

// The DOM supplies an inclusive preorder for the ordinary root. Keep the
// first element with each nonempty ID, then visit references in token order.
// Code units keep lone surrogates intact and impose no text-buffer limit.
fn lookup(operation: u32, a: u32, b: u32) -> u32 {
    match (operation, a, b) {
        (INDEX, 1.., 0) | (MATCH, 1, 0) => TAKE,
        (INDEX, _, 0 | 1) | (MATCH, 0, 0) => SKIP,
        (TOKEN, 9 | 10 | 12 | 13 | 32 | EOF, 1) => END,
        (TOKEN, 9 | 10 | 12 | 13 | 32 | EOF, 0) => SKIP,
        (TOKEN, 0..=65535, 0) => START,
        (TOKEN, 0..=65535, 1) => SKIP,
        _ => INVALID,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_aria(operation: u32, a: u32, b: u32) -> u32 {
    match (operation, a, b) {
        // Check the branded receiver before touching the argument.
        (GET | SET, 0, _) => TYPE_ERROR,
        (GET, 1, SINGLE) => READ_ONE,
        (GET, 1, LIST) => READ_LIST,
        (SET, 1, SINGLE) => INPUT_ONE,
        (SET, 1, LIST) => INPUT_LIST,
        (INPUT_ONE..=STAGE_ONE, _, 0) => convert(operation, a),

        // A null-namespace change to this slot, even a same-value change,
        // clears the explicit association. Installing it *after* the empty
        // write lets the queued reaction observe the new value.
        (CHANGE, 1, 1) => CLEAR,
        (CHANGE, 0 | 1, 0 | 1) => SKIP,
        (CLEAR, 0, 0) => REMOVE,
        (SET_EMPTY, 0, 0) => INSTALL,

        // Explicit references take precedence, including an empty list.
        (READ_ONE | READ_LIST, 1, 0 | 1) => EXPLICIT,
        (READ_ONE | READ_LIST, 0, 0) => MISSING,
        (READ_ONE, 0, 1) => LITERAL,
        (READ_LIST, 0, 1) => TOKENS,
        (TOKEN | INDEX | MATCH, _, _) => lookup(operation, a, b),

        // Only the receiver's strict ancestor walk may cross a shadow host.
        // A target is a descendant of such an ancestor iff its ordinary root
        // lies on that walk and the target is not itself that root.
        (ANCESTOR, 1, 0) => PARENT,
        (ANCESTOR, 0, 1) => HOST,
        (ANCESTOR, 0, 0) => STOP,
        (VISIBLE, 0, 1) => TAKE,
        (VISIBLE, 0 | 1, 0 | 1) => SKIP,

        // Only the last observed sequence matters. A missing value evicts
        // the previous array. The first empty result still needs an object.
        (RESULT, SINGLE, 0 | 1) => RETURN_ONE,
        (RESULT, LIST, 0) => MISSING,
        (RESULT, LIST, 1) => COMPARE,
        (COMPARE, 1, 1) => 1,
        (COMPARE, 0 | 1, 0 | 1) => 0,
        (CACHE, 1, 1) => REUSE,
        (CACHE, 0 | 1, 0 | 1) => FREEZE,
        _ => INVALID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn generated_members_select_a_branded_operation_before_conversion() {
        let mut names = BTreeSet::new();
        let mut keys = BTreeSet::new();
        assert_eq!(MEMBERS.len(), 8);
        assert_eq!(
            CODES
                .iter()
                .map(|entry| entry.0)
                .collect::<BTreeSet<_>>()
                .len(),
            CODES.len()
        );
        for &(name, key, kind) in MEMBERS {
            assert!(names.insert(name) && keys.insert(key));
            assert_eq!(dui_aria(GET, 0, kind), TYPE_ERROR);
            assert_eq!(dui_aria(SET, 0, kind), TYPE_ERROR);
            let single = key == "aria-activedescendant";
            assert_eq!(
                dui_aria(GET, 1, kind),
                if single { READ_ONE } else { READ_LIST }
            );
            let input = dui_aria(SET, 1, kind);
            assert_eq!(input, if single { INPUT_ONE } else { INPUT_LIST });
            for empty in [NULL, UNDEFINED] {
                assert_eq!(dui_aria(input, empty, 0), CLEAR);
            }
        }
    }

    #[test]
    fn iterator_steps_validate_each_item_before_requesting_another() {
        let mut action = INPUT_LIST;
        for (fact, next) in [
            (ELEMENT, ITERATOR_METHOD), // An Element can itself be iterable.
            (CALLABLE, OPEN),
            (OBJECT, NEXT_METHOD),
            (CALLABLE, NEXT),
            (CALLABLE, DONE),
            (0, ITEM),
            (ELEMENT, STAGE),
            (0, NEXT),
            (OBJECT, DONE),
            (1, SET_EMPTY),
            (0, INSTALL),
        ] {
            action = dui_aria(action, fact, 0);
            assert_eq!(action, next);
        }
        for non_element in [UNDEFINED, NULL, OBJECT, CALLABLE, OTHER] {
            assert_eq!(dui_aria(ITEM, non_element, 0), TYPE_ERROR);
        }
        for operation in [
            INPUT_LIST,
            INPUT_ONE,
            ITERATOR_METHOD,
            OPEN,
            NEXT_METHOD,
            NEXT,
        ] {
            assert_eq!(dui_aria(operation, OTHER, 0), TYPE_ERROR);
        }
        assert_eq!(dui_aria(INPUT_ONE, ELEMENT, 0), STAGE_ONE);
        assert_eq!(dui_aria(STAGE_ONE, 0, 0), SET_EMPTY);
        assert_eq!(dui_aria(CLEAR, 0, 0), REMOVE);
    }

    #[test]
    fn same_key_changes_invalidate_only_explicit_state() {
        assert_eq!(dui_aria(CHANGE, 1, 1), CLEAR);
        for (namespace, key) in [(0, 1), (1, 0), (0, 0)] {
            assert_eq!(dui_aria(CHANGE, namespace, key), SKIP);
        }
        for read in [READ_ONE, READ_LIST] {
            assert_eq!(dui_aria(read, 0, 0), MISSING);
            assert_eq!(dui_aria(read, 1, 1), EXPLICIT);
        }
        assert_eq!(dui_aria(READ_ONE, 0, 1), LITERAL);
        assert_eq!(dui_aria(READ_LIST, 0, 1), TOKENS);
        assert_eq!(dui_aria(RESULT, LIST, 0), MISSING);
        assert_eq!(dui_aria(CACHE, 0, 1), FREEZE);
        assert_eq!(dui_aria(CACHE, 1, 1), REUSE);
        let mut same = 1;
        for equal in [1, 0, 1] {
            same = dui_aria(COMPARE, same, equal);
        }
        assert_eq!(dui_aria(CACHE, 1, same), FREEZE);
    }

    #[test]
    fn token_boundaries_are_exactly_infra_ascii_whitespace() {
        for unit in 0..=EOF {
            let space = [9, 10, 12, 13, 32, EOF].contains(&unit);
            assert_eq!(dui_aria(TOKEN, unit, 0), if space { SKIP } else { START });
            assert_eq!(dui_aria(TOKEN, unit, 1), if space { END } else { SKIP });
        }
        assert_eq!(dui_aria(TOKEN, EOF + 1, 1), INVALID);
        assert_eq!(dui_aria(INDEX, 0, 0), SKIP);
        assert_eq!(dui_aria(INDEX, 5000, 0), TAKE);
        assert_eq!(dui_aria(INDEX, 5000, 1), SKIP);
    }

    #[test]
    fn explicit_scope_matches_the_strict_descendant_rule() {
        // A host edge connects a shadow root to its host and is not a DOM
        // parent edge. Compare the shortcut with the two nested walks in HTML.
        type Forest = [Option<(usize, bool)>; 6];
        fn check(tree: &mut Forest, next: usize) {
            if next < tree.len() {
                tree[next] = None;
                check(tree, next + 1);
                for parent in 0..next {
                    for host in [false, true] {
                        tree[next] = Some((parent, host));
                        check(tree, next + 1);
                    }
                }
                return;
            }
            for owner in 0..next {
                let mut ancestors = [false; 6];
                let mut cursor = owner;
                while let Some((up, host)) = tree[cursor] {
                    assert_eq!(
                        dui_aria(ANCESTOR, u32::from(!host), u32::from(host)),
                        if host { HOST } else { PARENT }
                    );
                    ancestors[up] = true;
                    cursor = up;
                }
                for candidate in 0..next {
                    let mut root = candidate;
                    let mut visible = false;
                    while let Some((up, false)) = tree[root] {
                        visible |= ancestors[up];
                        root = up;
                    }
                    assert_eq!(
                        dui_aria(
                            VISIBLE,
                            u32::from(root == candidate),
                            u32::from(ancestors[root])
                        ) == TAKE,
                        visible,
                        "{tree:?} owner {owner}, candidate {candidate}"
                    );
                }
            }
        }
        assert_eq!(dui_aria(ANCESTOR, 0, 0), STOP);
        check(&mut [None; 6], 0);
    }
}

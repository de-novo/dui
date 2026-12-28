//! XMLHttpRequest §4 and HTML §4.10.22.4, §4.10.22.11. The host keeps
//! the form, its constructing flag and its native entry list together. Only
//! primitive observations cross the boundary, even during nested dispatch.
//! https://xhr.spec.whatwg.org/#dom-formdata
//! https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#constructing-the-form-data-set

use super::protocol::protocol;

protocol! {
    ARGUMENTS = 0, EMPTY = 1, CHECK_FORM = 2, COLLECT = 3, FIRE = 4, COPY = 5,
    TYPE_ERROR = 6, NOT_FOUND = 7, INVALID_STATE = 8,
    EVENT = 9, STRING = 10, BUBBLES = 11, CANCELABLE = 12, COMPOSED = 13,
    FORM_DATA = 14, INITIALIZE = 15,
    HANDLER = 16, REGISTER = 17, REPLACE = 18, REMOVE = 19, IGNORE = 20,

    OMITTED = 1, NOT_FORM = 2, NOT_HTML = 4,
    SUBMITTER = 1, INPUT = 2, BUTTON = 4, COMMAND = 8, IN_SELECT = 16,
    OWNED = 32, CONSTRUCTING = 64,
    OBJECT = 1, REGISTERED = 2,
    READ_HANDLER = 21, ACCESS = 22,
    PENDING = 1, CONTEXT = 2,
}

// HTML §4.10.6. A missing or invalid button type means Auto. A truncated
// attribute cannot match a complete keyword. Only an input has image state.
fn submit_button(facts: u32, kind: Option<&[u8]>) -> bool {
    let is = |word: &[u8]| kind.is_some_and(|s| s.eq_ignore_ascii_case(word));
    match facts & (INPUT | BUTTON) {
        INPUT => is(b"submit") || is(b"image"),
        BUTTON => {
            is(b"submit") || (!is(b"button") && !is(b"reset") && facts & (COMMAND | IN_SELECT) == 0)
        }
        _ => false,
    }
}

fn check_form(facts: u32, kind: Option<&[u8]>) -> u32 {
    if facts & SUBMITTER != 0 {
        if !submit_button(facts, kind) {
            return TYPE_ERROR;
        }
        if facts & OWNED == 0 {
            return NOT_FOUND;
        }
    }
    if facts & CONSTRUCTING != 0 {
        INVALID_STATE
    } else {
        COLLECT
    }
}

pub fn step(operation: u32, fact: u32, text: Option<&[u8]>) -> u32 {
    match operation {
        // Convert both arguments even when the optional form is absent.
        // The host obtains newTarget.prototype before the constructor steps.
        ARGUMENTS if fact & (NOT_FORM | NOT_HTML) != 0 => TYPE_ERROR,
        ARGUMENTS if fact & OMITTED != 0 => EMPTY,
        ARGUMENTS => CHECK_FORM,
        CHECK_FORM => check_form(fact, text),
        COLLECT => FIRE,
        FIRE => COPY,

        // Web IDL checks arity before coercing the type. Read inherited
        // EventInit members in order, then the required FormData member.
        EVENT if fact >= 2 => STRING,
        STRING if fact == OBJECT => BUBBLES,
        BUBBLES => CANCELABLE,
        CANCELABLE => COMPOSED,
        COMPOSED => FORM_DATA,
        FORM_DATA if fact == OBJECT => INITIALIZE,

        // HTML, get the current value of the event handler. An uncompiled
        // attribute stays pending in a document without a browsing context.
        READ_HANDLER if fact == PENDING => IGNORE,
        READ_HANDLER => ACCESS,

        // EventHandler is [LegacyTreatNonObjectAsNull]. Replacement keeps
        // the slot, while deactivation removes it from the listener list.
        HANDLER => match fact {
            0 => IGNORE,
            OBJECT => REGISTER,
            REGISTERED => REMOVE,
            _ if fact == OBJECT | REGISTERED => REPLACE,
            _ => TYPE_ERROR,
        },
        _ => TYPE_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_form_skips_only_the_constructor_steps() {
        assert_eq!(step(ARGUMENTS, OMITTED, None), EMPTY);
        assert_eq!(step(ARGUMENTS, 0, None), CHECK_FORM);
        for flags in [NOT_FORM, NOT_HTML, NOT_FORM | NOT_HTML, OMITTED | NOT_HTML] {
            assert_eq!(step(ARGUMENTS, flags, None), TYPE_ERROR);
        }
    }

    #[test]
    fn validation_precedes_the_per_form_guard() {
        for busy in [0, CONSTRUCTING] {
            let valid = if busy == 0 { COLLECT } else { INVALID_STATE };
            assert_eq!(step(CHECK_FORM, busy, None), valid);
            for (kind, name) in [(BUTTON, "Submit"), (INPUT, "IMAGE"), (INPUT, "submit")] {
                let facts = SUBMITTER | busy | kind;
                let check = |extra, text| step(CHECK_FORM, facts | extra, Some(text));
                assert_eq!(check(0, b"reset"), TYPE_ERROR);
                assert_eq!(check(0, name.as_bytes()), NOT_FOUND);
                assert_eq!(check(OWNED, name.as_bytes()), valid);
            }
            assert_eq!(step(CHECK_FORM, SUBMITTER | busy, None), TYPE_ERROR);
        }
        assert_eq!(step(COLLECT, 0, None), FIRE);
        assert_eq!(step(FIRE, 0, None), COPY);
    }

    #[test]
    fn only_auto_buttons_depend_on_command_attributes_and_parent() {
        for context in [0, COMMAND, IN_SELECT, COMMAND | IN_SELECT] {
            let button = BUTTON | context;
            assert!(submit_button(button, Some(b"sUbMit")));
            assert!(!submit_button(button, Some(b"BUTTON")));
            assert!(!submit_button(button, Some(b"reset")));
            for word in [None, Some(b"".as_slice()), Some(b"submit "), Some(b"other")] {
                assert_eq!(submit_button(button, word), context == 0);
                assert!(!submit_button(INPUT | context, word));
            }
        }
    }

    #[test]
    fn event_init_orders_getters_before_the_required_brand_check() {
        for n in [0, 1] {
            assert_eq!(step(EVENT, n, None), TYPE_ERROR);
        }
        assert_eq!(step(EVENT, 2, None), STRING);
        assert_eq!(step(STRING, 0, None), TYPE_ERROR);
        let mut action = step(STRING, OBJECT, None);
        for member in [BUBBLES, CANCELABLE, COMPOSED] {
            assert_eq!(action, member);
            action = step(action, 0, None);
        }
        assert_eq!(action, FORM_DATA);
        assert_eq!(step(action, 0, None), TYPE_ERROR);
        assert_eq!(step(action, OBJECT, None), INITIALIZE);
    }

    #[test]
    fn uncompiled_handlers_remain_pending_until_adoption() {
        assert_eq!(step(READ_HANDLER, PENDING, None), IGNORE);
        for flags in [0, CONTEXT, PENDING | CONTEXT] {
            assert_eq!(step(READ_HANDLER, flags, None), ACCESS);
        }
    }

    #[test]
    fn event_handler_slot_lifetime_is_independent_of_replacement() {
        assert_eq!(step(HANDLER, 0, None), IGNORE);
        assert_eq!(step(HANDLER, OBJECT, None), REGISTER);
        assert_eq!(step(HANDLER, REGISTERED | OBJECT, None), REPLACE);
        assert_eq!(step(HANDLER, REGISTERED, None), REMOVE);
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
    }
}

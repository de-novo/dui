//! The sign-in form of the application itself, and what came of submitting
//! it. No value of a field and nothing that the page stored enters here.
use super::super::{protocol::protocol, utf16};
use super::{among, same};
use std::cell::RefCell;

protocol! {
    NO_TEXT = 0, TEXT = 1, PASSWORD = 2,
    HANDLED = 0, REFUSED = 1, SENT = 2,
}

pub const OUTCOMES: &[&str] = &["stored", "stored-nothing", "refused", "asks-a-backend"];

/// The states of an input that take text from the keyboard (HTML, 4.10.5.1).
const TYPES: &[&str] = &["text", "email", "tel", "url", "number", "search"];

/// What a page tells or asks a backend with. The images, styles and scripts
/// of the page behind the login are no part of signing in.
const BACKEND: &[&str] = &[
    "fetch",
    "XMLHttpRequest",
    "WebSocket",
    "EventSource",
    "sendBeacon",
];

#[derive(Default)]
struct Forms {
    passwords: u32,
    renewed: bool,
    seen: u32,
    found: Vec<u32>,
}

thread_local! {
    static FORMS: RefCell<Forms> = RefCell::new(Forms::default());
}

/// The type of an input. A disabled one takes no text.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_field(disabled: bool) -> u32 {
    utf16::read(|kind| {
        if disabled {
            NO_TEXT
        } else if same(kind, "password") {
            PASSWORD
        } else if among(kind, TYPES) {
            TEXT
        } else {
            NO_TEXT
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_begin() {
    FORMS.with_borrow_mut(|forms| *forms = Forms::default());
}

/// The `autocomplete` of a password in the form at hand. A new password is
/// asked for by another form than the one for signing in.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_password() {
    let renewed = utf16::read(|tokens| {
        tokens
            .split(|u| *u == 32)
            .any(|token| same(token, "new-password"))
    });
    FORMS.with_borrow_mut(|forms| {
        forms.passwords += 1;
        forms.renewed |= renewed;
    });
}

/// Whether the form at hand asks for a password that exists.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_asks() -> bool {
    FORMS.with_borrow(|forms| forms.passwords > 0 && !forms.renewed)
}

/// Ends the form at hand. `shown` is only read of a form that asks.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_form(shown: bool) {
    let asks = dui_sign_asks();
    FORMS.with_borrow_mut(|forms| {
        if asks && shown {
            forms.found.push(forms.seen);
        }
        forms.seen += 1;
        forms.passwords = 0;
        forms.renewed = false;
    });
}

/// The index of the only such form, or -1 for none and for several.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_only() -> i32 {
    FORMS.with_borrow(|forms| match forms.found[..] {
        [form] => form as i32,
        _ => -1,
    })
}

/// How the page took the submission. No event came when its validation holds
/// a user back. A page that does not take the event over leaves it to the server.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_taken(submitted: bool, prevented: bool) -> u32 {
    match (submitted, prevented) {
        (false, _) => REFUSED,
        (true, true) => HANDLED,
        (true, false) => SENT,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_backend() -> bool {
    utf16::read(|kind| among(kind, BACKEND))
}

/// An index into [`OUTCOMES`]. A question that nothing answered counts even
/// when the page stored something before it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_sign_outcome(taken: u32, asked: bool, stored: bool) -> u32 {
    match (taken, asked, stored) {
        (REFUSED, ..) => 2,
        (SENT, ..) | (_, true, _) => 3,
        (_, false, true) => 0,
        (_, false, false) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(kind: &str, disabled: bool) -> u32 {
        utf16::write(kind);
        dui_sign_field(disabled)
    }

    fn form(autocomplete: &[&str], shown: bool) {
        for value in autocomplete {
            utf16::write(value);
            dui_sign_password();
        }
        dui_sign_form(shown);
    }

    #[test]
    fn only_enabled_inputs_that_take_text_are_fields() {
        for kind in TYPES {
            assert_eq!(field(kind, false), TEXT);
        }
        assert_eq!(field("password", false), PASSWORD);
        assert_eq!(field("password", true), NO_TEXT);
        for kind in ["checkbox", "hidden", "submit", "", "Text"] {
            assert_eq!(field(kind, false), NO_TEXT);
        }
    }

    #[test]
    fn exactly_one_shown_form_asks_for_an_existing_password() {
        dui_sign_begin();
        form(&[], true);
        form(&["section-a new-password"], true);
        form(&["current-password", ""], true);
        form(&["current-password"], false);
        assert_eq!(dui_sign_only(), 2);
        form(&["renew-password"], true);
        assert_eq!(dui_sign_only(), -1);
        dui_sign_begin();
        assert_eq!(dui_sign_only(), -1);
    }

    #[test]
    fn an_unanswered_question_outweighs_what_was_stored() {
        let outcome =
            |taken, asked, stored| OUTCOMES[dui_sign_outcome(taken, asked, stored) as usize];
        assert_eq!(dui_sign_taken(false, false), REFUSED);
        assert_eq!(outcome(REFUSED, true, true), "refused");
        assert_eq!(
            outcome(dui_sign_taken(true, false), false, true),
            "asks-a-backend"
        );
        let handled = dui_sign_taken(true, true);
        assert_eq!(outcome(handled, true, true), "asks-a-backend");
        assert_eq!(outcome(handled, false, true), "stored");
        assert_eq!(outcome(handled, false, false), "stored-nothing");
        for (kind, asks) in [("fetch", true), ("sendBeacon", true), ("image", false)] {
            utf16::write(kind);
            assert_eq!(dui_sign_backend(), asks);
        }
    }
}

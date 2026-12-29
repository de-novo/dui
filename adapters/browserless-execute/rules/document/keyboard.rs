//! Decide each default after the live dispatch has completed. The realm
//! reports cancellation, focus, control membership and form ownership.
use super::{
    KEY_ACTIVATE, KEY_ARM, KEY_BUTTON, KEY_CANCELLED, KEY_DOWN, KEY_IMPLICIT, KEY_NONE, KEY_OTHER,
    KEY_PRESS, KEY_PRESSED, KEY_TEXT, KEY_TOGGLE, KEY_TRAVERSE, KEY_UNSUPPORTED, KEY_UP,
    REPLAY_KEY, REPLAY_NOT_FOCUSED,
};
use std::cell::RefCell;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;

/// What the report calls the default action of a stroke.
pub const DEFAULTS: &[(u32, &str)] = &[
    (KEY_ACTIVATE, "activate"),
    (KEY_TRAVERSE, "focus"),
    (KEY_IMPLICIT, "submit"),
    (KEY_CANCELLED, "cancelled"),
    (KEY_NONE, "none"),
    (KEY_UNSUPPORTED, "unsupported"),
];

/// The events of a stroke and of what it causes.
pub const RECORDED: &[&str] = &[
    "keydown", "keypress", "keyup", "blur", "focus", "invalid", "submit", "click", "input",
    "change",
];

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_keyboard_target(focused: bool) -> u32 {
    if focused {
        REPLAY_KEY
    } else {
        REPLAY_NOT_FOCUSED
    }
}

/// Values for KeyboardEventInit. The build tool writes this closed set
/// alongside the Wasm. Modifier combinations are validated by dui-core.
#[cfg(not(target_arch = "wasm32"))]
pub fn key_descriptors() -> BTreeMap<String, (String, String, String, u32)> {
    let mut keys = BTreeMap::new();
    for (name, key, code) in [
        ("Tab", "Tab", 9),
        ("Enter", "Enter", 13),
        ("Space", " ", 32),
    ] {
        keys.insert(name.into(), (key.into(), key.into(), name.into(), code));
    }
    for key in 'a'..='z' {
        let upper = key.to_ascii_uppercase();
        keys.insert(
            key.to_string(),
            (
                key.to_string(),
                upper.to_string(),
                format!("Key{upper}"),
                u32::from(upper),
            ),
        );
    }
    keys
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
fn dui_replay_implicit(has_button: bool, image: bool, disabled: bool, fields: usize) -> u32 {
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

#[derive(Default)]
struct Form {
    button: Option<(bool, bool)>,
    fields: usize,
}

thread_local! {
    static SUBMIT: RefCell<Form> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_submit_begin() {
    SUBMIT.with_borrow_mut(|form| *form = Form::default());
}

/// Return true only for the form's first submit button. A disabled first
/// button still prevents a later one from becoming the default submitter.
#[unsafe(no_mangle)]
pub extern "C" fn dui_submit_observe(same_form: bool, disabled: bool) -> bool {
    if !same_form {
        return false;
    }
    let text = dui_replay_key_control() == KEY_TEXT;
    SUBMIT.with_borrow_mut(|form| {
        if text {
            form.fields += 1;
            return false;
        }
        if form.button.is_some() {
            return false;
        }
        let image = super::super::utf16::read(|kind| match String::from_utf16(kind).as_deref() {
            Ok("submit") => Some(false),
            Ok("image") => Some(true),
            _ => None,
        });
        form.button = image.map(|image| (image, disabled));
        form.button.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_submit_action() -> u32 {
    SUBMIT.with_borrow(|form| {
        let (image, disabled) = form.button.unwrap_or_default();
        dui_replay_implicit(form.button.is_some(), image, disabled, form.fields)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_finished_stroke_has_a_name_and_an_unfinished_one_has_none() {
        let named = |code| DEFAULTS.iter().any(|(known, _)| *known == code);
        for phase in [KEY_DOWN, KEY_PRESSED, KEY_UP] {
            for key in [9, 13, 32, 65] {
                for control in [KEY_TEXT, KEY_BUTTON, KEY_TOGGLE, KEY_OTHER] {
                    for (cancelled, focused) in [(true, true), (false, true), (false, false)] {
                        let action =
                            dui_replay_key_default(phase, key, cancelled, focused, control);
                        assert_ne!(named(action), matches!(action, KEY_PRESS | KEY_ARM));
                    }
                }
            }
        }
        assert_eq!(RECORDED[..3], ["keydown", "keypress", "keyup"]);
    }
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
    fn key_descriptors_are_complete_and_preserve_physical_key_names() {
        let keys = key_descriptors();
        assert_eq!(keys.len(), 29);
        assert_eq!(keys["Space"], (" ".into(), " ".into(), "Space".into(), 32));
        assert_eq!(keys["k"], ("k".into(), "K".into(), "KeyK".into(), 75));
        assert_eq!(keys["Tab"].3, 9);
        assert_eq!(keys["Enter"].3, 13);
        assert!(!keys.contains_key("Escape"));
    }

    #[test]
    fn implicit_submission_uses_the_first_button_in_the_same_form() {
        use super::super::super::utf16;
        dui_submit_begin();
        utf16::write("submit");
        assert!(!dui_submit_observe(false, false));
        assert!(dui_submit_observe(true, true));
        assert!(!dui_submit_observe(true, false));
        assert_eq!(dui_submit_action(), KEY_NONE);
        dui_submit_begin();
        utf16::write("text");
        assert!(!dui_submit_observe(true, false));
        assert_eq!(dui_submit_action(), KEY_IMPLICIT);
        assert!(!dui_submit_observe(true, false));
        assert_eq!(dui_submit_action(), KEY_NONE);
        utf16::write("submit");
        assert!(dui_submit_observe(true, false));
        assert_eq!(dui_submit_action(), KEY_ACTIVATE);
    }
}

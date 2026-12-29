//! Choose a host operation from facts about the current document. A disabled
//! control may become available after a later edit. An unresolved target
//! ends the prefix so its dependent steps cannot run on a different screen.

use super::{
    CONTROL_BUTTON, CONTROL_FIELD, CONTROL_LINK, REPLAY_AMBIGUOUS, REPLAY_BACK,
    REPLAY_BLOCKED_NAVIGATION, REPLAY_CLICK, REPLAY_DESELECT, REPLAY_DISABLED,
    REPLAY_DOCUMENT_UNAVAILABLE, REPLAY_FOCUS, REPLAY_FORWARD, REPLAY_GESTURE,
    REPLAY_HISTORY_UNAVAILABLE, REPLAY_INPUT, REPLAY_KEEP, REPLAY_KEY, REPLAY_MISSED,
    REPLAY_MISSING, REPLAY_NOT_FOCUSED, REPLAY_READ_ONLY, REPLAY_SELECT, REPLAY_UNSUPPORTED,
};

pub const OPERATIONS: &[(&str, u32)] = &[
    ("back", REPLAY_BACK),
    ("forward", REPLAY_FORWARD),
    ("gesture", REPLAY_GESTURE),
    ("key", REPLAY_KEY),
    ("focus", REPLAY_FOCUS),
    ("input", REPLAY_INPUT),
    ("click", REPLAY_CLICK),
    ("select", REPLAY_SELECT),
    ("deselect", REPLAY_DESELECT),
];

/// The result of a step that dispatched nothing.
pub const RESULTS: &[(u32, &str)] = &[
    (REPLAY_BLOCKED_NAVIGATION, "blockedNavigation"),
    (REPLAY_DOCUMENT_UNAVAILABLE, "documentUnavailable"),
    (REPLAY_HISTORY_UNAVAILABLE, "historyUnavailable"),
    (REPLAY_MISSED, "missed"),
    (REPLAY_NOT_FOCUSED, "notFocused"),
    (REPLAY_DISABLED, "disabled"),
    (REPLAY_READ_ONLY, "readOnly"),
    (REPLAY_MISSING, "missing"),
    (REPLAY_AMBIGUOUS, "ambiguous"),
    (REPLAY_UNSUPPORTED, "unsupported"),
];

pub const CONTROLS: &[&str] = &["", "button", "link", "text"];

/// What a control is for, as an index into [`CONTROLS`]. The units are the
/// type of a field. A selection has a kind of its own.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_control(role: u32) -> u32 {
    match role {
        CONTROL_BUTTON | CONTROL_LINK => role,
        CONTROL_FIELD if dui_replay_text_control() => CONTROL_FIELD,
        CONTROL_FIELD => super::super::utf16::read(|units| {
            let button = matches!(
                String::from_utf16(units).as_deref(),
                Ok("button" | "submit" | "reset")
            );
            u32::from(button) * CONTROL_BUTTON
        }),
        _ => 0,
    }
}

/// Only the text controls covered by the committed edit binding. Never
/// write a sample to a password, file, hidden or otherwise unrelated input.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_text_control() -> bool {
    super::super::utf16::read(|units| {
        matches!(
            String::from_utf16(units).as_deref(),
            Ok("text" | "search" | "email" | "tel" | "url" | "textarea")
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_action(
    request: u32,
    matches: usize,
    available: bool,
    disabled: bool,
    text_control: bool,
    read_only: bool,
) -> u32 {
    match matches {
        0 => return REPLAY_MISSING,
        1 => {}
        _ => return REPLAY_AMBIGUOUS,
    }
    if !available {
        return REPLAY_UNSUPPORTED;
    }
    if disabled {
        return REPLAY_DISABLED;
    }
    match request {
        REPLAY_INPUT if !text_control => REPLAY_UNSUPPORTED,
        REPLAY_INPUT if read_only => REPLAY_READ_ONLY,
        REPLAY_FOCUS | REPLAY_INPUT | REPLAY_CLICK | REPLAY_SELECT | REPLAY_DESELECT
        | REPLAY_KEY | REPLAY_GESTURE => request,
        _ => REPLAY_UNSUPPORTED,
    }
}

/// A request names the desired state. Repeating it does not dispatch events.
/// Clearing one option is defined only for a multiple select.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_select(
    request: u32,
    select: bool,
    matches: usize,
    owned: bool,
    available: bool,
    disabled: bool,
    multiple: bool,
    selected: bool,
) -> u32 {
    if !select
        || !matches!(request, REPLAY_SELECT | REPLAY_DESELECT)
        || request == REPLAY_DESELECT && !multiple
    {
        return REPLAY_UNSUPPORTED;
    }
    match matches {
        0 => REPLAY_MISSING,
        1 if !owned || !available => REPLAY_UNSUPPORTED,
        1 if disabled => REPLAY_DISABLED,
        1 if (request == REPLAY_SELECT) == selected => REPLAY_KEEP,
        1 => request,
        _ => REPLAY_AMBIGUOUS,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_stops(action: u32) -> bool {
    matches!(
        action,
        REPLAY_MISSING
            | REPLAY_AMBIGUOUS
            | REPLAY_UNSUPPORTED
            | REPLAY_NOT_FOCUSED
            | REPLAY_MISSED
            | REPLAY_BLOCKED_NAVIGATION
            | REPLAY_DOCUMENT_UNAVAILABLE
            | REPLAY_HISTORY_UNAVAILABLE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_a_text_a_button_or_nothing_to_act_on() {
        for (role, kind, control) in [
            (CONTROL_FIELD, "email", "text"),
            (CONTROL_FIELD, "textarea", "text"),
            (CONTROL_FIELD, "submit", "button"),
            (CONTROL_FIELD, "password", ""),
            (CONTROL_BUTTON, "", "button"),
            (CONTROL_LINK, "", "link"),
            (0, "text", ""),
        ] {
            super::super::super::utf16::write(kind);
            assert_eq!(CONTROLS[dui_replay_control(role) as usize], control);
        }
    }

    #[test]
    fn every_step_that_ends_the_prefix_has_a_result() {
        for action in 0..=REPLAY_HISTORY_UNAVAILABLE {
            let named = RESULTS.iter().any(|(code, _)| *code == action);
            assert!(named || !dui_replay_stops(action), "{action}");
            assert!(!named || OPERATIONS.iter().all(|(_, code)| *code != action));
        }
    }

    #[test]
    fn resolve_each_step_before_dispatch() {
        for (matches, available, expected) in [
            (0, false, REPLAY_MISSING),
            (2, true, REPLAY_AMBIGUOUS),
            (1, false, REPLAY_UNSUPPORTED),
            (1, true, REPLAY_CLICK),
        ] {
            let action = dui_replay_action(REPLAY_CLICK, matches, available, false, false, false);
            assert_eq!(action, expected);
            assert_eq!(dui_replay_stops(action), expected != REPLAY_CLICK);
        }
    }

    #[test]
    fn selection_is_idempotent_and_clearing_requires_a_multiple_select() {
        for (count, owned, available, disabled, multiple, selected, expected) in [
            (0, false, false, false, false, false, REPLAY_MISSING),
            (2, true, true, false, false, false, REPLAY_AMBIGUOUS),
            (1, false, true, false, false, false, REPLAY_UNSUPPORTED),
            (1, true, false, false, false, false, REPLAY_UNSUPPORTED),
            (1, true, true, true, false, false, REPLAY_DISABLED),
            (1, true, true, false, false, false, REPLAY_SELECT),
            (1, true, true, false, true, false, REPLAY_SELECT),
            (1, true, true, false, false, true, REPLAY_KEEP),
            (1, true, true, false, true, true, REPLAY_KEEP),
        ] {
            assert_eq!(
                dui_replay_select(
                    REPLAY_SELECT,
                    true,
                    count,
                    owned,
                    available,
                    disabled,
                    multiple,
                    selected
                ),
                expected
            );
        }
        assert_eq!(
            dui_replay_select(REPLAY_SELECT, false, 1, true, true, false, false, false),
            REPLAY_UNSUPPORTED
        );
    }

    #[test]
    fn explicitly_clear_a_multiple_choice() {
        let clear = |multiple, selected| {
            dui_replay_select(
                REPLAY_DESELECT,
                true,
                1,
                true,
                true,
                false,
                multiple,
                selected,
            )
        };
        assert_eq!(clear(false, true), REPLAY_UNSUPPORTED);
        assert_eq!(clear(true, false), REPLAY_KEEP);
        assert_eq!(clear(true, true), REPLAY_DESELECT);
    }

    #[test]
    fn editing_requires_a_text_target_and_writable_control() {
        let request = |kind, disabled, text, read_only| {
            dui_replay_action(kind, 1, true, disabled, text, read_only)
        };
        assert_eq!(
            request(REPLAY_INPUT, false, false, false),
            REPLAY_UNSUPPORTED
        );
        assert_eq!(request(REPLAY_INPUT, false, true, true), REPLAY_READ_ONLY);
        assert_eq!(request(REPLAY_FOCUS, false, true, true), REPLAY_FOCUS);
        assert_eq!(request(REPLAY_INPUT, false, true, false), REPLAY_INPUT);
        assert_eq!(request(REPLAY_CLICK, true, false, false), REPLAY_DISABLED);
        assert!(!dui_replay_stops(REPLAY_DISABLED));
        assert!(!dui_replay_stops(REPLAY_READ_ONLY));
    }
}

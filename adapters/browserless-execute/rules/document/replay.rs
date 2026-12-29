//! Choose a host operation from facts about the current document. A disabled
//! control may become available after a later edit. An unresolved target
//! ends the prefix so its dependent steps cannot run on a different screen.

use super::{
    REPLAY_AMBIGUOUS, REPLAY_BLOCKED_NAVIGATION, REPLAY_CLICK, REPLAY_DESELECT, REPLAY_DISABLED,
    REPLAY_DOCUMENT_UNAVAILABLE, REPLAY_FOCUS, REPLAY_GESTURE, REPLAY_HISTORY_UNAVAILABLE,
    REPLAY_INPUT, REPLAY_KEEP, REPLAY_KEY, REPLAY_MISSED, REPLAY_MISSING, REPLAY_NOT_FOCUSED,
    REPLAY_READ_ONLY, REPLAY_SELECT, REPLAY_UNSUPPORTED,
};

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

//! Choose a host operation from facts about the current document. A disabled
//! control may become available after a later edit. An unresolved target
//! ends the prefix so its dependent steps cannot run on a different screen.

use super::{
    REPLAY_AMBIGUOUS, REPLAY_CLICK, REPLAY_DISABLED, REPLAY_FOCUS, REPLAY_INPUT, REPLAY_MISSING,
    REPLAY_READ_ONLY, REPLAY_UNSUPPORTED,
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
        REPLAY_FOCUS | REPLAY_INPUT | REPLAY_CLICK => request,
        _ => REPLAY_UNSUPPORTED,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_stops(action: u32) -> bool {
    matches!(
        action,
        REPLAY_MISSING | REPLAY_AMBIGUOUS | REPLAY_UNSUPPORTED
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

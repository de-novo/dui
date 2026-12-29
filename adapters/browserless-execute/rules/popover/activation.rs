//! Activation is split at the native input callback. Its form owner and
//! type may change during activation, so only inspect them afterwards.
use super::*;

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_input_enabled(mutable: bool) -> bool {
    mutable || utf16::read(|s| matches!(String::from_utf16_lossy(s).as_str(), "checkbox" | "radio"))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_activation(input: bool, form: bool, kind: u32) -> u32 {
    match (input, form, kind) {
        (_, false, _) | (_, true, BUTTON) => BUTTON,
        (false, true, SUBMIT | RESET) => kind,
        (false, true, NONE) => BUTTON,
        _ => INERT,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_target(kind: u32, disabled: bool, form: bool) -> bool {
    !disabled && kind != NONE && !(form && kind == SUBMIT)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_method(showing: bool, forced: bool, force: bool) -> u32 {
    let action = match (forced, force) {
        (false, _) => TOGGLE,
        (true, true) => SHOW,
        (true, false) => HIDE,
    };
    dui_popover_request(showing, action, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_input_activation_precedes_form_routing() {
        for (name, enabled) in [
            ("radio", true),
            ("checkbox", true),
            ("button", false),
            ("submit", false),
        ] {
            utf16::write(name);
            assert_eq!(dui_popover_input_enabled(false), enabled);
            assert!(dui_popover_input_enabled(true));
        }
        for kind in [NONE, BUTTON, SUBMIT, RESET, INERT] {
            assert_eq!(dui_popover_activation(true, false, kind), BUTTON);
            assert_eq!(
                dui_popover_activation(true, true, kind) == BUTTON,
                kind == BUTTON
            );
            assert!(!dui_popover_target(kind, true, false));
            assert_eq!(
                dui_popover_target(kind, false, true),
                !matches!(kind, NONE | SUBMIT)
            );
        }
        for kind in [SUBMIT, RESET, INERT, BUTTON] {
            assert_eq!(dui_popover_activation(false, true, kind), kind);
        }
    }
    #[test]
    fn forced_methods_preserve_validity_checks_and_invokers_skip_repeated_requests() {
        for showing in [false, true] {
            assert_eq!(
                dui_popover_method(showing, false, false),
                if showing { HIDE } else { SHOW }
            );
            assert_eq!(dui_popover_method(showing, true, true), SHOW);
            assert_eq!(
                dui_popover_method(showing, true, false),
                if showing { HIDE } else { CHECK }
            );
            assert_eq!(
                dui_popover_request(showing, if showing { SHOW } else { HIDE }, true),
                CHECK
            );
        }
    }
}

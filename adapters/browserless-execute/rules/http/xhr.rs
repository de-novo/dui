//! Re-evaluate the current state after every page callback. A handler can
//! abort or reopen the same object while an earlier dispatch is unwinding.
const UNSENT: u32 = 0;
const OPENED: u32 = 1;
const HEADERS_RECEIVED: u32 = 2;
const LOADING: u32 = 3;
const DONE: u32 = 4;

#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_credentials_allowed(state: u32, sent: bool) -> bool {
    matches!(state, UNSENT | OPENED) && !sent
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_open_allowed(asynchronous: bool, timeout: u32, typed: bool) -> bool {
    asynchronous || (timeout == 0 && !typed)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_unsent(state: u32, sent: bool) -> bool {
    state == OPENED && !sent
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_receiving(state: u32) -> bool {
    matches!(state, HEADERS_RECEIVED | LOADING)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_abort_event(state: u32, sent: bool) -> bool {
    (state == OPENED && sent) || dui_xhr_receiving(state)
}
/// 0 permits mutation, 1 reports the arrived response before checking
/// synchrony, 2 rejects a response type for synchronous requests.
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_mutation(state: u32, synchronous: bool) -> u32 {
    if state >= LOADING {
        1
    } else if synchronous {
        2
    } else {
        0
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_readable(state: u32, object: bool) -> bool {
    if object {
        state == DONE
    } else {
        state >= LOADING
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dispatch_and_mutation_table() {
        for state in UNSENT..=DONE {
            let at = state as usize;
            assert_eq!(dui_xhr_mutation(state, true), [2, 2, 2, 1, 1][at]);
            assert_eq!(dui_xhr_mutation(state, false), [0, 0, 0, 1, 1][at]);
            assert_eq!(
                dui_xhr_readable(state, false),
                [false, false, false, true, true][at]
            );
            assert_eq!(
                dui_xhr_readable(state, true),
                [false, false, false, false, true][at]
            );
            for sent in [false, true] {
                assert_eq!(
                    dui_xhr_abort_event(state, sent),
                    [false, sent, true, true, false][at]
                );
                assert_eq!(
                    dui_xhr_credentials_allowed(state, sent),
                    [!sent, !sent, false, false, false][at]
                );
                assert_eq!(
                    dui_xhr_unsent(state, sent),
                    [false, !sent, false, false, false][at]
                );
            }
        }
    }
    #[test]
    fn synchronous_open_checks_both_options() {
        for timeout in [0, 1, u32::MAX] {
            for typed in [true, false] {
                assert!(dui_xhr_open_allowed(true, timeout, typed));
                assert_eq!(
                    dui_xhr_open_allowed(false, timeout, typed),
                    timeout == 0 && !typed
                );
            }
        }
    }
}

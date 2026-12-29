//! What a followed page reports once a change of the server has settled.
use super::super::protocol::protocol;

protocol! { UNCHANGED = 0, CHANGED = 1, RELOAD = 2 }

/// An error, or the end of one, is news also where the page looks the same.
/// A page that asked for another document has nothing to show itself.
#[unsafe(no_mangle)]
pub extern "C" fn dui_follow_outcome(
    leaves: bool,
    redrawn: bool,
    errors_before: usize,
    errors_after: usize,
    same_errors: bool,
) -> u32 {
    if leaves {
        RELOAD
    } else {
        u32::from(redrawn || errors_before != errors_after || !same_errors) * CHANGED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_news_when_their_number_or_identity_changes() {
        assert_eq!(dui_follow_outcome(false, false, 1, 1, true), UNCHANGED);
        assert_eq!(dui_follow_outcome(false, false, 1, 0, true), CHANGED);
        assert_eq!(dui_follow_outcome(false, false, 1, 1, false), CHANGED);
        assert_eq!(dui_follow_outcome(false, true, 0, 0, true), CHANGED);
        assert_eq!(dui_follow_outcome(true, true, 1, 0, true), RELOAD);
    }
}

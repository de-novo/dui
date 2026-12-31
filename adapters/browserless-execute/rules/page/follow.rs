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

/// A server that has said nothing for this long has said what it has for a page that just opened.
const SILENT_MS: f64 = 50.0;
/// What an opening page waits for its server at most, and how often it takes something in. A server
/// can talk without end, so what it says after that waits until the page is open.
const PATIENCE_MS: f64 = 1000.0;
const MOST_BATCHES: u32 = 8;

/// How long a page that opens waits for the next word of its server, in milliseconds. Negative:
/// it takes in nothing more, also not what has arrived. `silent` is the time since the last word.
#[unsafe(no_mangle)]
pub extern "C" fn dui_follow_patience(
    connects: bool,
    listens: bool,
    silent: f64,
    waited: f64,
    batches: u32,
) -> f64 {
    let left = PATIENCE_MS - waited;
    if left <= 0.0 || batches >= MOST_BATCHES {
        -1.0
    } else if connects {
        left
    } else if listens {
        (SILENT_MS - silent).clamp(0.0, left)
    } else {
        0.0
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

    #[test]
    fn an_opening_page_waits_for_its_server_but_not_without_end() {
        assert_eq!(dui_follow_patience(false, false, 0.0, 0.0, 0), 0.0);
        assert_eq!(dui_follow_patience(true, false, 0.0, 300.0, 0), 700.0);
        assert_eq!(dui_follow_patience(false, true, 20.0, 0.0, 1), 30.0);
        assert_eq!(dui_follow_patience(false, true, 0.0, 980.0, 1), 20.0);
        assert_eq!(dui_follow_patience(false, true, 900.0, 0.0, 1), 0.0);
        assert!(dui_follow_patience(true, true, 0.0, 1000.0, 1) < 0.0);
        assert!(dui_follow_patience(false, true, 0.0, 0.0, 8) < 0.0);
    }
}

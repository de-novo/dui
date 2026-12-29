//! Map observed session-entry identity and URL component differences to
//! bounded changes. The host never sends an address or a history payload.
use super::{
    HISTORY_FRAGMENT, HISTORY_OBSERVE, HISTORY_PUSH, HISTORY_REPLACE, REPLAY_BACK,
    REPLAY_BLOCKED_NAVIGATION, REPLAY_DOCUMENT_UNAVAILABLE, REPLAY_FORWARD,
    REPLAY_HISTORY_UNAVAILABLE,
};
use std::cell::RefCell;

#[path = "../../../../crates/dui-core/src/action_replay/history/order.rs"]
mod order;
use order::{Change, MAX_MOVES, Order};

pub const MOVES: &[(u32, &str)] = &[
    (HISTORY_PUSH, "push"),
    (HISTORY_REPLACE, "replace"),
    (HISTORY_FRAGMENT, "fragment"),
    (REPLAY_BACK, "back"),
    (REPLAY_FORWARD, "forward"),
];

struct Recorder {
    order: Order,
    changes: usize,
}

impl Recorder {
    fn observe(
        &mut self,
        signal: u32,
        entry: u32,
        length: u32,
        fragment_only: bool,
    ) -> Option<u32> {
        let (current, index, size) = self.order.position();
        let (change, position, kind) = match signal {
            HISTORY_PUSH => (Change::Push, index + 1, HISTORY_PUSH),
            HISTORY_REPLACE => (Change::Replace, index, HISTORY_REPLACE),
            HISTORY_OBSERVE if entry == current && length == size => return Some(0),
            HISTORY_OBSERVE => match self.order.locate(entry) {
                Some(slot) if slot < index => (Change::Back, slot, REPLAY_BACK),
                Some(slot) if slot > index => (Change::Forward, slot, REPLAY_FORWARD),
                None if fragment_only => (Change::Fragment, index + 1, HISTORY_FRAGMENT),
                _ => return None,
            },
            _ => return None,
        };
        if self.changes >= MAX_MOVES || !self.order.accept(change, entry, position, length) {
            return None;
        }
        self.changes += 1;
        Some(kind)
    }
}

thread_local! {
    static SESSION: RefCell<Option<Recorder>> = const {RefCell::new(None)};
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_history_start(length: u32) {
    SESSION.with_borrow_mut(|current| {
        *current = (length == 1)
            .then(|| Order::start(1, 0, length))
            .flatten()
            .map(|order| Recorder { order, changes: 0 });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_history_begin() {
    SESSION.with_borrow_mut(|current| {
        if let Some(session) = current {
            session.changes = 0;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_history_observe(
    signal: u32,
    entry: u32,
    length: u32,
    path: bool,
    query: bool,
    fragment: bool,
) -> u32 {
    SESSION.with_borrow_mut(|current| {
        if let Some(session) = current
            && let Some(kind) = session.observe(signal, entry, length, !path && !query && fragment)
        {
            return kind;
        }
        *current = None;
        REPLAY_HISTORY_UNAVAILABLE
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_history_position() -> i32 {
    SESSION.with_borrow(|current| current.as_ref().map_or(-1, |s| s.order.position().1 as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_history_request(action: u32) -> u32 {
    SESSION.with_borrow(|current| {
        let Some(session) = current else {
            return REPLAY_HISTORY_UNAVAILABLE;
        };
        let (_, index, length) = session.order.position();
        match action {
            REPLAY_BACK if index > 0 => action,
            REPLAY_FORWARD if index + 1 < length => action,
            _ => REPLAY_HISTORY_UNAVAILABLE,
        }
    })
}

/// Whether a link opens outside this document. The units are its `target`.
#[unsafe(no_mangle)]
pub extern "C" fn dui_link_elsewhere(downloads: bool, foreign: bool) -> bool {
    downloads
        || foreign
        || super::super::utf16::read(|name| {
            !name.is_empty()
                && !String::from_utf16(name).is_ok_and(|name| name.eq_ignore_ascii_case("_self"))
        })
}

/// A full-document navigation needs a new execution and its own evidence.
/// Never fetch a destination just to infer that the old path succeeded.
#[unsafe(no_mangle)]
pub extern "C" fn dui_link_default(
    same_origin: bool,
    opaque: bool,
    credentials: bool,
    fragment: bool,
    same_page: bool,
    leaves_context: bool,
) -> u32 {
    let same_origin = same_origin && !opaque && !credentials;
    let same_document = fragment && same_page;
    if !same_origin || leaves_context {
        REPLAY_BLOCKED_NAVIGATION
    } else if !same_document {
        REPLAY_DOCUMENT_UNAVAILABLE
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_recorded_move_has_one_name() {
        for code in [
            HISTORY_PUSH,
            HISTORY_REPLACE,
            HISTORY_FRAGMENT,
            REPLAY_BACK,
            REPLAY_FORWARD,
        ] {
            assert_eq!(MOVES.iter().filter(|(known, _)| *known == code).count(), 1);
        }
        assert!(
            MOVES
                .iter()
                .all(|(code, _)| *code != REPLAY_HISTORY_UNAVAILABLE)
        );
    }
    #[test]
    fn an_opaque_origin_or_a_password_in_an_address_blocks_a_link() {
        for (opaque, credentials) in [(true, false), (false, true)] {
            assert_eq!(
                dui_link_default(true, opaque, credentials, true, true, false),
                REPLAY_BLOCKED_NAVIGATION
            );
        }
        assert_eq!(
            dui_link_default(true, false, false, true, false, false),
            REPLAY_DOCUMENT_UNAVAILABLE
        );
    }
    #[test]
    fn a_link_stays_only_in_its_own_context() {
        for (name, elsewhere) in [
            ("", false),
            ("_SELF", false),
            ("_top", true),
            ("_self ", true),
        ] {
            super::super::super::utf16::write(name);
            assert_eq!(dui_link_elsewhere(false, false), elsewhere, "{name}");
            assert!(dui_link_elsewhere(true, false) && dui_link_elsewhere(false, true));
        }
    }
    #[test]
    fn observe_only_moves_confirmed_by_distinct_entries_and_real_lengths() {
        dui_history_start(1);
        assert_eq!(dui_history_request(REPLAY_BACK), REPLAY_HISTORY_UNAVAILABLE);
        let observe =
            |kind, entry, length| dui_history_observe(kind, entry, length, false, false, false);
        assert_eq!(observe(HISTORY_PUSH, 2, 2), HISTORY_PUSH);
        assert_eq!(observe(HISTORY_REPLACE, 2, 2), HISTORY_REPLACE);
        assert_eq!(observe(HISTORY_OBSERVE, 2, 2), 0);
        assert_eq!(dui_history_request(REPLAY_BACK), REPLAY_BACK);
        assert_eq!(observe(HISTORY_OBSERVE, 1, 2), REPLAY_BACK);
        assert_eq!(dui_history_request(REPLAY_FORWARD), REPLAY_FORWARD);
        assert_eq!(observe(HISTORY_OBSERVE, 2, 2), REPLAY_FORWARD);
        assert_eq!(
            dui_history_observe(HISTORY_OBSERVE, 3, 3, false, false, true),
            HISTORY_FRAGMENT
        );
        assert_eq!(observe(HISTORY_OBSERVE, 4, 4), REPLAY_HISTORY_UNAVAILABLE);
        assert_eq!(dui_history_position(), -1);
    }
    #[test]
    fn bounded_per_action_and_blocked_links() {
        dui_history_start(1);
        let replace = || dui_history_observe(HISTORY_REPLACE, 1, 1, false, true, false);
        for _ in 0..MAX_MOVES {
            assert_eq!(replace(), HISTORY_REPLACE);
        }
        dui_history_begin();
        for _ in 0..MAX_MOVES {
            assert_eq!(replace(), HISTORY_REPLACE);
        }
        assert_eq!(replace(), REPLAY_HISTORY_UNAVAILABLE);
        assert_eq!(dui_link_default(true, false, false, true, true, false), 0);
        assert_eq!(
            dui_link_default(false, false, false, false, false, false),
            REPLAY_BLOCKED_NAVIGATION
        );
        assert_eq!(
            dui_link_default(true, false, false, true, true, true),
            REPLAY_BLOCKED_NAVIGATION
        );
        assert_eq!(
            dui_link_default(true, false, false, false, true, false),
            REPLAY_DOCUMENT_UNAVAILABLE
        );
    }
}

//! Document message tasks. One small value per channel is kept with the
//! two live ports. No registry or host handles survive a collected pair.
//! https://html.spec.whatwg.org/multipage/web-messaging.html
use super::protocol::protocol;

protocol! {
    NEW = 0, LEFT = 0, RIGHT = 1,
    SEND = 1, RECEIVE = 2, START = 3, CLOSE = 4, DELIVER = 5,
    SKIP = 0, CLONE = 1, BUFFER = 2, QUEUE = 3, FLUSH = 4, DETACH = 5, FIRE = 6,
    ANY = 7, SENDER = 8, PARSE = 9, INVALID = 10,
    EMPTY = 11, SEQUENCE = 12, TRANSFER = 13,
    OPTIONS = 14, STRING = 15, CLOSED = 16,
}

// One started bit and one closed bit per end. Closing the sender prevents
// new sends, but cannot recall a packet already accepted at the other end.
const LEFT_STARTED: u32 = 1;
const LEFT_CLOSED: u32 = 4;
const PAIR: u32 = 15;

#[unsafe(no_mangle)]
pub extern "C" fn dui_port_step(pair: u32, end: u32, operation: u32) -> u32 {
    if end > RIGHT || pair > PAIR {
        return PAIR;
    }
    let closed = LEFT_CLOSED << end;
    let started = LEFT_STARTED << end;
    if pair & closed != 0 {
        return pair;
    }
    let (next, effect) = match operation {
        SEND if pair & (LEFT_CLOSED << (end ^ 1)) == 0 => (pair, CLONE),
        // Cloning can run accessors. Re-read the receiver after it returns.
        RECEIVE if pair & started != 0 => (pair, QUEUE),
        RECEIVE => (pair, BUFFER),
        START if pair & started == 0 => (pair | started, FLUSH),
        CLOSE => (pair | closed, DETACH),
        DELIVER if pair & started != 0 => (pair, FIRE),
        _ => (pair, SKIP),
    };
    next | (effect << 4)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_port_pair(step: u32) -> u32 {
    step & PAIR
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_port_effect(step: u32) -> u32 {
    step >> 4
}

/// Classify the Window overload before reading either dictionary member.
/// Undefined leaves the third argument in place. Arrays take the string
/// overload even though the host reports them as objects.
#[unsafe(no_mangle)]
pub extern "C" fn dui_post_arguments(absent: bool, object: bool, array: bool) -> u32 {
    if absent {
        SENDER
    } else if object && !array {
        OPTIONS
    } else {
        STRING
    }
}

/// Broadcast iteration uses the live insertion order of the host's channel
/// set. Cloning may open or close channels, so take each decision when its
/// phase runs. A sender closing after serialization cannot recall a packet.
#[unsafe(no_mangle)]
pub extern "C" fn dui_broadcast_step(
    operation: u32,
    open: bool,
    same_channel: bool,
    same_name: bool,
) -> u32 {
    match operation {
        SEND if open => CLONE,
        SEND => CLOSED,
        RECEIVE if open && !same_channel && same_name => QUEUE,
        DELIVER if open => FIRE,
        _ => SKIP,
    }
}

/// Only single-code-unit targets can use the two shorthand forms. The host
/// supplies standard URL normalization for everything else.
#[unsafe(no_mangle)]
pub extern "C" fn dui_post_target(single: u32) -> u32 {
    match single {
        42 => ANY,    // *
        47 => SENDER, // /
        _ => PARSE,
    }
}

/// An opaque or invalid explicit URL raises before cloning or transferring
/// anything. A different origin silently drops the message.
#[unsafe(no_mangle)]
pub extern "C" fn dui_post_origin(target: u32, valid: bool, same: bool) -> u32 {
    match target {
        ANY => QUEUE,
        PARSE if !valid => INVALID,
        SENDER | PARSE if same => QUEUE,
        _ => SKIP,
    }
}

/// The legacy sequence overload has priority over the options dictionary.
#[unsafe(no_mangle)]
pub extern "C" fn dui_post_transfers(iterable: bool, dictionary: bool) -> u32 {
    if iterable {
        SEQUENCE
    } else if dictionary {
        TRANSFER
    } else {
        EMPTY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(state: &mut u32, end: u32, input: u32) -> u32 {
        let value = dui_port_step(*state, end, input);
        *state = dui_port_pair(value);
        dui_port_effect(value)
    }

    #[test]
    fn the_binding_can_unpack_the_next_state_without_reusing_the_effect() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        let mut pair = codes["NEW"];
        assert_eq!(
            step(&mut pair, codes["RIGHT"], codes["START"]),
            codes["FLUSH"]
        );
        assert_eq!(
            step(&mut pair, codes["LEFT"], codes["SEND"]),
            codes["CLONE"]
        );
        assert_eq!(
            step(&mut pair, codes["RIGHT"], codes["RECEIVE"]),
            codes["QUEUE"]
        );
        assert_eq!(
            step(&mut pair, codes["LEFT"], codes["RECEIVE"]),
            codes["BUFFER"]
        );
    }

    #[test]
    fn paused_receivers_can_start_after_disconnection() {
        for (sender, receiver) in [(LEFT, RIGHT), (RIGHT, LEFT)] {
            let mut pair = NEW;
            assert_eq!(step(&mut pair, sender, SEND), CLONE);
            assert_eq!(step(&mut pair, receiver, RECEIVE), BUFFER);
            assert_eq!(step(&mut pair, receiver, DELIVER), SKIP);
            assert_eq!(step(&mut pair, sender, CLOSE), DETACH);
            assert_eq!(step(&mut pair, sender, SEND), SKIP);
            assert_eq!(step(&mut pair, receiver, SEND), SKIP);
            assert_eq!(step(&mut pair, receiver, START), FLUSH);
            assert_eq!(step(&mut pair, receiver, START), SKIP);
            assert_eq!(step(&mut pair, receiver, DELIVER), FIRE);
        }
    }

    #[test]
    fn dispatch_and_reentrant_clone_check_the_receiving_end_again() {
        let mut pair = NEW;
        assert_eq!(step(&mut pair, LEFT, SEND), CLONE);
        assert_eq!(step(&mut pair, RIGHT, START), FLUSH);
        assert_eq!(step(&mut pair, RIGHT, RECEIVE), QUEUE);
        assert_eq!(step(&mut pair, RIGHT, CLOSE), DETACH);
        for op in [CLOSE, START, SEND, RECEIVE, DELIVER] {
            assert_eq!(step(&mut pair, RIGHT, op), SKIP);
        }
        assert_eq!(step(&mut pair, LEFT, START), FLUSH);
        assert_eq!(step(&mut pair, LEFT, SEND), SKIP);
    }

    #[test]
    fn origin_shorthands_are_distinct_from_a_normalized_url() {
        assert_eq!(dui_post_target('*' as u32), ANY);
        assert_eq!(dui_post_target('/' as u32), SENDER);
        assert_eq!(dui_post_target(0), PARSE);
        assert_eq!(dui_post_origin(ANY, false, false), QUEUE);
        assert_eq!(dui_post_origin(SENDER, true, false), SKIP);
        assert_eq!(dui_post_origin(SENDER, false, true), QUEUE);
        assert_eq!(dui_post_origin(PARSE, false, true), INVALID);
        assert_eq!(dui_post_origin(PARSE, true, false), SKIP);
        assert_eq!(dui_post_origin(PARSE, true, true), QUEUE);
    }

    #[test]
    fn a_broadcast_always_clones_and_rechecks_each_recipient_at_dispatch() {
        assert_eq!(dui_broadcast_step(SEND, false, false, false), CLOSED);
        assert_eq!(dui_broadcast_step(SEND, true, false, false), CLONE);
        for same_channel in [false, true] {
            for same_name in [false, true] {
                let wanted = if !same_channel && same_name {
                    QUEUE
                } else {
                    SKIP
                };
                assert_eq!(
                    dui_broadcast_step(RECEIVE, true, same_channel, same_name),
                    wanted
                );
                assert_eq!(
                    dui_broadcast_step(RECEIVE, false, same_channel, same_name),
                    SKIP
                );
            }
        }
        assert_eq!(dui_broadcast_step(DELIVER, false, false, true), SKIP);
        assert_eq!(dui_broadcast_step(DELIVER, true, false, true), FIRE);
    }

    #[test]
    fn a_window_reads_options_only_for_a_non_array_object() {
        assert_eq!(dui_post_arguments(true, false, false), SENDER);
        assert_eq!(dui_post_arguments(false, false, false), STRING);
        assert_eq!(dui_post_arguments(false, true, true), STRING);
        assert_eq!(dui_post_arguments(false, true, false), OPTIONS);
    }

    #[test]
    fn a_sequence_wins_over_a_dictionary() {
        assert_eq!(dui_post_transfers(true, true), SEQUENCE);
        assert_eq!(dui_post_transfers(true, false), SEQUENCE);
        assert_eq!(dui_post_transfers(false, true), TRANSFER);
        assert_eq!(dui_post_transfers(false, false), EMPTY);
    }
}

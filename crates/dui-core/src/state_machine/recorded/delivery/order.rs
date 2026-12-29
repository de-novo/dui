//! The worker and the evidence reader agree on these bounded wire codes.
//! Every channel is one occurrence of a request or connection.
pub const FETCH: u32 = 1;
pub const EVENTS: u32 = 2;
pub const SOCKET: u32 = 3;
pub const TIMEOUT: u32 = 4;
pub const INTERVAL: u32 = 5;
pub const RESPONSE: u32 = 1;
pub const OPEN: u32 = 2;
pub const MESSAGE: u32 = 3;
pub const DISCONNECT: u32 = 4;
pub const TICK: u32 = 5;
pub const CHANNELS: usize = 16;
pub const EVENTS_MAX: usize = 64;
pub const RECORDS: usize = 256;
pub const HORIZON: u32 = 10_000;

/// A WebSocket needs a new connection after a disconnect. EventSource
/// can reopen the same connection. Delays are offsets from construction.
pub fn accepts(source: u32, previous: u32, kind: u32) -> bool {
    matches!(
        (source, previous, kind),
        (FETCH, 0, RESPONSE)
            | (EVENTS | SOCKET, 0, OPEN)
            | (EVENTS | SOCKET, OPEN | MESSAGE, MESSAGE | DISCONNECT)
            | (EVENTS, DISCONNECT, OPEN)
            | (TIMEOUT | INTERVAL, 0, TICK)
            | (INTERVAL, TICK, TICK)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messages_need_an_open_stream_and_only_event_source_can_reconnect() {
        assert!(accepts(EVENTS, DISCONNECT, OPEN));
        assert!(!accepts(SOCKET, DISCONNECT, OPEN));
        assert!(!accepts(EVENTS, DISCONNECT, MESSAGE));
        assert!(!accepts(SOCKET, 0, MESSAGE));
        assert!(!accepts(FETCH, RESPONSE, RESPONSE));
        assert!(!accepts(TIMEOUT, TICK, TICK));
        assert!(accepts(INTERVAL, TICK, TICK));
    }
}

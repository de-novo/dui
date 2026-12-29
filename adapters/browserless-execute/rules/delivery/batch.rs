//! Serialize only the closed delivery vocabulary and numeric references.
//! Neither request URLs nor payloads are copied from the JS host.
use super::{Journal, Task, order::*};
use std::fmt::Write;

impl Task {
    fn reference(self, out: &mut String) -> Option<()> {
        let source = match self.source {
            FETCH => "fetch",
            EVENTS => "event-source",
            SOCKET => "web-socket",
            TIMEOUT => "timeout",
            INTERVAL => "interval",
            _ => return None,
        };
        let kind = match self.kind {
            RESPONSE => "response",
            OPEN => "open",
            MESSAGE => "message",
            DISCONNECT => "disconnect",
            TICK => "tick",
            _ => return None,
        };
        write!(
            out,
            r#"{{"source":"{source}","channel":{},"index":{},"kind":"{kind}""#,
            self.channel, self.index
        )
        .ok()?;
        if let Some(due) = self.due {
            if !due.is_finite() || due < 0.0 {
                return None;
            }
            write!(out, r#","dueMs":{}"#, due.floor()).ok()?;
        }
        out.push('}');
        Some(())
    }
}

impl Journal {
    /// Return the original declaration indices. A timer may use the very same
    /// channel number as a network request but has no host declaration.
    pub(super) fn indices(&self, source: u32, channel: u32) -> String {
        let mut result = String::from("[");
        for (index, task) in self.tasks.iter().enumerate() {
            if task.channel == channel && task.source == source && task.token != 0 {
                if result.len() > 1 {
                    result.push(',');
                }
                result.push_str(&index.to_string());
            }
        }
        result.push(']');
        result
    }

    pub(super) fn batch(&mut self) -> Option<String> {
        if self.snapshot() < 0 {
            return None;
        }
        let mut out = String::from(r#"{"events":["#);
        let mut rows = self.view.iter().map(|&index| self.tasks[index]).peekable();
        let mut comma = false;
        while let Some(task) = rows.next_if(|t| t.sequence != 0) {
            if !task.time.is_finite() || task.time < 0.0 {
                return None;
            }
            if comma {
                out.push(',');
            }
            comma = true;
            write!(
                out,
                r#"{{"sequence":{},"timeMs":{},"cancelled":{},"task":"#,
                task.sequence,
                task.time.floor(),
                task.cancelled
            )
            .ok()?;
            task.reference(&mut out)?;
            out.push('}');
        }
        out.push_str(r#"],"pending":["#);
        for (i, task) in rows.enumerate() {
            if i != 0 {
                out.push(',');
            }
            task.reference(&mut out)?;
        }
        out.push_str("]}");
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_indices_exclude_timers_and_distinguish_connection_occurrences() {
        let mut j = Journal::default();
        for (channel, index, kind) in [(1, 0, OPEN), (1, 1, MESSAGE), (2, 0, OPEN)] {
            j.declare(Task {
                channel,
                source: EVENTS,
                index,
                kind,
                token: 7,
                ..Task::default()
            });
        }
        j.timer(1, true, 7.0, 25.0);
        assert_eq!(j.claim(EVENTS, 7, 6.5), 1);
        assert_eq!(j.indices(EVENTS, 1), "[0,1]");
        assert_eq!(j.claim(EVENTS, 7, 8.0), 2);
        assert_eq!(j.indices(EVENTS, 2), "[2]");
        assert_eq!(j.claim(EVENTS, 7, 9.0), 0);
    }

    #[test]
    fn a_batch_keeps_pending_and_cancelled_clocks_separate_from_page_inputs() {
        let mut j = Journal::default();
        j.declare(Task {
            channel: 1,
            token: 2,
            source: FETCH,
            kind: RESPONSE,
            ..Task::default()
        });
        j.timer(1, false, 4.5, 2.0);
        assert!(j.finish(0, 1, 0, 4.8, true));
        assert_eq!(
            j.batch().as_deref(),
            Some(concat!(
                r#"{"events":[{"sequence":1,"timeMs":4,"cancelled":true,"task":{"source":"timeout","channel":1,"index":0,"kind":"tick","dueMs":6}}],"#,
                r#""pending":[{"source":"fetch","channel":1,"index":0,"kind":"response"}]}"#
            ))
        );
        j.through = j.sequence;
        assert_eq!(
            j.batch().as_deref(),
            Some(
                r#"{"events":[],"pending":[{"source":"fetch","channel":1,"index":0,"kind":"response"}]}"#
            )
        );
        j.invalid = true;
        assert_eq!(j.batch(), None);
    }

    #[test]
    fn invalid_numbers_cannot_reach_a_json_batch() {
        let mut j = Journal::default();
        assert_eq!(j.batch().as_deref(), Some(r#"{"events":[],"pending":[]}"#));
        j.timer(7, true, f64::INFINITY, 1.0);
        assert_eq!(j.batch(), None);
    }
}

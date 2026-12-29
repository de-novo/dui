//! Scheduled work is separate from the HTTP result and the visible tree.
//! References identify occurrences within one replay. No address, data or
//! executable handle belongs in the evidence.
pub mod order;
use super::Facts;
use order::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialOrd, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u32)]
pub enum Source {
    Fetch = FETCH,
    EventSource = EVENTS,
    WebSocket = SOCKET,
    Timeout = TIMEOUT,
    Interval = INTERVAL,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u32)]
pub enum Kind {
    Response = RESPONSE,
    Open = OPEN,
    Message = MESSAGE,
    Disconnect = DISCONNECT,
    Tick = TICK,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reference {
    pub source: Source,
    /// One-based declaration number or the timer handle in the live queue.
    pub channel: u32,
    pub index: u32,
    pub kind: Kind,
    /// Absent while the application has not opened this channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_ms: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    pub sequence: u32,
    pub time_ms: u64,
    pub cancelled: bool,
    pub task: Reference,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub events: Vec<Event>,
    pub pending: Vec<Reference>,
}

type Id = (Source, u32, u32);
impl Reference {
    fn id(&self) -> Id {
        (self.source, self.channel, self.index)
    }
    pub fn timer(&self) -> bool {
        matches!(self.source, Source::Timeout | Source::Interval)
    }
    fn agrees(&self, other: &Self) -> bool {
        self.kind == other.kind && self.due_ms.is_none_or(|d| Some(d) == other.due_ms)
    }
}

const INVALID: &str = "inconsistent scheduled deliveries";
#[derive(Clone, Default)]
struct Progress {
    next: u32,
    kind: u32,
    cancelled: bool,
    deadline: Option<u64>,
}
impl Progress {
    fn accept(&mut self, r: &Reference, cancelled: bool) -> Result<(), &'static str> {
        if r.channel == 0
            || (!r.timer() && r.channel as usize > CHANNELS)
            || r.index != self.next
            || !accepts(r.source as u32, self.kind, r.kind as u32)
            || (self.cancelled && !cancelled)
            || (self.next != 0 && self.deadline.is_some() != r.due_ms.is_some())
            || r.due_ms < self.deadline
            || (r.timer() && (r.due_ms.is_none() || self.cancelled))
        {
            return Err(INVALID);
        }
        self.next += 1;
        self.kind = r.kind as u32;
        self.cancelled = cancelled;
        self.deadline = r.due_ms;
        Ok(())
    }
}

/// Check the whole prefix. Once a task is offered, later boundaries must
/// retain it or complete it exactly once, even if the HTML is unchanged.
pub(super) fn validate(pages: &[Facts]) -> Result<(), &'static str> {
    let enabled = pages.first().is_some_and(|p| p.deliveries.is_some());
    let mut previous: BTreeMap<Id, &Reference> = BTreeMap::new();
    let mut progress: BTreeMap<(Source, u32), Progress> = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut sequence = 0;
    let mut time = 0;
    for (visit, page) in pages.iter().enumerate() {
        if page.deliveries.is_some() != enabled {
            return Err(INVALID);
        }
        let Some(batch) = &page.deliveries else {
            continue;
        };
        if batch.events.len() + batch.pending.len() + sequence > RECORDS {
            return Err(INVALID);
        }
        let mut retained = BTreeSet::new();
        let mut declared = 0;
        let mut check = |r: &Reference| {
            // Timer handles and scheduled connections are independent. Within
            // each namespace, a number identifies just one source for the run.
            let source = sources.entry((r.timer(), r.channel)).or_insert(r.source);
            if *source != r.source {
                return Err(INVALID);
            }
            if !r.timer() {
                declared += 1;
                if declared > EVENTS_MAX {
                    return Err(INVALID);
                }
            }
            if let Some(old) = previous.get(&r.id()) {
                if !old.agrees(r) {
                    return Err(INVALID);
                }
                retained.insert(r.id());
            } else if visit > 0 && !r.timer() {
                return Err(INVALID);
            }
            Ok(())
        };
        for event in &batch.events {
            let r = &event.task;
            check(r)?;
            sequence += 1;
            if event.sequence as usize != sequence
                || !(time..=page.time_ms).contains(&event.time_ms)
                || r.due_ms.is_none_or(|due| {
                    if event.cancelled {
                        event.time_ms > due
                    } else {
                        event.time_ms != due
                    }
                })
            {
                return Err(INVALID);
            }
            progress
                .entry((r.source, r.channel))
                .or_default()
                .accept(r, event.cancelled)?;
            time = event.time_ms;
        }
        let mut queued = progress.clone();
        let mut pending = BTreeMap::new();
        let mut intervals = BTreeSet::new();
        for r in &batch.pending {
            check(r)?;
            if r.due_ms.is_some_and(|due| due < page.time_ms)
                || (r.source == Source::Interval && !intervals.insert(r.channel))
            {
                return Err(INVALID);
            }
            queued
                .entry((r.source, r.channel))
                .or_default()
                .accept(r, false)?;
            if pending.insert(r.id(), r).is_some() {
                return Err(INVALID);
            }
        }
        // The runtime queues the next tick before invoking an interval.
        // A callback that stops it leaves a cancellation in the journal.
        if retained.len() != previous.len()
            || progress.iter().any(|(&(source, channel), state)| {
                source == Source::Interval && !state.cancelled && !intervals.contains(&channel)
            })
        {
            return Err(INVALID);
        }
        time = page.time_ms;
        previous = pending;
    }
    Ok(())
}

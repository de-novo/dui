//! Explicit application input. The replay report receives only references.
//! Existing resource policy decides whether a fetch has an answer.
use dui_core::state_machine::recorded::{
    Trace,
    delivery::{Kind, Source, order},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "invalid execution.schedule";
const MISMATCH: &str = "schedule does not match the observed deliveries";

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "kebab-case", deny_unknown_fields)]
enum Channel {
    Fetch {
        path: String,
        #[serde(rename = "delayMs")]
        delay_ms: u32,
    },
    EventSource {
        path: String,
        events: Vec<Signal>,
    },
    WebSocket {
        path: String,
        events: Vec<Signal>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Signal {
    Open {
        #[serde(rename = "delayMs")]
        delay_ms: u32,
    },
    Message {
        #[serde(rename = "delayMs")]
        delay_ms: u32,
        data: String,
    },
    Disconnect {
        #[serde(rename = "delayMs")]
        delay_ms: u32,
    },
}
type Row = (Kind, u32, Option<String>);

fn signals(entries: Vec<Signal>) -> Vec<Row> {
    entries
        .into_iter()
        .map(|entry| match entry {
            Signal::Open { delay_ms } => (Kind::Open, delay_ms, None),
            Signal::Message { delay_ms, data } => (Kind::Message, delay_ms, Some(data)),
            Signal::Disconnect { delay_ms } => (Kind::Disconnect, delay_ms, None),
        })
        .collect()
}

pub(crate) fn prepare(raw: &Value) -> Result<Value, &'static str> {
    if !raw
        .as_array()
        .is_some_and(|v| (1..=order::CHANNELS).contains(&v.len()))
        || serde_json::to_vec(raw).map_err(|_| INVALID)?.len() > 64 * 1024
    {
        return Err(INVALID);
    }
    let channels = Vec::<Channel>::deserialize(raw).map_err(|_| INVALID)?;
    let mut paths = Vec::<String>::new();
    let mut tasks = Vec::new();
    for (slot, channel) in channels.into_iter().enumerate() {
        let (path, source, events) = match channel {
            Channel::Fetch { path, delay_ms } => {
                (path, Source::Fetch, vec![(Kind::Response, delay_ms, None)])
            }
            Channel::EventSource { path, events } => (path, Source::EventSource, signals(events)),
            Channel::WebSocket { path, events } => (path, Source::WebSocket, signals(events)),
        };
        if !super::variants::exact_path(&path)
            || events.is_empty()
            || tasks.len() + events.len() > order::EVENTS_MAX
        {
            return Err(INVALID);
        }
        let token = if let Some(index) = paths.iter().position(|p| *p == path) {
            index + 1
        } else {
            paths.push(path);
            paths.len()
        };
        let mut previous = 0;
        let mut last = 0;
        for (index, (kind, delay, data)) in events.into_iter().enumerate() {
            if delay < last
                || delay > order::HORIZON
                || !order::accepts(source as u32, previous, kind as u32)
                || data.as_ref().is_some_and(|s| s.len() > 4096)
            {
                return Err(INVALID);
            }
            // Resolve transport state here. The host only constructs the
            // appropriate object in the document's realm at the deadline.
            let (signal, state) = match kind {
                Kind::Open => ("open", 1),
                Kind::Message => ("message", 1),
                Kind::Disconnect if source == Source::WebSocket => ("close", 3),
                Kind::Disconnect => ("error", 0),
                Kind::Response => ("response", 0),
                Kind::Tick => return Err(INVALID),
            };
            tasks.push(json!({
                "channel":slot+1, "token":token, "index":index, "source":source as u32,
                "kind":kind as u32, "delay":delay, "data":data, "signal":signal, "state":state
            }));
            previous = kind as u32;
            last = delay;
        }
    }
    Ok(json!({"paths":paths,"tasks":tasks,
        "sources":[null,Source::Fetch,Source::EventSource,Source::WebSocket,Source::Timeout,Source::Interval],
        "kinds":[null,Kind::Response,Kind::Open,Kind::Message,Kind::Disconnect,Kind::Tick]}))
}

/// Require a reference for every declared task, including unused inputs.
/// Reconcile the offsets against the same opening time for the entire stream.
pub(crate) fn verify(schedule: Option<&Value>, trace: &Trace) -> Result<(), &'static str> {
    let tasks = schedule
        .map(|s| s["tasks"].as_array().ok_or(INVALID))
        .transpose()?;
    let mut starts = BTreeMap::new();
    let mut finished = BTreeSet::new();
    let mut previous_time = 0;
    for page in &trace.pages {
        let Some(batch) = &page.deliveries else {
            if tasks.is_some() {
                return Err(MISMATCH);
            }
            continue;
        };
        let declared = tasks.ok_or(MISMATCH)?;
        let mut seen = finished.clone();
        for (r, completed_at) in batch
            .events
            .iter()
            .map(|e| (&e.task, Some(e.time_ms)))
            .chain(batch.pending.iter().map(|r| (r, None)))
        {
            if r.timer() {
                continue;
            }
            let key = (r.channel, r.index);
            let input = declared
                .iter()
                .find(|v| v["channel"] == key.0 && v["index"] == key.1)
                .ok_or(MISMATCH)?;
            if input["source"] != r.source as u32
                || input["kind"] != r.kind as u32
                || !seen.insert(key)
            {
                return Err(MISMATCH);
            }
            if let Some(due) = r.due_ms {
                let start = due
                    .checked_sub(input["delay"].as_u64().ok_or(MISMATCH)?)
                    .ok_or(MISMATCH)?;
                // A new claim belongs to this visit. Later signals can
                // still refer to a connection from an earlier visit.
                let consistent = match starts.insert(r.channel, start) {
                    Some(opened) => opened == start,
                    None => start >= previous_time,
                };
                if !consistent || start > completed_at.unwrap_or(page.time_ms) {
                    return Err(MISMATCH);
                }
            } else if starts.contains_key(&r.channel) {
                return Err(MISMATCH);
            }
            if completed_at.is_some() {
                finished.insert(key);
            }
        }
        if seen.len() != declared.len() {
            return Err(MISMATCH);
        }
        previous_time = page.time_ms;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fetch_must_start_between_its_last_unclaimed_visit_and_its_abort() {
        let plan = prepare(&json!([{"source":"fetch","path":"/request","delayMs":10}]))
            .expect("declared answer");
        let check = |due| {
            let task = json!({"source":"fetch","channel":1,"index":0,"kind":"response"});
            let mut cancelled = task.clone();
            cancelled["dueMs"] = json!(due);
            let page = |time, events: Value, pending: Value| {
                json!({
                    "markupSha256":"a".repeat(64),"timeMs":time,"controls":[],
                    "omittedControls":0,"requests":[],"deliveries":{"events":events,"pending":pending}
                })
            };
            let trace = Trace::deserialize(json!({"pages":[
                page(5, json!([]), json!([task])),
                page(20, json!([{"sequence":1,"timeMs":8,"cancelled":true,"task":cancelled}]), json!([]))
            ]})).expect("deliveries");
            verify(Some(&plan), &trace)
        };
        assert_eq!(check(14), Err(MISMATCH));
        assert_eq!(check(15), Ok(()));
        assert_eq!(check(18), Ok(()));
        assert_eq!(check(19), Err(MISMATCH));
    }

    #[test]
    fn reject_bad_orders_addresses_payloads_and_bounds() {
        let valid = json!({"source":"event-source","path":"/feed","events":[
          {"kind":"open","delayMs":2},{"kind":"message","delayMs":4,"data":"demo"},
          {"kind":"disconnect","delayMs":6},{"kind":"open","delayMs":8}]});
        assert!(prepare(&json!([valid])).is_ok());
        for (field, value) in [
            ("/path", json!("//other.test/live")),
            ("/path", json!("/feed?key=x")),
            ("/source", json!("web-socket")),
            ("/source", json!("server-update")),
            ("/events/0/delayMs", json!(7)),
            ("/events/3/delayMs", json!(10001)),
            ("/events/1/data", json!("x".repeat(4097))),
            ("/events/1", json!({"kind":"message","delayMs":5})),
        ] {
            let mut wrong = valid.clone();
            *wrong.pointer_mut(field).expect("existing field") = value;
            assert!(prepare(&json!([wrong])).is_err(), "{field}");
        }
        assert!(prepare(&json!([])).is_err());
        assert!(prepare(&json!(vec![valid; 17])).is_err());
    }
}

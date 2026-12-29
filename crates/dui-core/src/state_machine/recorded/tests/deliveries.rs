use super::super::delivery::{Batch, Event, Kind, Reference, Source, validate};
use super::sample;

fn pending(source: Source, index: u32, kind: Kind, due_ms: Option<u64>) -> Reference {
    Reference {
        source,
        channel: 1,
        index,
        kind,
        due_ms,
    }
}

#[test]
fn a_connection_opens_all_its_deadlines_together() {
    let mut page = sample().pages.remove(0);
    let first = pending(Source::EventSource, 0, Kind::Open, None);
    let message = pending(Source::EventSource, 1, Kind::Message, Some(20));
    page.deliveries = Some(Batch {
        events: vec![],
        pending: vec![first, message],
    });
    let check = |page: &_| validate(std::slice::from_ref(page));
    assert!(check(&page).is_err());
    page.deliveries.as_mut().expect("queue").pending[0].due_ms = Some(12);
    assert!(check(&page).is_ok());
    page.deliveries.as_mut().expect("queue").pending[0].due_ms = Some(11);
    assert!(check(&page).is_err());
}

#[test]
fn a_channel_cannot_switch_transports_but_a_timer_has_its_own_namespace() {
    let mut page = sample().pages.remove(0);
    let stream = pending(Source::WebSocket, 0, Kind::Open, None);
    let fetch = pending(Source::Fetch, 0, Kind::Response, None);
    page.deliveries = Some(Batch {
        events: vec![],
        pending: vec![stream, fetch],
    });
    assert!(validate(std::slice::from_ref(&page)).is_err());
    page.deliveries.as_mut().expect("queue").pending[1] =
        pending(Source::Timeout, 0, Kind::Tick, Some(15));
    assert!(validate(&[page]).is_ok());
}

#[test]
fn an_interval_keeps_exactly_one_successor_until_cancelled() {
    let mut page = sample().pages.remove(0);
    let tick = |i| pending(Source::Interval, i, Kind::Tick, Some(12 + 5 * u64::from(i)));
    let event = Event {
        sequence: 1,
        time_ms: 12,
        cancelled: false,
        task: tick(0),
    };
    page.deliveries = Some(Batch {
        events: vec![event],
        pending: vec![],
    });
    let check = |page: &_| validate(std::slice::from_ref(page));
    assert!(check(&page).is_err());
    page.deliveries
        .as_mut()
        .expect("queue")
        .pending
        .push(tick(1));
    assert!(check(&page).is_ok());
    page.deliveries
        .as_mut()
        .expect("queue")
        .pending
        .push(tick(2));
    assert!(check(&page).is_err());
    let batch = page.deliveries.as_mut().expect("queue");
    batch.pending.clear();
    batch.events.push(Event {
        sequence: 2,
        time_ms: 12,
        cancelled: true,
        task: tick(1),
    });
    assert!(check(&page).is_ok());
}

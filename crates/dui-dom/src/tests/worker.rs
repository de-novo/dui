//! The scope of a `Worker`, and an event that the host takes to one listener after the other.
use super::*;
use events::{begin_delivery, end_delivery, next_listener};

const FIRST: u32 = 1500;
fn scope() {
    use_host(&Page);
    open_worker().expect("a scope");
    calls();
}
fn message() -> u32 {
    new("MessageEvent", &["message".into(), Value::Undefined])
}

#[test]
fn a_scope_has_no_document_and_gives_its_objects_numbers_of_their_own() {
    scope();
    let target = new("EventTarget", &[]);
    assert_eq!(target, FIXED);
    listen(target, "message", FIRST, Value::Undefined);
    call(target, "dispatchEvent", &[Value::Object(message())]).expect("an event");
    assert_eq!(calls(), "1500:message");
    // A collection has no document to follow.
    dom(|dom| dom.part(&[target]));
    dom(|dom| dom.end(&[target]));
    assert_eq!(dom(|dom| dom.interface(target)), "EventTarget");
}

#[test]
fn the_host_takes_an_event_to_one_listener_after_the_other() {
    scope();
    listen(WINDOW, "message", FIRST, Value::Undefined);
    listen(WINDOW, "message", FIRST + 1, Value::Held(OPTIONS));
    listen(WINDOW, "message", FIRST + 2, Value::Bool(true));
    listen(WINDOW, "message", FIRST + 3, Value::Undefined);
    let event = message();
    begin_delivery(WINDOW, event).expect("a delivery");
    assert!(begin_delivery(WINDOW, message()).is_err());
    assert_eq!(next_listener(), Ok(true));
    assert_eq!(calls(), "1502:message", "the capturing one is first");
    // What runs between two listeners counts for the next one.
    dom(|dom| dom.part(&[]));
    dom(|dom| dom.end(&[]));
    let gone = ["message".into(), Value::Held(FIRST + 3), Value::Undefined];
    call(WINDOW, "removeEventListener", &gone).expect("a listener less");
    assert_eq!(get(event, "eventPhase"), Value::Number(2.0));
    assert_eq!(get(event, "isTrusted"), Value::Bool(true));
    assert_eq!(next_listener(), Ok(true));
    assert_eq!(next_listener(), Ok(true));
    assert_eq!(next_listener(), Ok(false));
    assert_eq!(calls(), "1500:message 1501:message");
    assert_eq!(end_delivery(), Ok(true));
    assert_eq!(get(event, "eventPhase"), Value::Number(0.0));
    // The second one listened once.
    begin_delivery(WINDOW, event).expect("a delivery");
    while next_listener() == Ok(true) {}
    end_delivery().expect("the end");
    assert_eq!(calls(), "1502:message 1500:message");
    // A microtask after the first one stops it for the others.
    begin_delivery(WINDOW, event).expect("a delivery");
    assert_eq!(next_listener(), Ok(true));
    call(event, "stopImmediatePropagation", &[]).expect("a stop");
    assert_eq!(next_listener(), Ok(false));
    end_delivery().expect("the end");
    assert_eq!(calls(), "1502:message");
}

#[test]
fn a_listener_that_throws_or_cancels_does_not_end_the_delivery() {
    scope();
    for function in [THROWS, PREVENTS, FIRST] {
        listen(WINDOW, "error", function, Value::Undefined);
    }
    let event = new("ErrorEvent", &["error".into(), Value::Held(OPTIONS)]);
    begin_delivery(WINDOW, event).expect("a delivery");
    assert_eq!(next_listener(), Err(THROWN.into()));
    while next_listener() == Ok(true) {}
    assert_eq!(end_delivery(), Ok(false));
    assert!(!calls().contains("reported"), "the host has the error");
}

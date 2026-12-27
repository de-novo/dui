//! Observe detached targets and bounded microtask checkpoints without timers.
use crate::{get, json_value, record};
use js_sys::{Array, Function, Promise};
use serde_json::{Map, Value, json};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, AddEventListenerOptions, Document, Event, EventInit, EventTarget,
    MutationObserver, MutationObserverInit, MutationRecord,
};

type Observation = Result<Value, JsValue>;
type Log = Rc<RefCell<Vec<Value>>>;

pub async fn run(cases: &mut Map<String, Value>) {
    let mut observe = |id: &str, api: &str, test: fn() -> Observation| {
        let result = get(&js_sys::global(), api).and_then(|binding| {
            if binding.is_undefined() {
                Ok(json!({"unavailable": api}))
            } else {
                test()
            }
        });
        record(cases, id, result);
    };
    observe("event.cancel-bubble", "Event", cancel_bubble);
    observe("event.once-removal", "EventTarget", once_removal);
    observe("event.abort-listener", "AbortController", abort_listener);
    record(
        cases,
        "observer.attributes-order",
        attributes_order(false).await,
    );
    record(
        cases,
        "observer.after-unrelated-mutation",
        attributes_order(true).await,
    );
    record(cases, "promise.microtask-order", microtask_order().await);
}

fn document() -> Result<Document, JsValue> {
    get(&js_sys::global(), "document")?.dyn_into()
}

fn step(log: &Log, name: &'static str) -> Closure<dyn FnMut(JsValue)> {
    let log = log.clone();
    Closure::new(move |_| log.borrow_mut().push(json!(name)))
}

fn cancel_bubble() -> Observation {
    let document = document()?;
    let parent = document.create_element("div")?;
    let child = document.create_element("span")?;
    parent.append_child(&child)?;
    let phases = Log::default();
    let listener = |cancel: bool| {
        let phases = phases.clone();
        Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            phases.borrow_mut().push(json!(event.event_phase()));
            if cancel {
                event.prevent_default();
            }
        })
    };
    let outer = listener(false);
    let inner = listener(true);
    parent.add_event_listener_with_callback_and_bool(
        "probe",
        outer.as_ref().unchecked_ref(),
        true,
    )?;
    child.add_event_listener_with_callback("probe", inner.as_ref().unchecked_ref())?;
    parent.add_event_listener_with_callback("probe", outer.as_ref().unchecked_ref())?;
    let options = EventInit::new();
    options.set_bubbles(true);
    options.set_cancelable(true);
    let event = Event::new_with_event_init_dict("probe", &options)?;
    let dispatched = child.dispatch_event(&event)?;
    Ok(json!([
        *phases.borrow(),
        dispatched,
        event.default_prevented(),
        event.current_target().is_none()
    ]))
}

fn once_removal() -> Observation {
    let target = EventTarget::new()?;
    let log = Log::default();
    let later = step(&log, "later");
    let persistent = step(&log, "persistent");
    let removal_error = Rc::new(RefCell::new(None));
    let once = {
        let target = target.clone();
        let later = later.as_ref().unchecked_ref::<Function>().clone();
        let log = log.clone();
        let error = removal_error.clone();
        Closure::<dyn FnMut()>::new(move || {
            log.borrow_mut().push(json!("once"));
            if let Err(e) = target.remove_event_listener_with_callback("probe", &later) {
                *error.borrow_mut() = Some(e);
            }
        })
    };
    let options = AddEventListenerOptions::new();
    options.set_once(true);
    target.add_event_listener_with_callback_and_add_event_listener_options(
        "probe",
        once.as_ref().unchecked_ref(),
        &options,
    )?;
    target.add_event_listener_with_callback("probe", later.as_ref().unchecked_ref())?;
    target.add_event_listener_with_callback("probe", persistent.as_ref().unchecked_ref())?;
    target.dispatch_event(&Event::new("probe")?)?;
    target.dispatch_event(&Event::new("probe")?)?;
    if let Some(e) = removal_error.take() {
        return Err(e);
    }
    Ok(json!(*log.borrow()))
}

fn abort_listener() -> Observation {
    let controller = AbortController::new()?;
    let signal = controller.signal();
    let target = EventTarget::new()?;
    let log = Log::default();
    let probe = step(&log, "probe");
    let abort = step(&log, "abort");
    let options = AddEventListenerOptions::new();
    options.set_signal(&signal);
    target.add_event_listener_with_callback_and_add_event_listener_options(
        "probe",
        probe.as_ref().unchecked_ref(),
        &options,
    )?;
    signal.add_event_listener_with_callback("abort", abort.as_ref().unchecked_ref())?;
    target.dispatch_event(&Event::new("probe")?)?;
    controller.abort_with_reason(&"first".into());
    controller.abort_with_reason(&"second".into());
    target.dispatch_event(&Event::new("probe")?)?;
    Ok(json!([
        *log.borrow(),
        signal.aborted(),
        json_value(&signal.reason())?
    ]))
}

async fn attributes_order(unrelated_mutation: bool) -> Observation {
    if get(&js_sys::global(), "MutationObserver")?.is_undefined() {
        return Ok(json!({"unavailable": "MutationObserver"}));
    }
    // Let pending observer notifications from earlier cases run. Only the
    // second variant mutates an unobserved node before queuing "before".
    JsFuture::from(Promise::resolve(&JsValue::UNDEFINED)).await?;
    let document = document()?;
    if unrelated_mutation {
        document
            .create_element("span")?
            .set_attribute("data-y", "1")?;
    }
    let element = document.create_element("div")?;
    let log = Log::default();
    let callback = {
        let log = log.clone();
        Closure::<dyn FnMut(Array)>::new(move |records: Array| {
            let batch = records
                .iter()
                .map(|value| {
                    let record: MutationRecord = value.unchecked_into();
                    json!([record.attribute_name(), record.old_value()])
                })
                .collect();
            log.borrow_mut().push(Value::Array(batch));
        })
    };
    let observer = MutationObserver::new(callback.as_ref().unchecked_ref())?;
    let options = MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_old_value(true);
    observer.observe_with_options(&element, &options)?;
    let before = step(&log, "before");
    let after = step(&log, "after");
    let ready = Promise::resolve(&JsValue::UNDEFINED);
    let _before = ready.then(&before);
    let changed = element
        .set_attribute("data-x", "1")
        .and_then(|()| element.set_attribute("data-x", "2"));
    let settled = JsFuture::from(ready.then(&after)).await;
    let pending = observer.take_records().length();
    observer.disconnect();
    changed?;
    settled?;
    Ok(json!([*log.borrow(), pending]))
}

async fn microtask_order() -> Observation {
    let global = js_sys::global();
    if !get(&global, "queueMicrotask")?.is_function() {
        return Ok(json!({"unavailable": "queueMicrotask"}));
    }
    let window: web_sys::Window = global.unchecked_into();
    let log = Log::default();
    let first = {
        let window = window.clone();
        let nested = step(&log, "nested");
        let log = log.clone();
        Closure::<dyn FnMut(JsValue)>::new(move |_| {
            log.borrow_mut().push(json!("promise"));
            window.queue_microtask(nested.as_ref().unchecked_ref());
        })
    };
    let queued = step(&log, "queued");
    let continuation = step(&log, "await");
    let ready = Promise::resolve(&JsValue::UNDEFINED);
    let _first = ready.then(&first);
    window.queue_microtask(queued.as_ref().unchecked_ref());
    // Schedule the JS continuation directly. Polling a Rust future here would
    // introduce an extra microtask before the measured continuation.
    JsFuture::from(ready.then(&continuation)).await?;
    Ok(json!(*log.borrow()))
}

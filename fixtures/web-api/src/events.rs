//! Observe detached targets and bounded microtask checkpoints without timers.
use crate::{binding, call, construct, get, json_value, record, set};
use js_sys::{Object, global};
use serde_json::{Map, Value, json};
use std::{
    cell::RefCell,
    future::poll_fn,
    rc::Rc,
    task::{Poll, Waker},
};
use wasm_bindgen::{JsValue, closure::Closure};

type Observation = Result<Value, JsValue>;
type Log = Rc<RefCell<Vec<Observation>>>;

pub async fn run(cases: &mut Map<String, Value>) {
    record(cases, "event.cancel-bubble", cancel_bubble());
    record(cases, "event.once-removal", once_removal());
    record(cases, "event.abort-listener", abort_listener());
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

// The host may retain listeners after an operation throws. Give JS ownership
// of each callback, and keep errors in the case that registered it.
fn callback(log: &Log, observe: impl Fn(JsValue) -> Observation + 'static) -> JsValue {
    let log = log.clone();
    Closure::<dyn Fn(JsValue)>::new(move |arg| {
        let entry = observe(arg);
        log.borrow_mut().push(entry);
    })
    .into_js_value()
}

fn step(log: &Log, name: &'static str) -> JsValue {
    callback(log, move |_| Ok(json!(name)))
}

fn entries(log: &Log) -> Observation {
    log.take()
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

fn listen(target: &JsValue, name: &str, handler: JsValue, options: JsValue) -> Result<(), JsValue> {
    call(target, "addEventListener", &[name.into(), handler, options])?;
    Ok(())
}

fn dispatch(target: &JsValue) -> Result<JsValue, JsValue> {
    call(
        target,
        "dispatchEvent",
        &[construct("Event", &["probe".into()])?],
    )
}

fn cancel_bubble() -> Observation {
    let document = get(&global(), "document")?;
    let parent = call(&document, "createElement", &["div".into()])?;
    let child = call(&document, "createElement", &["span".into()])?;
    call(&parent, "appendChild", std::slice::from_ref(&child))?;
    let phases = Log::default();
    let outer = callback(&phases, |event| json_value(&get(&event, "eventPhase")?));
    let inner = callback(&phases, |event| {
        let phase = get(&event, "eventPhase")?;
        call(&event, "preventDefault", &[])?;
        json_value(&phase)
    });
    listen(&parent, "probe", outer.clone(), JsValue::TRUE)?;
    listen(&child, "probe", inner, JsValue::UNDEFINED)?;
    listen(&parent, "probe", outer, JsValue::UNDEFINED)?;
    let options = Object::new();
    set(&options, "bubbles", &JsValue::TRUE)?;
    set(&options, "cancelable", &JsValue::TRUE)?;
    let event = construct("Event", &["probe".into(), options.into()])?;
    let dispatched = call(&child, "dispatchEvent", std::slice::from_ref(&event))?;
    let current = get(&event, "currentTarget")?;
    // The probe checks strict equality with null. Preserve a missing getter.
    let cleared = if current.is_undefined() {
        json_value(&current)?
    } else {
        json!(current.is_null())
    };
    Ok(json!([
        entries(&phases)?,
        json_value(&dispatched)?,
        json_value(&get(&event, "defaultPrevented")?)?,
        cleared
    ]))
}

fn once_removal() -> Observation {
    let target = construct("EventTarget", &[])?;
    let log = Log::default();
    let later = step(&log, "later");
    let once = {
        let later = later.clone();
        callback(&log, move |event| {
            let current = get(&event, "currentTarget")?;
            call(
                &current,
                "removeEventListener",
                &["probe".into(), later.clone()],
            )?;
            Ok(json!("once"))
        })
    };
    let options = Object::new();
    set(&options, "once", &JsValue::TRUE)?;
    listen(&target, "probe", once, options.into())?;
    listen(&target, "probe", later, JsValue::UNDEFINED)?;
    listen(
        &target,
        "probe",
        step(&log, "persistent"),
        JsValue::UNDEFINED,
    )?;
    dispatch(&target)?;
    dispatch(&target)?;
    entries(&log)
}

fn abort_listener() -> Observation {
    let controller = construct("AbortController", &[])?;
    let signal = get(&controller, "signal")?;
    let target = construct("EventTarget", &[])?;
    let log = Log::default();
    let options = Object::new();
    set(&options, "signal", &signal)?;
    listen(&target, "probe", step(&log, "probe"), options.into())?;
    listen(&signal, "abort", step(&log, "abort"), JsValue::UNDEFINED)?;
    dispatch(&target)?;
    call(&controller, "abort", &["first".into()])?;
    call(&controller, "abort", &["second".into()])?;
    dispatch(&target)?;
    Ok(json!([
        entries(&log)?,
        json_value(&get(&signal, "aborted")?)?,
        json_value(&get(&signal, "reason")?)?
    ]))
}

fn resolved() -> Result<JsValue, JsValue> {
    call(&get(&global(), "Promise")?, "resolve", &[])
}

// JsFuture assumes an intact Promise.then. Here the method is itself under
// test, so catch failures during registration as well as promise rejection.
async fn checkpoint(promise: &JsValue) -> Result<(), JsValue> {
    let state = Rc::new(RefCell::new((None, None::<Waker>)));
    let notify = |rejected: bool| {
        let state = state.clone();
        Closure::<dyn Fn(JsValue)>::new(move |value| {
            let wake = {
                let mut state = state.borrow_mut();
                state.0 = Some(if rejected { Err(value) } else { Ok(()) });
                state.1.take()
            };
            if let Some(waker) = wake {
                waker.wake()
            }
        })
        .into_js_value()
    };
    call(promise, "then", &[notify(false), notify(true)])?;
    poll_fn(|cx| {
        let mut state = state.borrow_mut();
        if let Some(result) = state.0.take() {
            Poll::Ready(result)
        } else {
            state.1 = Some(cx.waker().clone());
            Poll::Pending
        }
    })
    .await
}

fn record_count(records: &JsValue) -> Observation {
    let array = get(&global(), "Array")?;
    if call(&array, "isArray", std::slice::from_ref(records))? != JsValue::TRUE {
        // A numeric zero or an object with length 0 is not an empty sequence.
        let actual = if records.is_object() {
            json!("non-array object")
        } else {
            json_value(records)?
        };
        return Ok(json!({"invalidRecords":actual}));
    }
    json_value(&get(records, "length")?)
}

fn mutation_batch(records: JsValue) -> Observation {
    let length = record_count(&records)?;
    // Only two writes occur. A malformed callback must never cause an
    // unbounded traversal or look like an empty batch.
    let Some(n @ 0..=2) = length.as_u64() else {
        return Ok(json!({"unexpectedLength": length}));
    };
    let mut batch = Vec::new();
    for i in 0..n {
        let item = get(&records, &i.to_string())?;
        batch.push(json!([
            json_value(&get(&item, "attributeName")?)?,
            json_value(&get(&item, "oldValue")?)?
        ]));
    }
    Ok(Value::Array(batch))
}

async fn attributes_order(unrelated_mutation: bool) -> Observation {
    // Isolate pending notifications from previous cases before either variant.
    checkpoint(&resolved()?).await?;
    let document = get(&global(), "document")?;
    if unrelated_mutation {
        let other = call(&document, "createElement", &["span".into()])?;
        call(&other, "setAttribute", &["data-y".into(), "1".into()])?;
    }
    let element = call(&document, "createElement", &["div".into()])?;
    let log = Log::default();
    let observer = construct("MutationObserver", &[callback(&log, mutation_batch)])?;
    binding(&observer, "disconnect")?;
    binding(&observer, "takeRecords")?;
    let options = Object::new();
    set(&options, "attributes", &JsValue::TRUE)?;
    set(&options, "attributeOldValue", &JsValue::TRUE)?;
    let result: Observation = async {
        call(&observer, "observe", &[element.clone(), options.into()])?;
        let ready = resolved()?;
        call(&ready, "then", &[step(&log, "before")])?;
        call(&element, "setAttribute", &["data-x".into(), "1".into()])?;
        call(&element, "setAttribute", &["data-x".into(), "2".into()])?;
        let after = call(&ready, "then", &[step(&log, "after")])?;
        checkpoint(&after).await?;
        let pending = call(&observer, "takeRecords", &[])?;
        Ok(json!([entries(&log)?, record_count(&pending)?]))
    }
    .await;
    let disconnected = call(&observer, "disconnect", &[]);
    let observation = result?;
    disconnected?;
    Ok(observation)
}

async fn microtask_order() -> Observation {
    binding(&global(), "queueMicrotask")?;
    let log = Log::default();
    let nested = step(&log, "nested");
    let first = callback(&log, move |_| {
        call(&global(), "queueMicrotask", std::slice::from_ref(&nested))?;
        Ok(json!("promise"))
    });
    let ready = resolved()?;
    call(&ready, "then", &[first])?;
    call(&global(), "queueMicrotask", &[step(&log, "queued")])?;
    // Count the JS continuation before the Rust executor polls this task.
    let continuation = call(&ready, "then", &[step(&log, "await")])?;
    checkpoint(&continuation).await?;
    entries(&log)
}

//! Observe detached targets and isolate the microtask queue between probes.
use crate::{binding, call, construct, element, get, json_value, object, record, set};
use js_sys::{Object, global};
use serde_json::{Map, Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::{JsValue, closure::Closure};

type Observation = Result<Value, JsValue>;
type Log = Rc<RefCell<Vec<Observation>>>;

type Status = Result<(), JsValue>;
type Cases = Map<String, Value>;

pub fn run(mut cases: Cases, emit: impl Fn(&Cases) -> Status + 'static) -> Status {
    record(&mut cases, "event.cancel-bubble", cancel_bubble());
    record(&mut cases, "event.once-removal", once_removal());
    record(&mut cases, "event.abort-listener", abort_listener());
    // No scheduler can guarantee that a callback will run. Commit the
    // independent results before handing control to the APIs under test.
    // Missing checkpoints stay explicit even if every fallback is silent.
    let snapshot = move |cases: &Cases| {
        let mut report = cases.clone();
        for id in [
            "observer.attributes-order",
            "observer.after-unrelated-mutation",
            "promise.microtask-order",
        ] {
            report
                .entry(id)
                .or_insert_with(|| json!({"unavailable":"async checkpoint not delivered"}));
        }
        emit(&report)
    };
    snapshot(&cases)?;
    attributes_order(false, move |clean| {
        record(&mut cases, "observer.attributes-order", clean);
        snapshot(&cases)?;
        attributes_order(true, move |primed| {
            record(&mut cases, "observer.after-unrelated-mutation", primed);
            snapshot(&cases)?;
            let log = Log::default();
            checkpoint(microtask_order(&log), move |settled| {
                record(
                    &mut cases,
                    "promise.microtask-order",
                    settled.and_then(|()| entries(&log)),
                );
                snapshot(&cases)
            })
        })
    })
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
    let parent = element(&document, "div")?;
    let child = element(&document, "span")?;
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
    let promise = binding(&global(), "Promise")?;
    object("Promise.resolve", call(&promise, "resolve", &[])?)
}

// This branch observes the same promise as the final checkpoint. Handle a
// rejection on both branches so it cannot escape as a page-level error.
fn before(ready: &JsValue, handler: JsValue) -> Status {
    let ignore = Closure::<dyn Fn(JsValue)>::new(|_| {}).into_js_value();
    object("Promise.then", call(ready, "then", &[handler, ignore])?)?;
    Ok(())
}

fn blocked(reason: &str) -> Status {
    let missing = Object::new();
    set(&missing, "unavailable", &reason.into())?;
    Err(missing.into())
}

// Keep the handoff outside wasm-bindgen-futures. Its task driver itself uses
// queueMicrotask or Promise.resolve. A broken scheduler cannot drive its own
// error handler. JS owns the callbacks, but only the first one may resume.
fn checkpoint(
    promise: Result<JsValue, JsValue>,
    next: impl FnOnce(Status) -> Status + 'static,
) -> Status {
    let promise = match promise.and_then(|p| object("Promise.then", p)) {
        Ok(p) => p,
        Err(error) => return next(Err(error)),
    };
    let pending = Rc::new(RefCell::new(Some(next)));
    let timer = Rc::new(Cell::new(None));
    let finish = {
        let pending = pending.clone();
        let timer = timer.clone();
        move |result| {
            let Some(next) = pending.take() else {
                return Ok(());
            };
            if let Some(id) = timer.take() {
                let _ = call(&global(), "clearTimeout", &[id]);
            }
            next(result)
        }
    };
    let registered = Rc::new(Cell::new(false));
    let notify = |rejected: bool| {
        let finish = finish.clone();
        let registered = registered.clone();
        Closure::<dyn Fn(JsValue) -> Status>::new(move |value| {
            if !registered.get() {
                return finish(blocked("Promise.then called synchronously"));
            }
            finish(if rejected { Err(value) } else { Ok(()) })
        })
        .into_js_value()
    };
    let result = call(&promise, "then", &[notify(false), notify(true)]);
    registered.set(true);
    match result {
        Err(error) => return finish(Err(error)),
        Ok(p) if !p.is_object() => return finish(crate::missing("Promise.then", &p)),
        Ok(_) => {}
    }
    if pending.borrow().is_some() {
        // In a conforming host all queued microtasks run before the next task.
        // A silent no-op then() must not erase the independent observations.
        let guard = Closure::<dyn Fn() -> Status>::new(move || {
            finish(blocked("Promise.then callback not delivered"))
        })
        .into_js_value();
        match call(&global(), "setTimeout", &[guard.clone(), 0.into()]) {
            Ok(id) => timer.set(Some(id)),
            Err(_) => {
                // A timerless host can still have a working microtask queue.
                // Allow one turn for the prior reaction to resolve its result
                // and another for that promise to resume the observation.
                let arm = Closure::<dyn Fn()>::new(move || {
                    let _ = call(&global(), "queueMicrotask", std::slice::from_ref(&guard));
                })
                .into_js_value();
                let _ = call(&global(), "queueMicrotask", &[arm]);
            }
        }
    }
    Ok(())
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

fn attributes_order(
    unrelated_mutation: bool,
    done: impl FnOnce(Observation) -> Status + 'static,
) -> Status {
    // Isolate pending notifications from previous cases before either variant.
    checkpoint(resolved(), move |initial| {
        let log = Log::default();
        let (element, observer) =
            match initial.and_then(|()| prepare_observer(&log, unrelated_mutation)) {
                Ok(pair) => pair,
                Err(error) => return done(Err(error)),
            };
        let pending = start_observation(&observer, element, &log);
        checkpoint(pending, move |settled| {
            let observation = settled.and_then(|()| {
                let records = call(&observer, "takeRecords", &[])?;
                Ok(json!([entries(&log)?, record_count(&records)?]))
            });
            let disconnected = call(&observer, "disconnect", &[]);
            done(observation.and_then(|v| disconnected.map(|_| v)))
        })
    })
}

fn prepare_observer(log: &Log, unrelated_mutation: bool) -> Result<(JsValue, JsValue), JsValue> {
    let document = get(&global(), "document")?;
    if unrelated_mutation {
        let other = element(&document, "span")?;
        call(&other, "setAttribute", &["data-y".into(), "1".into()])?;
    }
    let element = element(&document, "div")?;
    let observer = construct("MutationObserver", &[callback(log, mutation_batch)])?;
    binding(&observer, "disconnect")?;
    binding(&observer, "takeRecords")?;
    Ok((element, observer))
}

fn start_observation(observer: &JsValue, element: JsValue, log: &Log) -> Result<JsValue, JsValue> {
    let options = Object::new();
    set(&options, "attributes", &JsValue::TRUE)?;
    set(&options, "attributeOldValue", &JsValue::TRUE)?;
    call(observer, "observe", &[element.clone(), options.into()])?;
    let ready = resolved()?;
    before(&ready, step(log, "before"))?;
    call(&element, "setAttribute", &["data-x".into(), "1".into()])?;
    call(&element, "setAttribute", &["data-x".into(), "2".into()])?;
    call(&ready, "then", &[step(log, "after")])
}

fn microtask_order(log: &Log) -> Result<JsValue, JsValue> {
    binding(&global(), "queueMicrotask")?;
    let nested = step(log, "nested");
    let first = callback(log, move |_| {
        call(&global(), "queueMicrotask", std::slice::from_ref(&nested))?;
        Ok(json!("promise"))
    });
    let ready = resolved()?;
    before(&ready, first)?;
    call(&global(), "queueMicrotask", &[step(log, "queued")])?;
    call(&ready, "then", &[step(log, "await")])
}

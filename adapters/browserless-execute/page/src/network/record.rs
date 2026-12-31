//! The record of what the page requested and what answered it. An entry leaves it only when the page
//! aborts a request that nothing answered.
use super::{facts::Facts, rules::Aborted};
use crate::{Output, fixed, get, interface, object};
use js_sys::{Array, Function, JsString, Object, Promise};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../network/ledger.mts")]
extern "C" {
    #[wasm_bindgen(js_namespace = ["network", "answered"], js_name = push, catch)]
    fn push_answered(record: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["network", "failed"], js_name = push, catch)]
    fn push_failed(record: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["network", "pending"], js_name = push, catch)]
    fn push_pending(record: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(thread_local_v2, js_namespace = network, js_name = pending)]
    static PENDING: Array;
    #[wasm_bindgen(thread_local_v2, js_namespace = network, js_name = answered)]
    static ANSWERED: Array;
}
#[wasm_bindgen(raw_module = "../network/replay-requests.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = observingReplay)]
    static OBSERVING: JsValue;
}
#[wasm_bindgen(raw_module = "../worker-rules.mts")]
extern "C" {
    #[wasm_bindgen(js_namespace = rules, js_name = dui_task_defer_abort, catch)]
    fn defers_abort() -> Result<bool, JsValue>;
}

thread_local! {
    static ABORTED: RefCell<Aborted<JsValue>> = RefCell::default();
    static ON_ABORT: Function = interface::step(|state, _event| {
        let [entry, signal, reject] = interface::state(&state);
        if abort(&entry)? {
            reject.unchecked_ref::<Function>().call1(&JsValue::UNDEFINED, &get(&signal, "reason")?)?;
        }
        Ok(JsValue::UNDEFINED)
    });
}

pub fn prepare() {
    PENDING.with(|_| ());
    ANSWERED.with(|_| ());
    OBSERVING.with(|_| ());
}
/// Whether a replay watches the requests, and so wants the status of each answer.
pub fn observing() -> bool {
    OBSERVING.with(JsValue::is_truthy)
}

/// A record of a request, with its address and type first.
pub fn record(kind: &JsValue, url: &JsValue, fields: &[(&'static str, JsValue)]) -> Output<Object> {
    let mut all = vec![("url", url.clone()), ("type", kind.clone())];
    all.extend_from_slice(fields);
    object(&all)
}
pub fn all_answered() -> Array {
    ANSWERED.with(Array::clone)
}
pub fn answered(record: &Object) -> Output<()> {
    push_answered(record).map(drop)
}
pub fn failed(record: &Object) -> Output<()> {
    push_failed(record).map(drop)
}
pub fn pending(record: &Object) -> Output<()> {
    push_pending(record).map(drop)
}

/// Records a request that nothing answers.
pub fn waits(kind: &JsValue, url: &JsValue, facts: &Facts, reason: &JsValue) -> Output<Object> {
    let mut fields = facts.fields().to_vec();
    fields.push((
        "init",
        object(&[("method", facts.method.clone().into())])?.into(),
    ));
    fields.extend(facts.graphql.fields());
    if reason.is_truthy() {
        fields.push(("reason", reason.clone()));
    }
    let entry = record(kind, url, &fields)?;
    pending(&entry)?;
    Ok(entry)
}

/// The page aborts a request that nothing answers. True when the abort takes effect.
///
/// Virtual time passes at once, so after the document has settled every time limit of the page is
/// reached, however long. Such an abort says nothing about the screen: the request stays in the
/// record. Only the latest one of each address does, because a document can be followed for hours.
pub fn abort(entry: &JsValue) -> Output<bool> {
    if !defers_abort()? {
        forget(entry);
        return Ok(true);
    }
    let field = |name| Ok::<_, JsValue>(get(entry, name)?.as_string().unwrap_or_default());
    let address = [field("type")?, field("method")?, field("url")?];
    if let Some(earlier) = ABORTED.with_borrow_mut(|aborted| aborted.keep(entry, address)) {
        forget(&earlier);
    }
    Ok(false)
}
pub fn forget(entry: &JsValue) {
    PENDING.with(|pending| {
        let place = pending.last_index_of(entry, i32::MAX);
        if place >= 0 {
            pending.splice_many(place as u32, 1, &[]);
        }
    });
}

/// The promise of a `fetch` that nothing answers. The signal of the page alone keeps what it needs.
pub fn until_answer(entry: &JsValue, signal: &JsValue) -> Output<Promise> {
    let mut listening = Ok(JsValue::UNDEFINED);
    let promise = Promise::new(&mut |_, reject| {
        if !signal.is_null_or_undefined() {
            let state = [entry.clone(), signal.clone(), reject.into()];
            listening = object(&[("once", true.into())]).and_then(|once| {
                let listener = ON_ABORT.with(|step| interface::bound(step, state));
                let args = [fixed("abort"), listener.into(), once.into()];
                crate::call(signal, "addEventListener", &args)
            });
        }
    });
    listening?;
    Ok(promise)
}

/// The address of a request with a user or a password never gets to a file, and only its origin to
/// the record.
pub fn has_credentials(kind: &JsValue, url: &JsString) -> Output<bool> {
    if !url.includes("@", 0) {
        return Ok(false);
    }
    let parsed = super::facts::Url::new(url)?;
    if parsed.username().length() == 0 && parsed.password().length() == 0 {
        return Ok(false);
    }
    let reason = fixed("URL credentials are unsupported");
    let entry = object(&[
        ("type", kind.clone()),
        ("url", parsed.origin().into()),
        ("reason", reason),
    ])?;
    failed(&entry)?;
    Ok(true)
}

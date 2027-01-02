//! Locally registered object URLs. No lookup of a file or a declared answer.
use super::{
    answer::{Answer, Headers, Received, kind},
    state::Request,
};
use crate::{
    Output, fixed, get, host,
    network::{
        declared::Parts,
        facts::Facts,
        record::{self, record},
    },
    object,
};
use js_sys::{JsString, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../network/blob-urls/handles.mts")]
extern "C" {
    #[wasm_bindgen(js_name = watchXhrRevocations, catch)]
    fn watch_revocations(scope: &JsValue, removed: JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = acquireXhrBlob, catch)]
    fn acquire_blob(scope: &JsValue, href: &JsString) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = readXhrBlob, catch)]
    fn read_blob(scope: &JsValue, read: &JsValue, input: &str) -> Result<JsValue, JsValue>;
}

thread_local! {
    static REVOKED: std::cell::RefCell<dui_dom::RevokedUrls> = Default::default();
}

pub(super) fn watch() -> Output<()> {
    let removed = Closure::<dyn Fn(String)>::new(|name| {
        REVOKED.with_borrow_mut(|urls| urls.removed(name));
    });
    watch_revocations(&host::window(), removed.into_js_value())
}

/// Even a missing entry counts against the same request limit as an ordinary fetch.
/// A zero handle cannot name a Blob. Only the registry decides when recording stops.
pub(super) fn missing(url: &JsString, facts: &Facts) -> Output<Option<Answer>> {
    let reply = read_blob(
        &host::window(),
        &JsValue::NULL,
        &String::from(facts.method.clone()),
    )?;
    let code = get(&reply, "code")?;
    let revoked = REVOKED.with_borrow(|urls| urls.contains(&String::from(url.clone())));
    if FAILED.with(|failed| failed == &code) {
        if !revoked {
            return Ok(None);
        }
        let fields = [
            ("source", fixed("blob")),
            ("method", facts.method.clone().into()),
            ("reason", fixed("revoked blob URL")),
        ];
        record::failed(&record(&kind(), url, &fields)?)?;
    } else if UNAVAILABLE.with(|limit| limit == &code) {
        let fields = [
            ("source", fixed("blob")),
            ("method", facts.method.clone().into()),
            ("reason", get(&reply, "output")?),
        ];
        record::pending(&record(&kind(), url, &fields)?)?;
    }
    Ok(Some(Answer::NetworkError))
}

// The URL record belongs to this opening, even if the page revokes the name before send.
pub(super) fn acquire(url: &JsString) -> Output<Option<JsValue>> {
    if !url.starts_with("blob:", 0) {
        return Ok(None);
    }
    let entry = acquire_blob(&host::window(), url)?;
    Ok((!entry.is_null()).then_some(entry))
}

#[wasm_bindgen(raw_module = "../worker-rules.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_namespace = blobs, js_name = FAILED)]
    static FAILED: JsValue;
    #[wasm_bindgen(thread_local_v2, js_namespace = blobs, js_name = UNAVAILABLE)]
    static UNAVAILABLE: JsValue;
}

pub(super) fn blob(
    url: &JsString,
    facts: &Facts,
    request: &Request,
    entry: &JsValue,
) -> Output<Answer> {
    let mut input = String::from(facts.method.clone());
    if let Some(range) = request.range.borrow().as_ref() {
        input.push('\0');
        input.push_str(range);
    }
    let reply = read_blob(&host::window(), entry, &input)?;
    let status = get(&reply, "code")?;
    let output = get(&reply, "output")?;
    let mut fields = vec![
        ("source", fixed("blob")),
        ("method", facts.method.clone().into()),
    ];
    if status != 200 && status != 206 {
        fields.push(("reason", output));
        let fact = record(&kind(), url, &fields)?;
        if FAILED.with(|code| code == &status) {
            record::failed(&fact)?;
            return Ok(Answer::NetworkError);
        }
        if UNAVAILABLE.with(|code| code == &status) {
            record::pending(&fact)?;
        }
        return Ok(Answer::Waiting(fact.into()));
    }
    let data: Uint8Array = get(entry, "bytes")?.unchecked_into();
    let start = get(&reply, "start")?
        .as_f64()
        .ok_or("missing range start")? as u32;
    let end = get(&reply, "end")?.as_f64().ok_or("missing range end")? as u32;
    let body = data.subarray(start, end);
    let metadata = output.as_string().ok_or("missing blob response metadata")?;
    let mut parts = metadata.split('\0');
    let status_text = parts.next().unwrap_or_default().into();
    let mut headers = vec![
        ("content-type", get(entry, "type")?),
        ("content-length", body.length().to_string().into()),
    ];
    if let Some(range) = parts.next() {
        headers.push(("content-range", range.into()));
    }
    let headers = Headers::new(&object(&headers)?)?.into();
    fields.extend([("bytes", body.length().into()), ("status", status.clone())]);
    record::answered(&record(&kind(), url, &fields)?)?;
    Ok(Answer::Received(Received {
        parts: Parts {
            status,
            status_text,
            headers,
            body: Some(body),
        },
        url: url.into(),
    }))
}

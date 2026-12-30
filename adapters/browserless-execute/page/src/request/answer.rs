//! What answers a request: a written answer, a file of the build, or a recorded response.
use super::state::Request;
use crate::{Output, get, object};
use js_sys::{Array, JsString, Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

const TYPE: &str = "XMLHttpRequest";

#[wasm_bindgen(raw_module = "../worker-rules.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_namespace = networkRules, js_name = fallback)]
    static FALLBACK: Array;
    #[wasm_bindgen(js_name = putUnits, catch)]
    fn put_units(text: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = resourceResult, catch)]
    fn resource_result(length: i32) -> Result<String, JsValue>;
    #[wasm_bindgen(js_namespace = rules, js_name = dui_fetch_fallback, catch)]
    fn fallback(
        ineligible: bool,
        fail: bool,
        same: bool,
        opaque: bool,
        served: bool,
    ) -> Result<u32, JsValue>;
    #[wasm_bindgen(js_namespace = rules, js_name = dui_resource_remote, catch)]
    fn remote_action(fail: bool) -> Result<i32, JsValue>;
}
#[wasm_bindgen(raw_module = "../remote-rules.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = corsDecision, catch)]
    fn cors_decision(remote: &JsValue, url: &JsString, facts: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = remoteBodyBytes, catch)]
    fn remote_bytes(remote: &JsValue) -> Result<Option<Uint8Array>, JsValue>;
}
#[wasm_bindgen(raw_module = "../host/options.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = servedMode)]
    static SERVED: JsValue;
}
#[wasm_bindgen(raw_module = "../host/artifacts.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = readArtifact, catch)]
    fn read_artifact(file: &JsValue) -> Result<Uint8Array, JsValue>;
    #[wasm_bindgen(js_name = servedContentType, catch)]
    fn content_type(file: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/declared-answer.mts")]
extern "C" {
    #[wasm_bindgen(js_name = answerParts, catch)]
    fn answer_parts(written: &JsValue, method: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/fetch.mts")]
extern "C" {
    #[wasm_bindgen(js_name = localRequestFile, catch)]
    fn local_file(url: &JsString, facts: &Object) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/ledger.mts")]
extern "C" {
    #[wasm_bindgen(js_namespace = ["network", "answered"], js_name = push, catch)]
    fn note_answered(record: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["network", "failed"], js_name = push, catch)]
    fn note_failed(record: &Object) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/replay-requests.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = observingReplay)]
    static OBSERVING: JsValue;
}
#[wasm_bindgen(raw_module = "../network/request-facts.mts")]
extern "C" {
    #[wasm_bindgen(js_name = credentialedRequest, catch)]
    fn credentialed(kind: &str, url: &JsString) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_name = ineligibleRemoteRequestReason, catch)]
    fn ineligible_reason(facts: &Object, url: &JsString) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = pendingRemoteRequest, catch)]
    fn pending(
        kind: &str,
        url: &JsString,
        facts: &Object,
        reason: &JsValue,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = requestBodyText, catch)]
    fn body_text(body: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = graphqlEvidenceFor, catch)]
    fn graphql(method: &JsString, url: &JsString, body: &JsValue) -> Result<Object, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/request-mode.mts")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = requestsFail)]
    static FAIL: JsValue;
    #[wasm_bindgen(js_name = recordStateFailure, catch)]
    fn state_failure(
        kind: &str,
        url: &JsString,
        facts: &Object,
        reason: &JsValue,
    ) -> Result<(), JsValue>;
}
#[wasm_bindgen(raw_module = "../network/responses.mts")]
extern "C" {
    #[wasm_bindgen(js_name = declaredResource, catch)]
    fn declared(url: &JsString, facts: &Object) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = recordedFields, catch)]
    fn recorded_fields(remote: &JsValue, url: &JsString, xhr: bool) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/served-resources.mts")]
extern "C" {
    /// Null when the text is no address.
    #[wasm_bindgen(js_name = absoluteRequestUrl, catch)]
    pub fn absolute_url(url: &JsString) -> Result<JsString, JsValue>;
    #[wasm_bindgen(js_name = executedOrigin, catch)]
    fn executed_origin() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = remoteResourceEntry, catch)]
    fn remote_entry(url: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/waiting-request.mts")]
extern "C" {
    #[wasm_bindgen(js_name = abortWaiting, catch)]
    fn abort_entry(entry: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen]
extern "C" {
    type Headers;
    #[wasm_bindgen(constructor, catch)]
    fn new(fields: &Object) -> Result<Headers, JsValue>;
}

/// What the page receives. An answer without a body differs from one with an empty body.
pub struct Parts {
    pub status: JsValue,
    pub status_text: JsValue,
    pub headers: JsValue,
    pub body: Option<Uint8Array>,
}
impl Parts {
    pub fn length(&self) -> f64 {
        self.body.as_ref().map_or(0.0, |body| body.length().into())
    }
}
pub struct Received {
    pub parts: Parts,
    pub url: JsValue,
}
pub enum Answer {
    Received(Received),
    NetworkError,
    /// The entry of the request in the record.
    Waiting(JsValue),
}

/// Reads the values of the host now. One whose first use ends with a used up stack is lost for good.
pub fn prepare() {
    FALLBACK.with(|_| ());
    for flag in [&SERVED, &OBSERVING, &FAIL] {
        on(flag);
    }
}
fn on(flag: &'static wasm_bindgen::JsThreadLocal<JsValue>) -> bool {
    flag.with(JsValue::is_truthy)
}

pub fn abort_waiting(entry: &JsValue) -> Output<()> {
    abort_entry(entry).map(drop)
}

pub fn facts(
    method: &JsString,
    url: &JsString,
    request: &Request,
    body: &JsValue,
) -> Output<Object> {
    let credentials = request.credentials.get();
    let facts = object(&[
        ("method", method.into()),
        ("mode", "cors".into()),
        (
            "credentials",
            if credentials {
                "include"
            } else {
                "same-origin"
            }
            .into(),
        ),
        ("hasAuthorHeaders", request.author_headers.get().into()),
        ("hasBody", (!body.is_null()).into()),
        ("explicitCredentials", credentials.into()),
    ])?;
    Object::assign(&facts, &graphql(method, url, &body_text(body)?)?);
    Ok(facts)
}

fn success(body: Uint8Array, content_type: JsValue, url: JsValue) -> Output<Answer> {
    let fields = if content_type.is_truthy() {
        object(&[("content-type", content_type)])?
    } else {
        Object::new()
    };
    let parts = Parts {
        status: 200.into(),
        status_text: "".into(),
        headers: Headers::new(&fields)?.into(),
        body: Some(body),
    };
    Ok(Answer::Received(Received { parts, url }))
}

/// A record of the request, with its address and type first.
fn record(url: &JsString, fields: &[(&'static str, JsValue)]) -> Output<Object> {
    let mut all = vec![("url", url.into()), ("type", TYPE.into())];
    all.extend_from_slice(fields);
    object(&all)
}

fn recorded(url: &JsString, facts: &Object) -> Output<Answer> {
    let waiting = |reason: &JsValue| pending(TYPE, url, facts, reason).map(Answer::Waiting);
    let unanswered = |reason: &JsValue| {
        if !on(&FAIL) {
            return waiting(reason);
        }
        state_failure(TYPE, url, facts, reason)?;
        Ok(Answer::NetworkError)
    };
    let ineligible = ineligible_reason(facts, url)?;
    // XHR always uses CORS, so the same-origin rejection of fetch cannot apply.
    let index = fallback(ineligible.is_truthy(), on(&FAIL), false, false, on(&SERVED))?;
    let next = FALLBACK.with(|names| names.get(index)).as_string();
    if ineligible.is_truthy() && next.as_deref() == Some("fail") {
        return unanswered(&ineligible);
    }
    let unknown = JsValue::from("no recorded remote response");
    if next.as_deref() != Some("recording") {
        return waiting(if ineligible.is_null() {
            &unknown
        } else {
            &ineligible
        });
    }
    let remote = remote_entry(url)?;
    // Only built pages can replay a public response for a script request.
    if remote.is_falsy() {
        return waiting(&unknown);
    }
    let asked = object(&[
        ("initiator", TYPE.into()),
        ("mode", "cors".into()),
        ("credentialsMode", get(facts, "credentials")?),
        ("origin", executed_origin()?),
    ])?;
    let decision = cors_decision(&remote, url, &asked)?;
    let note = record(
        url,
        &[
            ("source", "remote-resource".into()),
            ("sha256", get(&remote, "sha256")?),
            ("finalUrl", get(&remote, "finalUrl")?),
        ],
    )?;
    let reason = get(&decision, "reason")?;
    put_units(&get(&decision, "outcome")?)?;
    match resource_result(remote_action(on(&FAIL))?)?.as_str() {
        "accepted" => {
            note_answered(&note)?;
            let bytes = remote_bytes(&remote)?.unwrap_or_else(|| Uint8Array::new_with_length(0));
            let seen = recorded_fields(&remote, url, true)?;
            success(bytes, get(&seen, "contentType")?, get(&seen, "url")?)
        }
        "refused" => {
            Reflect::set(&note, &"reason".into(), &reason)?;
            note_failed(&note)?;
            Ok(Answer::NetworkError)
        }
        _ if reason.is_null_or_undefined() => {
            unanswered(&"the recorded response cannot be read".into())
        }
        _ => unanswered(&reason),
    }
}

/// Finds the answer and records it. The page has not seen anything of it yet.
pub fn find(url: &JsString, method: &JsString, facts: &Object) -> Output<Answer> {
    let waits = |reason: &str| pending(TYPE, url, facts, &reason.into()).map(Answer::Waiting);
    if url.starts_with("blob:", 0) {
        return waits("blob URL unavailable for XMLHttpRequest");
    }
    if credentialed(TYPE, url)? {
        return Ok(Answer::NetworkError);
    }
    let known = declared(url, facts)?;
    let written = get(&known, "written")?;
    if written.is_truthy() {
        let parts = answer_parts(&written, method)?;
        let status = get(&parts, "status")?;
        let seen = if on(&OBSERVING) {
            status.clone()
        } else {
            JsValue::UNDEFINED
        };
        note_answered(&record(
            url,
            &[
                ("source", "declared".into()),
                ("provenance", get(&known, "provenance")?),
                ("status", seen),
            ],
        )?)?;
        return Ok(Answer::Received(Received {
            parts: Parts {
                status,
                status_text: get(&parts, "statusText")?,
                headers: get(&parts, "headers")?,
                body: get(&parts, "body")?.dyn_into().ok(),
            },
            url: url.into(),
        }));
    }
    let failed = get(&known, "failed")?;
    if failed.is_truthy() {
        note_failed(&record(url, &[("source", failed)])?)?;
        return Ok(Answer::NetworkError);
    }
    if get(&known, "waits")?.is_truthy() {
        return waits("the state holds the written answer back");
    }
    let file = local_file(url, facts)?;
    if file.is_truthy() {
        note_answered(&record(
            url,
            &[("source", "local-file".into()), ("file", file.clone())],
        )?)?;
        return success(read_artifact(&file)?, content_type(&file)?, url.into());
    }
    recorded(url, facts)
}

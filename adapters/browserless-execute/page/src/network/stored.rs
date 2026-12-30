//! What answers a request without the state: a file of the build, or a recorded public response.
use super::{
    declared::requests_fail,
    executed_origin,
    facts::{Facts, Url, is},
    is_same,
    record::{self, record},
    rules::{Rest, rest},
};
use crate::{Output, fixed, get, object};
use js_sys::{JsString, Object, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../remote-rules.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = corsDecision, catch)]
    fn cors_decision(remote: &JsValue, url: &JsString, asked: &Object) -> Result<JsValue, JsValue>;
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
#[wasm_bindgen(raw_module = "../network/public-files.mts")]
extern "C" {
    #[wasm_bindgen(js_name = publicFile, catch)]
    fn public_file(url: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../network/served-resources.mts")]
extern "C" {
    #[wasm_bindgen(js_name = remoteResourceEntry, catch)]
    fn remote_entry(url: &JsString) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = resolveLocal, catch)]
    fn resolve_local(url: &JsString) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "node:fs")]
extern "C" {
    type Stats;
    #[wasm_bindgen(js_name = statSync, catch)]
    fn stat(file: &JsValue) -> Result<Stats, JsValue>;
    #[wasm_bindgen(method, js_name = isFile)]
    fn is_file(this: &Stats) -> bool;
}

/// An answer that is no written one, with its content type if it has any.
pub struct Content {
    pub bytes: Uint8Array,
    pub content_type: JsValue,
    pub url: JsValue,
}
pub enum Stored {
    File(Content),
    Recording(Content),
    /// The page may not read the recording: it asked without CORS.
    Opaque,
    NetworkError,
    /// The entry of the request in the record.
    Waiting(JsValue),
}

/// A static build serves files of its own origin, whatever credentials go with the request. It never
/// serves a directory. A running server is not asked: the page's own request has no destination that
/// says what it loads, and the server may pass it on to a real backend. A file that the project ships
/// as it is needs no server.
pub fn local_file(url: &JsString, facts: &Facts) -> Output<Option<JsValue>> {
    if facts.refusal().is_some() {
        return Ok(None);
    }
    if served() {
        return public_file(url).map(|file| (!file.is_null()).then_some(file));
    }
    let known = resolve_local(url)
        .ok()
        .filter(|file| file.is_truthy() && stat(file).is_ok_and(|stats| stats.is_file()));
    Ok(known)
}
pub fn prepare() {
    SERVED.with(|_| ());
}
fn served() -> bool {
    SERVED.with(JsValue::is_truthy)
}
/// The page never learns where dui keeps the file.
pub fn content_of(file: &JsValue, url: &JsString) -> Output<Content> {
    Ok(Content {
        bytes: read_artifact(file)?,
        content_type: content_type(file)?,
        url: url.into(),
    })
}
pub fn is_cross_origin(url: &JsString) -> Output<bool> {
    match Url::new(url) {
        Ok(url) => Ok(!is_same(&url.origin(), &executed_origin()?)),
        Err(_) => Ok(false),
    }
}

/// Finds the answer and records it. The page has not seen anything of it yet.
pub fn find(kind: &JsValue, url: &JsString, facts: &Facts) -> Output<Stored> {
    if let Some(file) = local_file(url, facts)? {
        let content = content_of(&file, url)?;
        let fields = [("source", fixed("local-file")), ("file", file)];
        record::answered(&record(kind, url, &fields)?)?;
        return Ok(Stored::File(content));
    }
    let waits = |reason: &JsValue| {
        record::waits(kind, url, facts, reason).map(|entry| Stored::Waiting(entry.into()))
    };
    let unanswered = |reason: &JsValue| {
        if !requests_fail() {
            return waits(reason);
        }
        let fields = [
            ("method", facts.method.clone().into()),
            ("source", fixed("state")),
            ("reason", reason.clone()),
        ];
        record::failed(&record(kind, url, &fields)?)?;
        Ok(Stored::NetworkError)
    };
    let refusal = facts.refusal_at(url)?;
    let same_only = is(&facts.mode, "same-origin");
    let cross = same_only && is_cross_origin(url)?;
    let unknown = "no recorded remote response";
    match rest(
        refusal.is_some(),
        requests_fail(),
        same_only,
        cross,
        served(),
    ) {
        Rest::Wait => waits(&fixed(refusal.unwrap_or(unknown))),
        Rest::Fail => unanswered(&fixed(refusal.unwrap_or(unknown))),
        Rest::Reject => {
            let reason = fixed("fetch ").unchecked_into::<JsString>()
                .concat(url)
                .concat(&fixed(
                    " is cross-origin while its request mode is same-origin; a browser rejects it with a network error",
                ));
            let fields = [
                ("source", fixed("remote-resource")),
                ("reason", reason.into()),
            ];
            record::failed(&record(kind, url, &fields)?)?;
            Ok(Stored::NetworkError)
        }
        Rest::Recording => {
            let remote = remote_entry(url)?;
            if remote.is_falsy() {
                return waits(&fixed(unknown));
            }
            match recorded(kind, url, facts, &remote)? {
                Ok(stored) => Ok(stored),
                Err(reason) => unanswered(&reason),
            }
        }
    }
}
/// The recording as this request may see it, or why it cannot be read.
fn recorded(
    kind: &JsValue,
    url: &JsString,
    facts: &Facts,
    remote: &JsValue,
) -> Output<Result<Stored, JsValue>> {
    let asked = object(&[
        ("initiator", kind.clone()),
        ("mode", facts.mode.clone().into()),
        ("credentialsMode", facts.credentials.clone().into()),
        ("origin", executed_origin()?),
    ])?;
    let decision = cors_decision(remote, url, &asked)?;
    let (outcome, reason) = (get(&decision, "outcome")?, get(&decision, "reason")?);
    let note = |fields: &[(&'static str, JsValue)]| {
        let mut all = vec![("source", fixed("remote-resource"))];
        all.extend_from_slice(fields);
        record(kind, url, &all)
    };
    let digest = ("sha256", get(remote, "sha256")?);
    let last = get(remote, "finalUrl")?;
    if is(&outcome, "accepted") {
        record::answered(&note(&[digest, ("finalUrl", last.clone())])?)?;
        let content_type = get(remote, "contentType")?;
        Ok(Ok(Stored::Recording(Content {
            bytes: remote_bytes(remote)?.unwrap_or_else(|| Uint8Array::new_with_length(0)),
            content_type: if content_type.is_string() {
                content_type
            } else {
                JsValue::UNDEFINED
            },
            url: if last.is_string() { last } else { url.into() },
        })))
    } else if is(&outcome, "opaque") {
        record::answered(&note(&[digest, ("opaque", true.into())])?)?;
        Ok(Ok(Stored::Opaque))
    } else if is(&outcome, "refused") {
        record::failed(&note(&[("reason", reason), digest, ("finalUrl", last)])?)?;
        Ok(Ok(Stored::NetworkError))
    } else if reason.is_null_or_undefined() {
        Ok(Err(fixed("the recorded response cannot be read")))
    } else {
        Ok(Err(reason))
    }
}

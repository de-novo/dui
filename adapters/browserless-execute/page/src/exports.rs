//! What the files of the host use of the requests.
use crate::{
    Output, call, fetch, fixed,
    interface::guarded,
    network::{
        declared::{self, Declared},
        facts::{Asked, Facts, Read},
        record,
        rules::{Known, element_request},
        stored,
    },
    object,
};
use js_sys::{Array, JsString, Object, Promise};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_name = isWrittenAnswer)]
pub fn is_written_answer(entry: &JsValue) -> bool {
    declared::is_written(entry)
}

/// What the state says about the address of an image or a style.
#[wasm_bindgen(js_name = answerDeclaredResource)]
pub fn answer_declared_resource(url: &JsString) -> Output<Object> {
    guarded(|| {
        let declared = Declared::find(url, None)?;
        match declared.known {
            Known::Missing => Ok(Object::new()),
            Known::Held => object(&[("waits", true.into())]),
            Known::Failed(source) => object(&[("failed", fixed(source))]),
            Known::Unknown => object(&[("unknown", true.into())]),
            Known::Written => object(&[
                ("provenance", declared.provenance()?),
                (
                    "response",
                    fetch::of_written(&declared.entry, url, None, false)?,
                ),
            ]),
        }
    })
}

/// What `file` answers at the address `url`.
#[wasm_bindgen(js_name = responseFor)]
pub fn response_for(file: &JsValue, url: &JsString) -> Output {
    guarded(|| fetch::of_file(&stored::content_of(file, url)?))
}
#[wasm_bindgen(js_name = localRequestFile)]
pub fn local_request_file(url: &JsString, facts: &JsValue) -> Output {
    guarded(|| {
        let file = stored::local_file(url, &Facts::from_object(facts)?)?;
        Ok(file.unwrap_or(JsValue::NULL))
    })
}
#[wasm_bindgen(js_name = fetchRequestFacts)]
pub fn fetch_request_facts(input: &JsValue, init: &JsValue, url: &JsString) -> Promise {
    let asked = Asked {
        url: url.clone(),
        input: input.clone(),
        init: init.clone(),
    };
    let facts = guarded(|| {
        Ok(match asked.read()? {
            Read::Known(facts) => Promise::resolve(&JsValue::from(facts.object()?)),
            Read::Reading(text) => asked.after(&text),
        })
    });
    facts.unwrap_or_else(|error| Promise::reject(&error))
}
#[wasm_bindgen(js_name = waitForAnswer)]
pub fn wait_for_answer(entry: &JsValue, signal: &JsValue) -> Output<Promise> {
    guarded(|| record::until_answer(entry, signal))
}

#[wasm_bindgen(js_name = elementRequestFacts)]
pub fn element_request_facts(element: &JsValue, initiator: &JsValue) -> Output<Object> {
    guarded(|| {
        let attribute = call(element, "getAttribute", &[fixed("crossorigin")])?.as_string();
        let (mode, credentials, explicit) = element_request(attribute.as_deref());
        object(&[
            ("initiator", initiator.clone()),
            ("method", fixed("GET")),
            ("mode", fixed(mode)),
            ("credentials", fixed(credentials)),
            ("headers", Array::new().into()),
            ("hasBody", false.into()),
            ("explicitCredentials", explicit.into()),
        ])
    })
}
/// Why no recorded answer may be used for the request, or null.
#[wasm_bindgen(js_name = ineligibleRemoteRequestReason)]
pub fn ineligible_remote_request_reason(facts: &JsValue, url: &JsString) -> Output {
    guarded(|| {
        let refusal = Facts::from_object(facts)?.refusal_at(url)?;
        Ok(refusal.map_or(JsValue::NULL, fixed))
    })
}
#[wasm_bindgen(js_name = pendingRemoteRequest)]
pub fn pending_remote_request(
    kind: &JsValue,
    url: &JsString,
    facts: &JsValue,
    reason: &JsValue,
) -> Output<Object> {
    guarded(|| record::waits(kind, url, &Facts::from_object(facts)?, reason))
}

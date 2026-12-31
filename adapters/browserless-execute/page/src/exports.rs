//! What the files of the host use of the requests.
use crate::{
    Output, fetch, field, fixed,
    interface::guarded,
    network::{
        declared::{self, Declared},
        facts::{Asked, Facts, Read},
        picture, record,
        rules::Known,
        served::{self, Server},
        sheets, stored, stylesheet_owner,
    },
    object,
};
use js_sys::{Function, JsString, Object, Promise};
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
    guarded(|| object(&picture::fields_of(initiator, &picture::facts_of(element)?)))
}
#[wasm_bindgen(js_name = requestFails)]
pub fn request_fails(kind: &JsValue, url: &JsString) -> Output<bool> {
    guarded(|| Declared::fails(kind, url))
}
/// What a picture gets, for an element of the kind that the record names.
#[wasm_bindgen(js_name = answerPicture)]
pub fn answer_picture(element: &Object, kind: &JsValue, url: &JsString) -> Output<Object> {
    guarded(|| picture::find(element, kind, url))
}
#[wasm_bindgen(js_name = releasePicture)]
pub fn release_picture(element: &Object) {
    picture::release(element);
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

/// The document has its window now.
#[wasm_bindgen(js_name = bindWindowForResources)]
pub fn bind_window_for_resources(window: JsValue) {
    served::bind_window(window);
}
#[wasm_bindgen(js_name = documentBaseUrl)]
pub fn document_base_url() -> Output {
    guarded(served::document_base)
}
#[wasm_bindgen(js_name = absoluteRequestUrl)]
pub fn absolute_request_url(url: &JsValue) -> Output {
    guarded(|| Ok(served::absolute_url(url)?.into()))
}
#[wasm_bindgen(js_name = executedOrigin)]
pub fn executed_origin() -> Output {
    guarded(|| Ok(served::executed_origin()))
}
#[wasm_bindgen(js_name = crossOriginUrl)]
pub fn cross_origin_url(url: &JsValue) -> Output<bool> {
    guarded(|| Ok(served::is_cross_origin(url)))
}
/// Undefined without exactly one answer of the state.
#[wasm_bindgen(js_name = resourceEntry)]
pub fn resource_entry(url: &JsValue) -> Output {
    guarded(|| served::answer(url, None))
}
#[wasm_bindgen(js_name = remoteResourceEntry)]
pub fn remote_resource_entry(url: &JsValue) -> Output {
    guarded(|| served::recorded(url))
}
/// The file at an address, or null. `ask` stands in for the running server.
#[wasm_bindgen(js_name = resolveLocal)]
pub fn resolve_local(
    url: &JsValue,
    exact: Option<bool>,
    destination: &JsValue,
    ask: Option<Function>,
) -> Output {
    guarded(|| {
        let server = ask.as_ref().map_or(Server::Known, Server::By);
        served::file(url, exact == Some(true), destination, server)
    })
}
/// The file an element of the page fetches: a running server is asked again for it.
#[wasm_bindgen(js_name = fetchLocal)]
pub fn fetch_local(url: &JsValue, exact: bool, destination: &JsValue) -> Output {
    guarded(|| served::file(url, exact, destination, Server::Again))
}
/// The document fetches a style sheet only for a `link`, or for the imports of a `style`.
#[wasm_bindgen(js_name = stylesheetFetchOwner)]
pub fn stylesheet_fetch_owner(element: &JsValue) -> Output<bool> {
    guarded(|| {
        let name = field(element, "localName")?.as_string();
        Ok(name.is_some_and(|name| stylesheet_owner(&name)))
    })
}
#[wasm_bindgen(js_name = stylesheetResponseDecision)]
pub fn stylesheet_response_decision(
    file: &JsValue,
    href: &JsString,
    document: &JsValue,
) -> Output<Object> {
    guarded(|| sheets::decide(file, href, document))
}
#[wasm_bindgen(js_name = linkedSheetText)]
pub fn linked_sheet_text(node: &JsValue, sheet: &JsValue) -> Output<Object> {
    guarded(|| sheets::linked(node, sheet))
}
#[wasm_bindgen(js_name = sheetHasChanged)]
pub fn sheet_has_changed(
    original: &JsValue,
    written: bool,
    disabled: bool,
    first: &JsValue,
    now: &JsValue,
) -> Output<bool> {
    guarded(|| sheets::has_changed(original, written, disabled, first, now))
}

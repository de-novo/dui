//! The `Response` objects that `fetch` gives the page.
use crate::{
    Output, fixed, get,
    interface::{self, define},
    network::{
        declared::{Parts, parts},
        facts::is,
        is_same,
        served::is_cross_origin,
        stored::Content,
    },
    object,
};
use js_sys::{Function, JsString, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    pub type Response;
    #[wasm_bindgen(constructor, catch)]
    fn new(body: &JsValue, init: &Object) -> Result<Response, JsValue>;
    type Headers;
    #[wasm_bindgen(constructor)]
    fn new() -> Headers;
}

thread_local!(static CLONE: Function = interface::step(|state, _| {
    let [clone, response, url, kind] = interface::state(&state);
    let copy = clone.unchecked_ref::<Function>().call0(&response)?;
    with_url(copy, &url, &kind)
}));

fn facts(response: &JsValue, facts: &[(&'static str, JsValue)]) -> Output<()> {
    for (name, value) in facts {
        define(
            response,
            &fixed(name),
            value,
            &["configurable", "enumerable"],
        )?;
    }
    Ok(())
}
/// Gives a response its address, and its type unless that is undefined. A copy of it has both too.
pub fn with_url(response: JsValue, url: &JsValue, kind: &JsValue) -> Output {
    if !kind.is_undefined() {
        facts(&response, &[("type", kind.clone())])?;
    }
    facts(&response, &[("url", url.clone())])?;
    let state = [
        get(&response, "clone")?,
        response.clone(),
        url.clone(),
        kind.clone(),
    ];
    let clone = CLONE.with(|step| interface::bound(step, state));
    define(
        &response,
        &fixed("clone"),
        &clone,
        &["configurable", "writable"],
    )?;
    Ok(response)
}
pub fn opaque() -> Output {
    let response = Response::new(&JsValue::NULL, &object(&[("status", 200.into())])?)?;
    let hidden = [
        ("type", fixed("opaque")),
        ("url", fixed("")),
        ("status", 0.into()),
        ("statusText", fixed("")),
        ("ok", false.into()),
        ("redirected", false.into()),
        ("headers", Headers::new().into()),
    ];
    facts(&response, &hidden)?;
    Ok(response.into())
}
/// The response to a written answer. A request without CORS learns nothing of another origin.
pub fn of_written(
    written: &JsValue,
    url: &JsString,
    mode: Option<&JsString>,
    head: bool,
) -> Output {
    let cross = is_cross_origin(url);
    if cross && mode.is_some_and(|mode| is(mode, "no-cors")) {
        return opaque();
    }
    let Parts {
        status,
        status_text,
        headers,
        body,
    } = parts(written, head)?;
    let init = object(&[
        ("status", status),
        ("statusText", status_text),
        ("headers", headers),
    ])?;
    let body = body.map_or(JsValue::NULL, Into::into);
    let response = Response::new(&body, &init)?;
    with_url(
        response.into(),
        url,
        &fixed(if cross { "cors" } else { "basic" }),
    )
}
fn of_bytes(content: &Content, typed: bool) -> Output<JsValue> {
    let headers = if typed {
        object(&[("content-type", content.content_type.clone())])?
    } else {
        Object::new()
    };
    let init = object(&[("status", 200.into()), ("headers", headers.into())])?;
    Response::new(&content.bytes, &init).map(Into::into)
}
pub fn of_file(content: &Content) -> Output {
    let response = of_bytes(content, content.content_type.is_truthy())?;
    with_url(response, &content.url, &fixed("basic"))
}
pub fn of_recording(content: &Content, asked: &JsString) -> Output {
    let response = of_bytes(content, !content.content_type.is_undefined())?;
    let response = with_url(response, &content.url, &JsValue::UNDEFINED)?;
    let redirected = !is_same(&content.url, asked);
    facts(
        &response,
        &[("type", fixed("cors")), ("redirected", redirected.into())],
    )?;
    Ok(response)
}
pub fn of_inline(bytes: &JsValue, content_type: JsValue, url: &JsString) -> Output {
    let headers = object(&[("content-type", content_type)])?;
    let init = object(&[("statusText", fixed("OK")), ("headers", headers.into())])?;
    with_url(Response::new(bytes, &init)?.into(), url, &fixed("basic"))
}

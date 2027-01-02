//! What answers a request: a written answer, a file of the build, or a recorded response.
use super::state::Request;
use crate::{
    Output, fixed,
    network::{
        declared::{Declared, Parts, parts},
        facts::{Facts, graphql, is, read_body},
        record::{self, record},
        rules::Known,
        stored::{self, Content, Stored},
    },
    object,
};
use js_sys::{JsString, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    pub(super) type Headers;
    #[wasm_bindgen(constructor, catch)]
    pub(super) fn new(fields: &Object) -> Result<Headers, JsValue>;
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

pub(super) fn kind() -> JsValue {
    fixed("XMLHttpRequest")
}

pub fn facts(
    method: &JsString,
    url: &JsString,
    request: &Request,
    body: &JsValue,
) -> Output<Facts> {
    let credentials = request.credentials.get();
    let named = if credentials {
        "include"
    } else {
        "same-origin"
    };
    Ok(Facts {
        method: method.clone(),
        mode: fixed("cors").unchecked_into(),
        credentials: fixed(named).unchecked_into(),
        author_headers: request.author_headers.get(),
        body: !body.is_null(),
        explicit: credentials,
        graphql: graphql(is(method, "GET"), url, &read_body(body)?)?,
    })
}

fn success(content: Content) -> Output<Answer> {
    let fields = if content.content_type.is_truthy() {
        object(&[("content-type", content.content_type)])?
    } else {
        Object::new()
    };
    let parts = Parts {
        status: 200.into(),
        status_text: fixed(""),
        headers: Headers::new(&fields)?.into(),
        body: Some(content.bytes),
    };
    let url = content.url;
    Ok(Answer::Received(Received { parts, url }))
}

/// Finds the answer and records it. The page has not seen anything of it yet.
pub fn find(
    url: &JsString,
    facts: &Facts,
    #[cfg(feature = "dom")] request: &Request,
) -> Output<Answer> {
    let waits = |reason: &'static str| {
        let entry = record::waits(&kind(), url, facts, &fixed(reason))?;
        Ok(Answer::Waiting(entry.into()))
    };
    if url.starts_with("blob:", 0) {
        #[cfg(feature = "dom")]
        if let Some(entry) = request.blob.borrow().clone() {
            return super::blob::blob(url, facts, request, &entry);
        }
        #[cfg(feature = "dom")]
        if let Some(error) = super::blob::revoked(url, facts)? {
            return Ok(error);
        }
        return waits("blob URL unavailable for XMLHttpRequest");
    }
    if record::has_credentials(&kind(), url)? {
        return Ok(Answer::NetworkError);
    }
    let declared = Declared::find(url, Some(facts))?;
    match declared.known {
        Known::Written => {
            let parts = parts(&declared.entry, is(&facts.method, "HEAD"))?;
            let mut fields = vec![
                ("source", fixed("declared")),
                ("provenance", declared.provenance()?),
            ];
            if record::observing() {
                fields.push(("status", parts.status.clone()));
            }
            record::answered(&record(&kind(), url, &fields)?)?;
            let url = url.into();
            return Ok(Answer::Received(Received { parts, url }));
        }
        Known::Failed(source) => {
            record::failed(&record(&kind(), url, &[("source", fixed(source))])?)?;
            return Ok(Answer::NetworkError);
        }
        Known::Held => return waits("the state holds the written answer back"),
        Known::Missing | Known::Unknown => {}
    }
    match stored::find(&kind(), url, facts)? {
        Stored::File(content) | Stored::Recording(content) => success(content),
        Stored::Opaque | Stored::NetworkError => Ok(Answer::NetworkError),
        Stored::Waiting(entry) => Ok(Answer::Waiting(entry)),
    }
}

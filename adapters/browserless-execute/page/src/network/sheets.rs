//! The text of a linked style sheet as evidence, and why one has none.
use super::{
    facts::is,
    is_same,
    served::{self, Address, Server, against_input, answer, document_base, recorded},
    sheet::sheet,
    stored::content_type,
};
use crate::{Output, field, fixed, get, object, text::text};
use js_sys::{Error, JsString, Object};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "../host/node-type.mts")]
extern "C" {
    #[wasm_bindgen(js_name = observedAttribute, catch)]
    fn attribute(node: &JsValue, name: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = observedOwner, catch)]
    fn owner(node: &JsValue) -> Result<JsValue, JsValue>;
    /// It reads the document's own object, which is not the page's.
    #[wasm_bindgen(js_name = documentParsingMode, catch)]
    fn parsing_mode(document: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../remote-rules.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = remoteStylesheetDecision, catch)]
    fn remote_decision(entry: &JsValue, href: &JsString) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = mimeEssence, catch)]
    fn essence(content_type: &JsValue) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "../host/artifacts.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = readArtifact, catch)]
    fn read_text(file: &JsValue, encoding: &str) -> Result<JsValue, JsValue>;
}
#[wasm_bindgen(raw_module = "node:path")]
extern "C" {
    fn basename(file: &JsString) -> String;
}

/// Whether the document applies `file` as the sheet at `href`: `outcome`, `contentType`, `reason`.
/// A browser refuses a type that is not CSS, except in quirks mode from the same origin, and every
/// file here is of the same origin.
pub fn decide(file: &JsValue, href: &JsString, document: &JsValue) -> Output<Object> {
    let served = content_type(file)?;
    let css = is(&essence(&served)?, "text/css");
    let known = served.as_string();
    let sheet = sheet(
        &String::from(href),
        &basename(file.unchecked_ref()),
        known.as_deref(),
        css,
        || parsing_mode(document).ok()?.as_string(),
    );
    object(&[
        ("outcome", fixed(sheet.outcome)),
        ("contentType", sheet.content_type.into()),
        ("reason", sheet.reason.into()),
    ])
}

type Fields<'a> = &'a [(&'static str, JsValue)];
fn evidence(status: &'static str, source: &'static str, more: Fields) -> Output<Object> {
    let mut fields = vec![("status", fixed(status)), ("source", fixed(source))];
    fields.extend_from_slice(more);
    object(&fields)
}
/// What a decision says about a sheet that is not accepted.
fn refused(source: &'static str, file: JsValue, decision: &JsValue) -> Output<Object> {
    let status = if is(&get(decision, "outcome")?, "refused") {
        "failed"
    } else {
        "unreadable"
    };
    let more = [
        ("file", file),
        ("contentType", get(decision, "contentType")?),
        ("reason", get(decision, "reason")?),
    ];
    evidence(status, source, &more)
}
fn message(error: &JsValue) -> Output<JsString> {
    match error.dyn_ref::<Error>() {
        Some(error) => Ok(error.message()),
        None => text(error),
    }
}

/// `sheet` is what the document made of the link, if anything.
pub fn linked(node: &JsValue, sheet: &JsValue) -> Output<Object> {
    let href = attribute(node, "href")?;
    let href = if href.is_null_or_undefined() {
        fixed("")
    } else {
        href
    };
    let named = href.is_truthy();
    if named {
        let file = served::file(&href, false, &fixed("style"), Server::Known)?;
        if file.is_truthy() {
            return of_file(file, &href, &owner(node)?);
        }
    }
    let absolute = against_input(&href);
    let full = absolute.as_ref().ok().map(|url| url.href());
    let by_state = |key: &JsValue| answer(key, None);
    let mut exact = JsValue::UNDEFINED;
    for key in [Some(href.clone()), full.clone().map(Into::into)]
        .into_iter()
        .flatten()
    {
        let entry = by_state(&key)?;
        let body = field(&entry, "body")?;
        if named && body.is_string() {
            return evidence("readable", "declared-resource", &[("cssText", body)]);
        }
        if exact.is_null_or_undefined() {
            exact = entry;
        }
    }
    if is(&exact, "failed") {
        let reason = fixed("declared stylesheet resource failed");
        return evidence("failed", "declared-resource", &[("reason", reason)]);
    }
    if let Some(full) = full.filter(|_| named) {
        let copy = recorded(&href)?;
        if copy.is_truthy() {
            return of_copy(&copy, &full);
        }
    }
    let reason = if absolute.is_ok_and(|url| is_remote(&url)) {
        "remote stylesheet link was not read: dui reads the remote stylesheets that the initial document links or imports"
    } else {
        "stylesheet link does not resolve to a readable local artifact or declared resource"
    };
    let source = if sheet.is_truthy() {
        "cssom"
    } else {
        "unavailable-resource"
    };
    evidence("unreadable", source, &[("reason", fixed(reason))])
}
fn is_remote(url: &Address) -> bool {
    url.is_http() && !is_same(&url.origin(), &served::base_origin())
}
fn of_file(file: JsValue, href: &JsValue, document: &JsValue) -> Output<Object> {
    let url = Address::resolve(href, &document_base()?)?.href();
    let decision = decide(&file, &url, document)?;
    if !is(&get(&decision, "outcome")?, "accepted") {
        return refused("local-file", file, &decision);
    }
    match read_text(&file, "utf8") {
        Ok(css) => {
            let served = get(&decision, "contentType")?;
            let more = [("file", file), ("contentType", served), ("cssText", css)];
            evidence("readable", "local-file", &more)
        }
        Err(error) => {
            let why = fixed("local stylesheet could not be read: ")
                .unchecked_into::<JsString>()
                .concat(&message(&error)?.into());
            let more = [("file", file), ("reason", why.into())];
            evidence("unreadable", "local-file", &more)
        }
    }
}
fn of_copy(copy: &JsValue, url: &JsString) -> Output<Object> {
    let decision = remote_decision(copy, url)?;
    if !is(&get(&decision, "outcome")?, "accepted") {
        return refused("remote-resource", JsValue::UNDEFINED, &decision);
    }
    let more = [
        ("contentType", get(&decision, "contentType")?),
        ("finalUrl", get(copy, "finalUrl")?),
        ("sha256", get(copy, "sha256")?),
        ("cssText", get(copy, "body")?),
    ];
    evidence("readable", "remote-resource", &more)
}

/// Whether a sheet of the first document is another one now. `original` is what it was, and `first`
/// the evidence of a style element from before the first script.
pub fn has_changed(
    original: &JsValue,
    written: bool,
    disabled: bool,
    first: &JsValue,
    now: &JsValue,
) -> Output<bool> {
    if original.is_undefined() {
        return Ok(false);
    }
    Ok(written
        || get(original, "disabled")? != disabled
        || (!first.is_undefined() && get(first, "cssText")? != get(now, "cssText")?))
}

//! The received bytes as the page asks for them (XMLHttpRequest §3.7).
use super::rules::{Kind, marked_encoding};
use crate::{Output, call, construct, function, get, host, object, text::text};
use js_sys::{Array, JsString, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(raw_module = "whatwg-mimetype")]
extern "C" {
    #[wasm_bindgen(js_name = MIMEType)]
    pub type Mime;
    #[wasm_bindgen(static_method_of = Mime, js_class = "MIMEType", catch)]
    fn parse(text: &JsString) -> Result<Option<Mime>, JsValue>;
    #[wasm_bindgen(method, js_name = isXML)]
    fn is_xml(this: &Mime) -> bool;
    #[wasm_bindgen(method, js_name = isHTML)]
    pub fn is_html(this: &Mime) -> bool;
    #[wasm_bindgen(method, getter)]
    fn parameters(this: &Mime) -> Parameters;
    type Parameters;
    #[wasm_bindgen(method)]
    fn get(this: &Parameters, name: &str) -> Option<JsString>;
    #[wasm_bindgen(method)]
    fn set(this: &Parameters, name: &str, value: &JsString);
}
#[wasm_bindgen]
extern "C" {
    type TextDecoder;
    #[wasm_bindgen(constructor, catch)]
    fn new(label: &JsString) -> Result<TextDecoder, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn decode(this: &TextDecoder, bytes: &Uint8Array) -> Result<JsString, JsValue>;
}

pub fn parse_mime(text: &JsString) -> Output<Option<Mime>> {
    if text.length() == 0 {
        Ok(None)
    } else {
        Mime::parse(text)
    }
}
fn mime_or(text: Option<&JsString>, other: &str) -> Output<Mime> {
    if let Some(text) = text
        && let Some(mime) = parse_mime(text)?
    {
        return Ok(mime);
    }
    parse_mime(&other.into())?.ok_or_else(|| "a fixed type is not valid".into())
}

/// The type of the body: what the page says it is, or the header.
pub fn final_mime(header: Option<&JsString>, forced: Option<&JsString>) -> Output<Mime> {
    let response = mime_or(header, "text/xml")?;
    if forced.is_none() {
        return Ok(response);
    }
    let forced = mime_or(forced, "application/octet-stream")?;
    if let Some(charset) = response.parameters().get("charset")
        && charset.length() > 0
        && forced.parameters().get("charset").is_none()
    {
        forced.parameters().set("charset", &charset);
    }
    Ok(forced)
}

/// The decode algorithm of the Encoding standard: a byte order mark wins over the label.
pub fn decode(bytes: &Uint8Array, mime: &Mime) -> Output<JsString> {
    let first = [0, 1, 2].map(|index| (index < bytes.length()).then(|| bytes.get_index(index)));
    let label = match marked_encoding(first) {
        Some(name) => Some(name.into()),
        None => mime.parameters().get("charset"),
    };
    let named = label
        .filter(|label| label.length() > 0)
        .and_then(|label| TextDecoder::new(&label).ok());
    match named {
        Some(decoder) => decoder.decode(bytes),
        None => decode_utf8(bytes),
    }
}
fn decode_utf8(bytes: &Uint8Array) -> Output<JsString> {
    TextDecoder::new(&"utf-8".into())?.decode(bytes)
}

fn parsed_document(bytes: &Uint8Array, mime: &Mime) -> Output {
    let (html, xml) = (mime.is_html(), mime.is_xml());
    if !html && !xml {
        return Ok(JsValue::NULL);
    }
    let parser = construct(&function(&host::window(), "DOMParser")?, &[])?;
    let kind = if html { "text/html" } else { "application/xml" };
    let args = [decode(bytes, mime)?.into(), kind.into()];
    let parsed = call(&parser, "parseFromString", &args)?;
    let broken = xml && call(&parsed, "querySelector", &["parsererror".into()])?.is_truthy();
    Ok(if broken { JsValue::NULL } else { parsed })
}

/// The response object for a type that is not text. Its class belongs to the realm of the page.
pub fn response_object(kind: Kind, body: Option<Uint8Array>, mime: &Mime) -> Output {
    let window = host::window();
    let bytes = body
        .clone()
        .unwrap_or_else(|| Uint8Array::new_with_length(0));
    let copied = || {
        // Copy the visible bytes alone: a file can be a short view of a larger buffer.
        let buffer = construct(&function(&window, "ArrayBuffer")?, &[bytes.length().into()])?;
        let copy = construct(&function(&window, "Uint8Array")?, &[buffer])?;
        call(&copy, "set", &[bytes.clone().into()])?;
        Ok::<_, JsValue>(copy)
    };
    match kind {
        Kind::ArrayBuffer => get(&copied()?, "buffer"),
        Kind::Blob => {
            let facts = object(&[("type", text(mime)?.into())])?;
            let parts = Array::of1(&copied()?);
            construct(&function(&window, "Blob")?, &[parts.into(), facts.into()])
        }
        Kind::Json if body.is_some() => {
            let source = decode_utf8(&bytes)?.into();
            Ok(call(&get(&window, "JSON")?, "parse", &[source]).unwrap_or(JsValue::NULL))
        }
        Kind::Document if body.is_some() => parsed_document(&bytes, mime),
        Kind::Json | Kind::Document | Kind::Unset | Kind::Text => Ok(JsValue::NULL),
    }
}

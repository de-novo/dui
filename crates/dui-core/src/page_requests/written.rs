//! Turns an answer that a state writes down into what a server would have sent.

use super::{Answer, Request, RequestMode};
use serde_json::Value;

/// Statuses whose answers never have a body (Fetch §2.2.3).
const BODILESS: [u16; 3] = [204, 205, 304];

/// None when the entry is no written answer, such as the word `unknown`.
pub(super) fn answer(entry: &Value, request: &Request) -> Option<Answer> {
    let entry = entry.as_object()?;
    let body = entry.get("body");
    let status = match entry.get("status") {
        Some(status) => u16::try_from(status.as_u64()?).ok()?,
        None => {
            body?;
            200
        }
    };
    let text = |name: &str| entry.get(name).and_then(Value::as_str);
    let body = body
        .filter(|_| !BODILESS.contains(&status))
        .map(|body| match body {
            Value::String(text) => text.clone(),
            body => body.to_string(),
        });
    let mut headers = headers(entry.get("headers"));
    let typed = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let content_type = text("contentType").or(body.is_some().then_some("application/json"));
    if let Some(content_type) = content_type.filter(|_| !typed) {
        headers.push(("content-type".into(), content_type.into()));
    }
    let origin = match text("provenance") {
        None | Some("mock") => "written in the selected state",
        Some(text) => text.strip_prefix("mock:").unwrap_or(text).trim_start(),
    };
    Some(Answer {
        status,
        status_text: text("statusText").unwrap_or_default().into(),
        headers,
        // A HEAD request receives the headers of the answer alone.
        body: body
            .filter(|_| !request.method.eq_ignore_ascii_case("HEAD"))
            .map(String::into_bytes),
        opaque: request.mode == RequestMode::NoCors && request.is_cross_origin(),
        provenance: format!("mock: {origin}"),
    })
}

fn headers(written: Option<&Value>) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    for (name, value) in written.and_then(Value::as_object).into_iter().flatten() {
        let values = value
            .as_array()
            .map_or(std::slice::from_ref(value), Vec::as_slice);
        for value in values.iter().filter_map(Value::as_str) {
            headers.push((name.to_ascii_lowercase(), value.to_owned()));
        }
    }
    headers
}

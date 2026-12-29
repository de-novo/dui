//! Convert checker observations into model evidence. Only the host can resolve
//! live symbols and declarations. A candidate without a proof stays opaque.
use dui_core::source_model::{
    FetchRead, Location, Origin, SessionRead, SessionReadMechanism, SessionShapeProof,
    SessionWrite, TypeRef,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Consumer {
    shape: Value,
    proof: Option<SessionShapeProof>,
}

#[derive(Deserialize)]
struct Read {
    location: Location,
    mechanism: SessionReadMechanism,
    key: Option<String>,
    parsed: bool,
    consumers: Vec<Vec<Consumer>>,
}

fn structured(shape: &Value) -> bool {
    match shape["kind"].as_str() {
        Some("array" | "object") => true,
        Some("union") => shape["members"]
            .as_array()
            .is_some_and(|items| items.iter().any(structured)),
        _ => false,
    }
}

// A conflict inside one parse discards only that parse. Two independently
// proven parses of the same storage value must then agree as well.
fn unique_shape(mut evidence: impl Iterator<Item = Consumer>) -> Option<Consumer> {
    let first = evidence.next()?;
    evidence
        .all(|other| other.shape == first.shape)
        .then_some(first)
}

pub(super) fn read(row: &Value) -> Option<SessionRead> {
    let Read {
        location,
        mechanism,
        key,
        parsed,
        consumers,
    } = serde_json::from_value(row.clone()).ok()?;
    let candidates = consumers
        .into_iter()
        .filter_map(|group| unique_shape(group.into_iter()));
    let consumer = unique_shape(candidates).filter(|first| parsed || !structured(&first.shape));
    let (shape, proof) = consumer.map_or_else(
        || (json!({"kind":"string"}), None),
        |consumer| (consumer.shape, consumer.proof),
    );
    let unresolved = if mechanism == SessionReadMechanism::DocumentCookie {
        Some("document.cookie exposes an aggregate string; no key is statically proven".into())
    } else if key.is_none() {
        Some("storage or cookie key is dynamic or not a checker string literal".into())
    } else {
        None
    };
    Some(SessionRead {
        id: format!("{}#session-read.{}", location.file, location.start),
        mechanism,
        key,
        consumer_type: TypeRef::Unknown { text: None },
        consumer_shape: Some(shape),
        consumer_shape_proof: proof,
        origin: Origin::Compiler,
        location,
        unresolved,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Write {
    location: Location,
    mechanism: SessionReadMechanism,
    key: String,
    value_shape: Value,
}

pub(super) fn write(row: &Value) -> Option<SessionWrite> {
    let Write {
        location,
        mechanism,
        key,
        value_shape,
    } = serde_json::from_value(row.clone()).ok()?;
    if value_shape["kind"].as_str()? == "unknown" {
        return None;
    }
    Some(SessionWrite {
        id: format!("{}#session-write.{}", location.file, location.start),
        mechanism,
        key,
        value_shape,
        origin: Origin::Compiler,
        location,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fetch {
    location: Location,
    url: Option<String>,
    method: Option<String>,
    response_shape: Option<Value>,
}

pub(super) fn fetch(row: &Value) -> Option<FetchRead> {
    let Fetch {
        location,
        url,
        method,
        response_shape,
    } = serde_json::from_value(row.clone()).ok()?;
    let response_shape = response_shape.filter(|shape| shape["kind"] != "unknown");
    let mut reasons = Vec::new();
    if url.is_none() {
        reasons.push("fetch URL is dynamic or not a checker string literal");
    }
    if response_shape.is_none() {
        reasons.push("fetch JSON body consumer type is not proven");
    }
    Some(FetchRead {
        id: format!("{}#fetch-read.{}", location.file, location.start),
        url,
        method,
        response_shape,
        origin: Origin::Compiler,
        location,
        unresolved: (!reasons.is_empty()).then(|| reasons.join("; ")),
    })
}

use super::{binding::Api, flow::Flow, source::Source};
use dui_ports::CompilerFileFacts;

impl Source {
    pub fn browser(&self, api: &Api<'_>, facts: &mut CompilerFileFacts) {
        let flow = Flow::new(self, api);
        for &n in &self.order {
            let node = &self[n];
            if self.property(n, "cookie") {
                let parent = &self[node.parent];
                if !(parent.kind == "BinaryExpression" && parent.left == n)
                    && flow.member(n, "Document", &["cookie"])
                {
                    facts.session_reads.extend(read(&json!({
                        "location": self.location(api, n),
                        "mechanism": "documentCookie",
                        "parsed": false,
                        "consumers": []
                    })));
                }
            }
            if node.kind != "CallExpression" || node.arguments.is_empty() {
                continue;
            }
            let callee = &self[node.expression];
            let property = callee.kind == "PropertyAccessExpression";
            let member = if property {
                self[callee.name].text.as_str()
            } else if callee.kind == "Identifier" {
                &callee.text
            } else {
                continue;
            };
            let arg = node.arguments[0];
            if member == "fetch" && flow.member(callee.id, "", &["fetch"]) {
                facts.fetch_reads.extend(fetch(&json!({
                    "url": api.literal_string(arg),
                    "method": self.method(api, n),
                    "responseShape": self.response(api, n),
                    "location": self.location(api, n)
                })));
                continue;
            }
            if !property {
                continue;
            }
            let owner = match member {
                "getItem" | "setItem" => "Storage",
                "get" | "getAll" => "CookieStore",
                _ => continue,
            };
            if !flow.member(callee.id, owner, &[member]) {
                continue;
            }
            let Some(global) = flow.global(callee.expression) else {
                continue;
            };
            if !matches!(
                (owner, global.as_str()),
                ("Storage", "localStorage" | "sessionStorage") | ("CookieStore", "cookieStore")
            ) {
                continue;
            }
            let key = api.literal_string(arg);
            if member == "setItem" {
                if key.is_string()
                    && let Some(&value) = node.arguments.get(1)
                    && let Some(shape) = flow.serialized(value)
                {
                    facts.session_writes.extend(write(&json!({
                        "location": self.location(api, n),
                        "mechanism": global,
                        "key": key,
                        "valueShape": shape
                    })));
                }
            } else {
                let (parsed, consumers) = flow.consumers(n);
                facts.session_reads.extend(read(&json!({
                    "location": self.location(api, n),
                    "mechanism": global,
                    "key": key,
                    "parsed": parsed,
                    "consumers": consumers
                })));
            }
        }
    }
}

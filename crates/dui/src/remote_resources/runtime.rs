//! The remote resources an application asks for while it runs.
use super::{
    RemoteDocumentResources, cross_origin,
    intake::{Lane, Request, RuntimeIntake, Source},
    sort_remote_records,
};
use dui_built_css::remote;
use dui_core::source_model as sm;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn runtime_kind(value: &str) -> Option<sm::RemoteResourceKind> {
    match value {
        "fetch" => Some(sm::RemoteResourceKind::Fetch),
        "XMLHttpRequest" | "xmlhttprequest" | "xml-http-request" => {
            Some(sm::RemoteResourceKind::XmlHttpRequest)
        }
        "img" | "image" => Some(sm::RemoteResourceKind::Img),
        "svg-image" => Some(sm::RemoteResourceKind::SvgImage),
        "svg-use" => Some(sm::RemoteResourceKind::SvgUse),
        "icon" => Some(sm::RemoteResourceKind::Icon),
        "font" | "fontface" | "font-face" => Some(sm::RemoteResourceKind::Font),
        _ => None,
    }
}

pub(super) fn is_runtime_kind(kind: sm::RemoteResourceKind) -> bool {
    matches!(
        kind,
        sm::RemoteResourceKind::Fetch
            | sm::RemoteResourceKind::XmlHttpRequest
            | sm::RemoteResourceKind::Img
            | sm::RemoteResourceKind::SvgImage
            | sm::RemoteResourceKind::SvgUse
            | sm::RemoteResourceKind::Icon
            | sm::RemoteResourceKind::Font
    )
}

fn absolute_without_fragment(raw: &str) -> Option<String> {
    let mut url = url::Url::parse(raw).ok()?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn same_remote_resource(left: &sm::RemoteResource, right: &sm::RemoteResource) -> bool {
    left.url == right.url
        && left.kind == right.kind
        && left.sha256 == right.sha256
        && left.final_url == right.final_url
}

pub(super) fn is_initial_remote_resource(
    resource: &sm::RemoteResource,
    initial_records: &[sm::RemoteResource],
) -> bool {
    initial_records
        .iter()
        .any(|initial| same_remote_resource(initial, resource))
}

/// Provenance for the responses one execution actually consumed. Runtime responses can be
/// fetched speculatively for requests an earlier round parked; an application fallback that
/// the final round never fires must not become model provenance merely because its bytes are
/// in the cache. Stylesheet records and the initial document's declarative font records are
/// initial-document input and stay as before; a runtime font record does not.
pub fn records_read_by_execution(
    records: &[sm::RemoteResource],
    execution_output: &Value,
    initial_records: &[sm::RemoteResource],
) -> Vec<sm::RemoteResource> {
    let mut consumed =
        std::collections::BTreeSet::<(String, sm::RemoteResourceKind, Option<String>)>::new();
    for status in ["answered", "failed"] {
        for entry in execution_output
            .pointer(&format!("/network/{status}"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if entry.get("source").and_then(Value::as_str) != Some("remote-resource") {
                continue;
            }
            let Some(kind) = entry
                .get("type")
                .and_then(Value::as_str)
                .and_then(runtime_kind)
            else {
                continue;
            };
            let Some(url) = entry
                .get("url")
                .and_then(Value::as_str)
                .and_then(absolute_without_fragment)
            else {
                continue;
            };
            let sha256 = entry
                .get("sha256")
                .and_then(Value::as_str)
                .map(str::to_owned);
            consumed.insert((url, kind, sha256));
        }
    }
    let mut out = records
        .iter()
        .filter(|resource| {
            if !is_runtime_kind(resource.kind)
                || is_initial_remote_resource(resource, initial_records)
            {
                return true;
            }
            let Some(url) = absolute_without_fragment(&resource.url) else {
                return false;
            };
            consumed
                .iter()
                .any(|(consumed_url, consumed_kind, consumed_sha)| {
                    *consumed_url == url
                        && *consumed_kind == resource.kind
                        && consumed_sha
                            .as_deref()
                            .is_none_or(|sha256| sha256 == resource.sha256)
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    sort_remote_records(&mut out);
    out
}

/// The shell replays one fixed request shape, so a request whose author set any header is
/// not the request the shell would make: a credential header carries identity, and any other
/// non-safelisted header would make a browser send a CORS preflight whose outcome is not
/// modeled. Such a request stays pending with its reason.
fn request_has_author_headers(entry: &Value) -> bool {
    // Older workers reported an array. An ambiguous flag or conflicting
    // legacy record must never authorize replay.
    if entry
        .get("hasAuthorHeaders")
        .is_some_and(|flag| flag != false)
    {
        return true;
    }
    match entry.get("headers") {
        None | Some(Value::Null) => false,
        Some(Value::Array(headers)) => !headers.is_empty(),
        Some(_) => true,
    }
}

fn declared_resource_exists(
    resources: Option<&Map<String, Value>>,
    raw: &str,
    absolute: &url::Url,
) -> bool {
    let Some(resources) = resources else {
        return false;
    };
    let mut keys = vec![
        raw.to_owned(),
        absolute.to_string(),
        absolute.path().to_owned(),
    ];
    if let Some(query) = absolute.query() {
        keys.push(format!("{}?{query}", absolute.path()));
    }
    keys.iter().any(|key| resources.contains_key(key))
}

pub(super) fn eligible_runtime_request(
    entry: &Value,
    base: &url::Url,
    declared: Option<&Map<String, Value>>,
) -> Option<(url::Url, sm::RemoteResourceKind)> {
    let kind = runtime_kind(entry.get("type").and_then(Value::as_str)?)?;
    let raw = entry.get("url").and_then(Value::as_str)?;
    let mut url = base.join(raw).or_else(|_| url::Url::parse(raw)).ok()?;
    url.set_fragment(None);
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    if !matches!(url.scheme(), "http" | "https") || !cross_origin(&url, base) {
        return None;
    }
    if entry.get("method").and_then(Value::as_str).unwrap_or("GET") != "GET"
        || entry.get("hasBody").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let credentials = entry.get("credentials").and_then(Value::as_str);
    let explicit = entry
        .get("explicitCredentials")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if credentials == Some("include") && explicit {
        return None;
    }
    if entry.get("withCredentials").and_then(Value::as_bool) == Some(true)
        || request_has_author_headers(entry)
        || declared_resource_exists(declared, raw, &url)
    {
        return None;
    }
    Some((url, kind))
}

/// Read newly discovered runtime requests after one execution. Only requests that are
/// eligible from Fetch-standard facts reach the shared bounded intake; everything else is
/// left for the executor to report as pending with its reason.
pub fn read_runtime_resources(
    execution_output: &Value,
    served: bool,
    base_url: &str,
    worker_state: &Value,
    prior_records: &[sm::RemoteResource],
    initial_records: &[sm::RemoteResource],
) -> RemoteDocumentResources {
    let pending = execution_output.pointer("/network/pending");
    read_requests(
        pending
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice),
        served,
        base_url,
        worker_state,
        (prior_records, initial_records),
        &remote::fetch_all,
    )
}

/// Reads what `pending` asks for from `source`. The records are those of earlier rounds and,
/// among them, those of the initial document.
pub(super) fn read_requests(
    pending: &[Value],
    served: bool,
    base_url: &str,
    worker_state: &Value,
    (prior_records, initial_records): (&[sm::RemoteResource], &[sm::RemoteResource]),
    source: Source<'_>,
) -> RemoteDocumentResources {
    let Ok(base) = url::Url::parse(base_url) else {
        return RemoteDocumentResources::default();
    };
    let declared = worker_state
        .pointer("/environment/resources")
        .and_then(Value::as_object);
    let mut wanted: BTreeMap<String, BTreeSet<sm::RemoteResourceKind>> = BTreeMap::new();
    for entry in pending {
        if let Some((url, kind)) = eligible_runtime_request(entry, &base, declared) {
            // On a served page only elements may load public assets. A script asking
            // for the same URL still needs a declared or derived answer.
            if served
                && matches!(
                    kind,
                    sm::RemoteResourceKind::Fetch | sm::RemoteResourceKind::XmlHttpRequest
                )
            {
                continue;
            }
            wanted.entry(url.to_string()).or_default().insert(kind);
        }
    }
    let mut requests = Vec::new();
    for (url, mut kinds) in wanted {
        if kinds.remove(&sm::RemoteResourceKind::Font) {
            requests.push(Request {
                lane: Lane::Font,
                url: url.clone(),
                kinds: vec![sm::RemoteResourceKind::Font],
            });
        }
        if !kinds.is_empty() {
            requests.push(Request {
                lane: Lane::Other,
                url,
                kinds: kinds.into_iter().collect(),
            });
        }
    }
    RuntimeIntake::new(worker_state, prior_records, initial_records).read_all(&requests, source)
}

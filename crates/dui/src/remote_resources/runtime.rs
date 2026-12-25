//! The remote resources an application asks for while it runs.
use super::{
    RemoteDocumentResources, cross_origin, record, sort_remote_records, unavailable_entry,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_built_css::remote;
use dui_core::source_model as sm;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Bounds for runtime resource reads. They are deliberately independent of the stylesheet
/// and font budgets: one is initial document input, the other is application runtime input.
pub(super) const MAX_RUNTIME_RESOURCES: usize = 96;
pub(super) const MAX_RUNTIME_RESOURCE_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const MAX_TOTAL_RUNTIME_RESOURCE_BYTES: u64 = 32 * 1024 * 1024;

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

fn is_runtime_kind(kind: sm::RemoteResourceKind) -> bool {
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

fn is_initial_remote_resource(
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

fn record_with_kind(
    template: &sm::RemoteResource,
    kind: sm::RemoteResourceKind,
) -> sm::RemoteResource {
    sm::RemoteResource {
        kind,
        ..template.clone()
    }
}

fn record_from_worker_entry(
    url: &str,
    entry: &Value,
    kind: sm::RemoteResourceKind,
) -> Option<sm::RemoteResource> {
    let sha256 = entry.get("sha256").and_then(Value::as_str)?.to_owned();
    Some(sm::RemoteResource {
        url: url.to_owned(),
        final_url: entry
            .get("finalUrl")
            .and_then(Value::as_str)
            .unwrap_or(url)
            .to_owned(),
        kind,
        content_type: entry
            .get("contentType")
            .and_then(Value::as_str)
            .map(str::to_owned),
        access_control_allow_origin: entry
            .get("accessControlAllowOrigin")
            .and_then(Value::as_str)
            .map(str::to_owned),
        request_origin: entry
            .get("requestOrigin")
            .and_then(Value::as_str)
            .map(str::to_owned),
        sha256: sha256.clone(),
        bytes: entry
            .get("bytes")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        fetched_at: entry
            .get("fetchedAt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        asset: format!("remote-{sha256}"),
    })
}

fn worker_entry(resource: &remote::RemoteResource) -> Value {
    json!({
        "status":"fetched",
        "bodyBase64":STANDARD.encode(&resource.bytes),
        "contentType":resource.content_type,
        "accessControlAllowOrigin":resource.access_control_allow_origin,
        "requestOrigin":resource.request_origin,
        "finalUrl":resource.final_url,
        "sha256":resource.sha256,
        "bytes":resource.bytes.len(),
        "fetchedAt":resource.fetched_at,
    })
}

/// A font is read in CORS mode and the other kinds are not, so one URL can have two answers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lane {
    Font,
    Other,
}

impl Lane {
    fn limits(self) -> (u64, remote::RequestMode) {
        match self {
            Lane::Font => (remote::MAX_FONT_BYTES, remote::RequestMode::Cors),
            Lane::Other => (MAX_RUNTIME_RESOURCE_BYTES, remote::RequestMode::NoCors),
        }
    }

    /// The answers of earlier rounds, as the worker received them.
    fn earlier(self, worker_state: &Value) -> Option<&Map<String, Value>> {
        worker_state
            .pointer(match self {
                Lane::Font => "/environment/remoteFontResources",
                Lane::Other => "/environment/remoteResources",
            })
            .and_then(Value::as_object)
    }
}

/// Reads runtime resources within the bounds that all rounds of one document share.
struct RuntimeIntake<'a> {
    out: RemoteDocumentResources,
    worker_state: &'a Value,
    prior_records: &'a [sm::RemoteResource],
    known: BTreeSet<(String, sm::RemoteResourceKind)>,
    count: usize,
    bytes: u64,
}

impl<'a> RuntimeIntake<'a> {
    fn new(
        worker_state: &'a Value,
        prior_records: &'a [sm::RemoteResource],
        initial_records: &[sm::RemoteResource],
    ) -> Self {
        let mut intake = Self {
            out: RemoteDocumentResources::default(),
            worker_state,
            prior_records,
            known: BTreeSet::new(),
            count: 0,
            bytes: 0,
        };
        let mut urls = BTreeSet::new();
        let mut blobs = BTreeSet::new();
        for resource in prior_records.iter().filter(|resource| {
            is_runtime_kind(resource.kind) && !is_initial_remote_resource(resource, initial_records)
        }) {
            intake.known.insert((resource.url.clone(), resource.kind));
            urls.insert(&resource.url);
            if blobs.insert(&resource.sha256) {
                intake.bytes = intake.bytes.saturating_add(resource.bytes);
            }
        }
        intake.count = urls.len();
        intake
    }

    fn answer(&mut self, lane: Lane, url: &str, entry: Value) {
        let target = match lane {
            Lane::Font => &mut self.out.font_worker,
            Lane::Other => &mut self.out.worker,
        };
        target.insert(url.to_owned(), entry);
    }

    fn unavailable(&mut self, lane: Lane, url: &str, reason: &str) {
        self.out.unavailable.push(format!("{url}: {reason}"));
        self.answer(lane, url, unavailable_entry(reason));
    }

    fn read(&mut self, lane: Lane, url: &str, kinds: &[sm::RemoteResourceKind]) {
        if let Some(entry) = lane
            .earlier(self.worker_state)
            .and_then(|entries| entries.get(url))
        {
            self.reuse(lane, url, entry, kinds);
            return;
        }
        if self.count >= MAX_RUNTIME_RESOURCES || self.bytes >= MAX_TOTAL_RUNTIME_RESOURCE_BYTES {
            self.unavailable(lane, url, "the runtime remote resource bound was exceeded");
            return;
        }
        let (limit, mode) = lane.limits();
        let resource = match remote::fetch(url, limit, mode) {
            Ok(resource) => resource,
            Err(reason) => {
                self.unavailable(lane, url, &reason);
                return;
            }
        };
        let total = self.bytes.saturating_add(resource.bytes.len() as u64);
        if total > MAX_TOTAL_RUNTIME_RESOURCE_BYTES {
            self.unavailable(
                lane,
                url,
                "the runtime remote resource byte bound was exceeded",
            );
            return;
        }
        self.count += 1;
        self.bytes = total;
        for &kind in kinds {
            if self.known.insert((url.to_owned(), kind)) {
                self.out.records.push(record(&resource, kind));
            }
        }
        self.answer(lane, url, worker_entry(&resource));
    }

    /// Records an answer of an earlier round for the kinds that did not ask for it then.
    fn reuse(&mut self, lane: Lane, url: &str, entry: &Value, kinds: &[sm::RemoteResourceKind]) {
        if entry.get("status").and_then(Value::as_str) != Some("fetched") {
            return;
        }
        for &kind in kinds {
            if !self.known.insert((url.to_owned(), kind)) {
                continue;
            }
            let template = self.prior_records.iter().find(|resource| {
                resource.url == url && (lane == Lane::Other || resource.kind == kind)
            });
            self.out.records.extend(
                template
                    .map(|template| record_with_kind(template, kind))
                    .or_else(|| record_from_worker_entry(url, entry, kind)),
            );
        }
    }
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
    let Ok(base) = url::Url::parse(base_url) else {
        return RemoteDocumentResources::default();
    };
    let declared = worker_state
        .pointer("/environment/resources")
        .and_then(Value::as_object);
    let mut wanted: BTreeMap<String, BTreeSet<sm::RemoteResourceKind>> = BTreeMap::new();
    for entry in execution_output
        .pointer("/network/pending")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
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
    let mut intake = RuntimeIntake::new(worker_state, prior_records, initial_records);
    for (url, mut kinds) in wanted {
        if kinds.remove(&sm::RemoteResourceKind::Font) {
            intake.read(Lane::Font, &url, &[sm::RemoteResourceKind::Font]);
        }
        if !kinds.is_empty() {
            intake.read(Lane::Other, &url, &kinds.into_iter().collect::<Vec<_>>());
        }
    }
    sort_remote_records(&mut intake.out.records);
    intake.out.sorted()
}

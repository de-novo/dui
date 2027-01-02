//! Takes the resources of a running application into its document, within the bounds that all
//! rounds of one document share.
use super::{
    RemoteDocumentResources, record,
    runtime::{is_initial_remote_resource, is_runtime_kind},
    sort_remote_records, unavailable_entry,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_built_css::remote;
use dui_core::source_model as sm;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Bounds for runtime resource reads. They are deliberately independent of the stylesheet
/// and font budgets: one is initial document input, the other is application runtime input.
pub(super) const MAX_RUNTIME_RESOURCES: usize = 96;
pub(super) const MAX_RUNTIME_RESOURCE_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const MAX_TOTAL_RUNTIME_RESOURCE_BYTES: u64 = 32 * 1024 * 1024;

const COUNT_EXCEEDED: &str = "the runtime remote resource bound was exceeded";
const BYTES_EXCEEDED: &str = "the runtime remote resource byte bound was exceeded";

/// Whether one of `unavailable` found no room among the files before it.
pub fn exceeds_bounds(unavailable: &[String]) -> bool {
    unavailable
        .iter()
        .any(|reason| reason.ends_with(COUNT_EXCEEDED) || reason.ends_with(BYTES_EXCEEDED))
}

/// Gives the result for each wanted resource in the order of the list, until told to stop.
pub(super) type Source<'s> = &'s dyn Fn(
    &[remote::Wanted<'_>],
    &mut dyn FnMut(usize, Result<remote::RemoteResource, String>) -> bool,
);

/// One response that the application asked for, as each of `kinds`.
pub(super) struct Request {
    pub(super) lane: Lane,
    pub(super) url: String,
    pub(super) kinds: Vec<sm::RemoteResourceKind>,
}

impl Request {
    fn wanted(&self) -> remote::Wanted<'_> {
        let (max_bytes, mode) = self.lane.limits();
        remote::Wanted {
            url: &self.url,
            max_bytes,
            mode,
            name: if self.kinds.iter().any(|kind| kind.is_picture()) {
                remote::AskAs::Dui
            } else {
                remote::AskAs::Browser
            },
        }
    }
}

/// A font is read in CORS mode and the other kinds are not, so one URL can have two answers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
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

/// Reads runtime resources within the bounds that all rounds of one document share.
pub(super) struct RuntimeIntake<'a> {
    out: RemoteDocumentResources,
    worker_state: &'a Value,
    prior_records: &'a [sm::RemoteResource],
    known: BTreeSet<(String, sm::RemoteResourceKind)>,
    count: usize,
    bytes: u64,
}

impl<'a> RuntimeIntake<'a> {
    pub(super) fn new(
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

    fn answer(&mut self, request: &Request, entry: Value) {
        let target = match request.lane {
            Lane::Font => &mut self.out.font_worker,
            Lane::Other => &mut self.out.worker,
        };
        target.insert(request.url.clone(), entry);
    }

    fn unavailable(&mut self, request: &Request, reason: &str) {
        let url = &request.url;
        self.out.unavailable.push(format!("{url}: {reason}"));
        self.answer(request, unavailable_entry(reason));
    }

    /// Reads everything of `requests` from `source`. What fits within the bounds is decided in
    /// their order, whichever answer comes first.
    pub(super) fn read_all(
        mut self,
        requests: &[Request],
        source: Source<'_>,
    ) -> RemoteDocumentResources {
        let state = self.worker_state;
        let mut asked = Vec::new();
        for request in requests {
            let earlier = request.lane.earlier(state);
            match earlier.and_then(|entries| entries.get(&request.url)) {
                Some(entry) => self.reuse(request, entry),
                None => asked.push(request),
            }
        }
        let mut rest = asked.as_slice();
        while !rest.is_empty() && !self.is_full() {
            // One that fails leaves its place to the next, so what may still fit is asked again.
            let (now, _) = rest.split_at(rest.len().min(MAX_RUNTIME_RESOURCES - self.count));
            let wanted: Vec<_> = now.iter().map(|request| request.wanted()).collect();
            let mut taken = 0;
            source(&wanted, &mut |index, result| {
                self.take(now[index], result);
                taken = index + 1;
                !self.is_full()
            });
            if taken == 0 {
                break;
            }
            rest = &rest[taken..];
        }
        for request in rest {
            self.unavailable(request, COUNT_EXCEEDED);
        }
        sort_remote_records(&mut self.out.records);
        self.out.sorted()
    }

    fn is_full(&self) -> bool {
        self.count >= MAX_RUNTIME_RESOURCES || self.bytes >= MAX_TOTAL_RUNTIME_RESOURCE_BYTES
    }

    fn take(&mut self, request: &Request, result: Result<remote::RemoteResource, String>) {
        let resource = match result {
            Ok(resource) => resource,
            Err(reason) => return self.unavailable(request, &reason),
        };
        let total = self.bytes.saturating_add(resource.bytes.len() as u64);
        if total > MAX_TOTAL_RUNTIME_RESOURCE_BYTES {
            return self.unavailable(request, BYTES_EXCEEDED);
        }
        self.count += 1;
        self.bytes = total;
        for &kind in &request.kinds {
            if self.known.insert((request.url.clone(), kind)) {
                self.out.records.push(record(&resource, kind));
            }
        }
        self.answer(request, worker_entry(&resource));
    }

    /// Records an answer of an earlier round for the kinds that did not ask for it then.
    fn reuse(&mut self, request: &Request, entry: &Value) {
        let Request { lane, url, kinds } = request;
        if entry.get("status").and_then(Value::as_str) != Some("fetched") {
            return;
        }
        for &kind in kinds {
            if !self.known.insert((url.clone(), kind)) {
                continue;
            }
            let template = self.prior_records.iter().find(|resource| {
                resource.url == *url && (*lane == Lane::Other || resource.kind == kind)
            });
            self.out.records.extend(
                template
                    .map(|template| record_with_kind(template, kind))
                    .or_else(|| record_from_worker_entry(url, entry, kind)),
            );
        }
    }
}

#[cfg(test)]
mod tests;

//! Owns what the page requested and received during one visit.

use super::{
    api_evidence::TrackedApiRequest, api_rules::ApiRules, request_policy::ApiMode,
    request_policy::is_api_resource_type,
};
use dui_core::model::{ApiResponseProvenance, ResponseBodyDigest};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Traffic {
    requests: BTreeSet<String>,
    /// Requests answered with a mock.
    fulfilled: BTreeSet<String>,
    responses: BTreeMap<String, u16>,
    /// Fetch/XHR responses with 401, 403 or 5xx, by URL.
    api_errors: BTreeMap<String, u16>,
    response_ids: BTreeMap<String, Value>,
    /// Fetch/XHR `Network.responseReceived` `(requestId, status)` pairs, by URL.
    api_response_ids: BTreeMap<String, (String, u16)>,
    /// Tracked runtime API requests, keyed by API label/path.
    tracked_api_requests: BTreeMap<String, TrackedApiRequest>,
    live_api_requests: BTreeSet<String>,
    blocked_mutations: BTreeSet<String>,
    api_provenance: BTreeMap<String, &'static str>,
    /// Live proxy requests still waiting for the API, and the ones that failed.
    proxy_pending: BTreeSet<String>,
    proxy_failures: BTreeMap<String, String>,
}

/// What is known about the response to one API request of the screen.
pub(super) struct ConsumedResponse {
    pub(super) request: TrackedApiRequest,
    pub(super) api_response_id: Option<(String, u16)>,
    /// The response of the same URL when it was not seen as a script's request.
    pub(super) fallback_id: Option<String>,
    pub(super) observed_status: Option<u16>,
    pub(super) used_mock: bool,
}

/// A request that the page sent.
#[derive(Clone, Copy)]
pub(super) struct ApiCall<'a> {
    pub(super) url: &'a str,
    pub(super) http_method: &'a str,
}

impl ApiCall<'_> {
    fn tracked(self, provenance: ApiResponseProvenance) -> TrackedApiRequest {
        TrackedApiRequest {
            url: self.url.to_owned(),
            http_method: self.http_method.to_owned(),
            provenance,
            fallback_status: None,
            fallback_body: None,
        }
    }
}

impl Traffic {
    pub(super) fn requested(&mut self, url: &str) {
        self.requests.insert(url.to_owned());
    }

    pub(super) fn answered_with_mock(
        &mut self,
        call: ApiCall<'_>,
        origin: &str,
        digest: ResponseBodyDigest,
    ) {
        self.requested(call.url);
        self.fulfilled.insert(call.url.to_owned());
        let label = call.url.strip_prefix(origin).unwrap_or(call.url).to_owned();
        self.api_provenance.insert(label.clone(), "mock");
        self.tracked_api_requests.insert(
            label,
            TrackedApiRequest {
                fallback_status: Some(200),
                fallback_body: Some(digest),
                ..call.tracked(ApiResponseProvenance::Mock)
            },
        );
    }

    pub(super) fn blocked_mutation(&mut self, call: ApiCall<'_>, label: String) {
        self.blocked_mutations
            .insert(format!("{} {label}", call.http_method));
        self.api_provenance
            .insert(label.clone(), "blocked-mutation");
        self.tracked_api_requests
            .entry(label)
            .or_insert_with(|| call.tracked(ApiResponseProvenance::BlockedMutation));
    }

    pub(super) fn sent_to_live_api(
        &mut self,
        call: ApiCall<'_>,
        label: String,
        record_evidence: bool,
    ) {
        self.live_api_requests.insert(label.clone());
        self.api_provenance.insert(label.clone(), "live-api");
        if record_evidence {
            self.tracked_api_requests
                .insert(label, call.tracked(ApiResponseProvenance::LiveApi));
        }
    }

    pub(super) fn sent_to_own_origin(&mut self, call: ApiCall<'_>, path: &str) {
        self.tracked_api_requests.insert(
            path.to_owned(),
            call.tracked(ApiResponseProvenance::SameOrigin),
        );
    }

    /// Records a `Network.responseReceived` event.
    pub(super) fn received(&mut self, event: &Value) {
        let response = &event["response"];
        let (Some(url), Some(code)) = (response["url"].as_str(), response["status"].as_u64())
        else {
            return;
        };
        let status = code as u16;
        let resource_type = event["type"].as_str();
        if resource_type != Some("Preflight") {
            self.responses.insert(url.to_owned(), status);
            self.response_ids
                .insert(url.to_owned(), event["requestId"].clone());
        }
        if is_api_resource_type(resource_type) {
            self.note_api_status(url, status);
            if let Some(request_id) = event["requestId"].as_str() {
                self.api_response_ids
                    .insert(url.to_owned(), (request_id.to_owned(), status));
            }
        }
    }

    fn note_api_status(&mut self, url: &str, status: u16) {
        if matches!(status, 401 | 403) || status >= 500 {
            self.api_errors.insert(url.to_owned(), status);
        }
    }

    pub(super) fn proxy_started(&mut self, url: &str) {
        self.proxy_pending.insert(url.to_owned());
    }

    pub(super) fn proxy_finished(
        &mut self,
        url: String,
        outcome: std::result::Result<u16, String>,
        record_api_error: bool,
    ) {
        self.proxy_pending.remove(&url);
        match outcome {
            Ok(status) => {
                if record_api_error {
                    self.note_api_status(&url, status);
                }
                self.responses.insert(url, status);
            }
            Err(reason) => {
                self.proxy_failures.insert(url, reason);
            }
        }
    }

    pub(super) fn response_id(&self, url: &str) -> Option<&Value> {
        self.response_ids.get(url)
    }

    pub(super) fn used_mock(&self, url: &str) -> bool {
        self.fulfilled.contains(url)
    }

    /// The tracked API requests and the paths the spec names, with what answered them.
    pub(super) fn consumed_responses(
        &self,
        spec: &Value,
        origin: &str,
    ) -> BTreeMap<String, ConsumedResponse> {
        let required = spec["requiredRequests"].as_array().into_iter().flatten();
        let checked = spec["responseChecks"].as_object().into_iter().flatten();
        let named: BTreeSet<&str> = required
            .filter_map(Value::as_str)
            .chain(checked.map(|(path, _)| path.as_str()))
            .collect();
        let mut requests = self.tracked_api_requests.clone();
        for path in &named {
            if !requests.contains_key(*path)
                && let Some(request) = self.untracked_request(format!("{origin}{path}"))
            {
                requests.insert((*path).to_owned(), request);
            }
        }
        requests
            .into_iter()
            .map(|(label, request)| {
                let allow_fallback = request.provenance == ApiResponseProvenance::Mock
                    || named.contains(label.as_str());
                let fallback_id = allow_fallback
                    .then(|| self.response_ids.get(&request.url)?.as_str())
                    .flatten()
                    .map(str::to_owned);
                let response = ConsumedResponse {
                    api_response_id: self.api_response_ids.get(&request.url).cloned(),
                    fallback_id,
                    observed_status: self.responses.get(&request.url).copied(),
                    used_mock: self.used_mock(&request.url),
                    request,
                };
                (label, response)
            })
            .collect()
    }

    /// A request that got a response without being tracked as an API request.
    fn untracked_request(&self, url: String) -> Option<TrackedApiRequest> {
        let was_answered = self.api_response_ids.contains_key(&url)
            || self.response_ids.contains_key(&url)
            || self.responses.contains_key(&url);
        let provenance = if self.used_mock(&url) {
            ApiResponseProvenance::Mock
        } else {
            ApiResponseProvenance::SameOrigin
        };
        let call = ApiCall {
            url: &url,
            http_method: "GET",
        };
        was_answered.then(|| call.tracked(provenance))
    }

    /// Whether every required path answered with a success status.
    pub(super) fn required_requests_succeeded(&self, spec: &Value, origin: &str) -> bool {
        spec["requiredRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|path| {
                path.as_str().is_some_and(|path| {
                    self.responses
                        .get(&format!("{origin}{path}"))
                        .is_some_and(|status| (200..300).contains(status))
                })
            })
    }

    /// Adds the requests, responses and API outcomes of this visit to a screen's observation.
    pub(super) fn report(&self, observation: &mut Value, rules: &ApiRules) {
        let origin = rules.allowed_origin.as_str();
        let own_path = |url: &'_ String| url.strip_prefix(origin).map(str::to_owned);
        let not_asset = |path: &String| !path.starts_with("/assets/");
        observation["responses"] = json!(
            self.responses
                .iter()
                .filter_map(|(url, status)| Some((own_path(url).filter(not_asset)?, *status)))
                .collect::<BTreeMap<_, _>>()
        );
        // Live proxy requests still waiting for the API when the screen was captured, and the
        // ones that failed (timeout or connection error), by page path.
        let page_path = |url: &String| own_path(url).unwrap_or_else(|| url.clone());
        if !self.proxy_pending.is_empty() {
            observation["apiPending"] =
                json!(self.proxy_pending.iter().map(page_path).collect::<Vec<_>>());
        }
        if !self.proxy_failures.is_empty() {
            observation["apiFailures"] = json!(
                self.proxy_failures
                    .iter()
                    .map(|(url, reason)| (page_path(url), reason.clone()))
                    .collect::<BTreeMap<_, _>>()
            );
        }
        observation["apiErrors"] = json!(
            self.api_errors
                .iter()
                .filter_map(|(url, status)| Some((api_error_label(url, rules)?, *status)))
                .collect::<BTreeMap<_, _>>()
        );
        observation["fulfilledMocks"] = json!(
            self.fulfilled
                .iter()
                .filter_map(own_path)
                .collect::<Vec<_>>()
        );
        observation["requests"] = json!(
            self.requests
                .iter()
                .filter_map(own_path)
                .filter(not_asset)
                .collect::<Vec<_>>()
        );
        if rules.mode != ApiMode::Mock {
            observation["apiMode"] = json!(rules.mode.as_str());
            observation["liveApiRequests"] = json!(self.live_api_requests);
            observation["blockedMutations"] = json!(self.blocked_mutations);
            observation["apiProvenance"] = json!(self.api_provenance);
        }
    }
}

/// Names a failed API call: same-origin as a path, the live API origin as a URL.
fn api_error_label(url: &str, rules: &ApiRules) -> Option<String> {
    let below = |base: &str| url.strip_prefix(base);
    if let Some(path) = below(&rules.allowed_origin).filter(|path| path.starts_with('/')) {
        return Some(path.to_owned());
    }
    let rest = below(rules.base_url.as_deref()?)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| url.to_owned())
}

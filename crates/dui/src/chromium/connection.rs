//! Owns the running browser and answering what it asks while a command waits.

use super::{
    Result,
    api_evidence::TrackedApiRequest,
    cdp::{CdpWriter, cdp_read_timeout, read_cdp_message},
    live_proxy::{ProxyDone, forward_live_http},
    request_policy::{
        ApiMode, PausedRequest, PausedRequestAction, classify_paused_request, is_api_resource_type,
        is_static_asset_path,
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap, io::BufReader, os::unix::net::UnixStream, process::Child, time::Duration,
};

pub struct Browser {
    pub(super) child: Child,
    /// The Chrome process and its profile, killed and removed if dui is interrupted.
    pub(super) _interrupt: [crate::interrupt::Guard; 2],
    pub(super) cdp: std::sync::Arc<CdpWriter>,
    pub(super) reader: BufReader<UnixStream>,
    /// Bytes of a partial CDP frame already consumed from `reader`. They survive a read
    /// timeout, so retrying a start-up probe cannot corrupt the frame stream.
    pub(super) incoming: Vec<u8>,
    pub(super) visit: u64,
    pub(super) proxy_done: (
        std::sync::mpsc::Sender<ProxyDone>,
        std::sync::mpsc::Receiver<ProxyDone>,
    ),
    /// Live proxy requests of this visit still waiting for the API, and the ones that failed.
    pub(super) proxy_pending: std::collections::BTreeSet<String>,
    /// Requests each tab has sent and not finished, by CDP session and request ID, with when
    /// they started. A screen is not settled while its tab waits for a recent one.
    pub(super) in_flight: BTreeMap<(String, String), std::time::Instant>,
    pub(super) proxy_failures: BTreeMap<String, String>,
    pub(super) mock_responses: BTreeMap<String, (String, dui_core::model::ResponseBodyDigest)>,
    pub(super) generated_get:
        BTreeMap<String, (&'static str, String, dui_core::model::ResponseBodyDigest)>,
    pub(super) fulfilled: std::collections::BTreeSet<String>,
    pub(super) responses: BTreeMap<String, u16>,
    /// The tab that renders HTML snapshots back for their fidelity, reused across captures.
    pub(super) render_back_session: Option<String>,
    /// Shared header triggers already probed in this run, by width, label and rectangle:
    /// the overlay they opened, or `None` when they opened nothing worth capturing.
    pub(super) overlay_probes: BTreeMap<String, Option<Value>>,
    /// Fetch/XHR responses with 401, 403 or 5xx during this visit, by URL.
    pub(super) api_errors: BTreeMap<String, u16>,
    pub(super) response_ids: BTreeMap<String, Value>,
    /// Fetch/XHR `Network.responseReceived` `(requestId, status)` pairs during this visit, by URL.
    pub(super) api_response_ids: BTreeMap<String, (String, u16)>,
    /// Tracked runtime API requests during this visit, keyed by API label/path.
    pub(super) tracked_api_requests: BTreeMap<String, TrackedApiRequest>,
    pub(super) allowed_origin: String,
    pub(super) api_mode: ApiMode,
    pub(super) api_base_url: Option<String>,
    pub(super) api_proxy_prefixes: Vec<String>,
    pub(super) api_headers: Vec<(String, String)>,
    pub(super) allow_mutations: bool,
    pub(super) live_api_requests: std::collections::BTreeSet<String>,
    pub(super) blocked_mutations: std::collections::BTreeSet<String>,
    pub(super) api_provenance: BTreeMap<String, &'static str>,
    pub(super) requests: std::collections::BTreeSet<String>,
    pub(super) auth_flow_cache: Option<dui_core::auth::AuthSessionBundle>,
    pub(super) in_html_snapshot: bool,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Browser {
    fn send(&mut self, session: Option<&str>, method: &str, params: Value) -> Result<u64> {
        self.cdp.send(session, method, params)
    }
    pub(crate) fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        let wanted = self.send(session, method, params)?;
        let timeout = cdp_read_timeout(self.reader.get_ref());
        loop {
            self.drain_proxy();
            let mut msg = read_cdp_message(method, timeout, &mut self.reader, &mut self.incoming)?;
            match (
                msg["method"].as_str(),
                msg["sessionId"].as_str(),
                msg["params"]["requestId"].as_str(),
            ) {
                (Some("Network.requestWillBeSent"), Some(tab), Some(id)) => {
                    // Long-lived connections (polling, streams) never finish; forget old ones.
                    self.in_flight
                        .retain(|_, started| started.elapsed() < Duration::from_secs(60));
                    self.in_flight
                        .insert((tab.to_owned(), id.to_owned()), std::time::Instant::now());
                }
                (
                    Some("Network.loadingFinished" | "Network.loadingFailed"),
                    Some(tab),
                    Some(id),
                ) => {
                    self.in_flight.remove(&(tab.to_owned(), id.to_owned()));
                }
                _ => {}
            }
            if !self.in_html_snapshot && msg["method"] == "Network.responseReceived" {
                let response = &msg["params"]["response"];
                if let (Some(url), Some(code)) =
                    (response["url"].as_str(), response["status"].as_u64())
                {
                    let status = code as u16;
                    let resource_type = msg["params"]["type"].as_str();
                    if resource_type != Some("Preflight") {
                        self.responses.insert(url.to_owned(), status);
                        self.response_ids
                            .insert(url.to_owned(), msg["params"]["requestId"].clone());
                    }
                    if is_api_resource_type(resource_type) {
                        self.note_api_status(url, status);
                        if let Some(request_id) = msg["params"]["requestId"].as_str() {
                            self.api_response_ids
                                .insert(url.to_owned(), (request_id.to_owned(), status));
                        }
                    }
                }
            }
            if msg["method"] == "Fetch.requestPaused" {
                let p = &msg["params"];
                let url = p["request"]["url"].as_str().unwrap_or("");
                let http_method = p["request"]["method"].as_str().unwrap_or("GET");
                let resource_type = p["resourceType"].as_str();
                let is_api_resource = is_api_resource_type(resource_type);
                let session = msg["sessionId"].as_str();
                let use_mocks = !self.in_html_snapshot && self.api_mode != ApiMode::Live;

                let url_no_query = url.split('?').next().unwrap_or(url);
                if use_mocks
                    && http_method == "GET"
                    && is_api_resource
                    && let Some((mime, body, digest)) = self
                        .generated_get
                        .get(url)
                        .or_else(|| self.generated_get.get(url_no_query))
                        .cloned()
                {
                    let reply = json!({"requestId":p["requestId"],"responseCode":200,"responseHeaders":[{"name":"Content-Type","value":mime}],"body":body});
                    self.fulfilled.insert(url.into());
                    self.requests.insert(url.into());
                    let label = url
                        .strip_prefix(&self.allowed_origin)
                        .unwrap_or(url)
                        .to_owned();
                    self.api_provenance.insert(label.clone(), "mock");
                    self.tracked_api_requests.insert(
                        label,
                        TrackedApiRequest {
                            url: url.to_owned(),
                            http_method: http_method.to_owned(),
                            provenance: dui_core::model::ApiResponseProvenance::Mock,
                            fallback_status: Some(200),
                            fallback_body: Some(digest),
                        },
                    );
                    self.send(session, "Fetch.fulfillRequest", reply)?;
                    continue;
                }
                if use_mocks
                    && let Some((body, digest)) = self
                        .mock_responses
                        .get(url)
                        .or_else(|| self.mock_responses.get(url_no_query))
                        .cloned()
                {
                    let reply = json!({"requestId":p["requestId"],"responseCode":200,"responseHeaders":[{"name":"Content-Type","value":"application/json"}],"body":body});
                    self.requests.insert(url.to_owned());
                    self.send(session, "Fetch.fulfillRequest", reply)?;
                    self.fulfilled.insert(url.to_owned());
                    let label = url
                        .strip_prefix(&self.allowed_origin)
                        .unwrap_or(url)
                        .to_owned();
                    self.api_provenance.insert(label.clone(), "mock");
                    self.tracked_api_requests.insert(
                        label,
                        TrackedApiRequest {
                            url: url.to_owned(),
                            http_method: http_method.to_owned(),
                            provenance: dui_core::model::ApiResponseProvenance::Mock,
                            fallback_status: Some(200),
                            fallback_body: Some(digest),
                        },
                    );
                    continue;
                }

                let action = classify_paused_request(&PausedRequest {
                    url,
                    http_method,
                    resource_type,
                    allowed_origin: &self.allowed_origin,
                    api_mode: self.api_mode,
                    api_base_url: self.api_base_url.as_deref(),
                    api_proxy_prefixes: &self.api_proxy_prefixes,
                    allow_mutations: self.allow_mutations,
                    in_html_snapshot: self.in_html_snapshot,
                });

                match action {
                    PausedRequestAction::BlockMutation { label } => {
                        self.blocked_mutations
                            .insert(format!("{http_method} {label}"));
                        self.api_provenance
                            .insert(label.clone(), "blocked-mutation");
                        self.tracked_api_requests.entry(label).or_insert_with(|| {
                            TrackedApiRequest {
                                url: url.to_owned(),
                                http_method: http_method.to_owned(),
                                provenance: dui_core::model::ApiResponseProvenance::BlockedMutation,
                                fallback_status: None,
                                fallback_body: None,
                            }
                        });
                        self.send(
                            session,
                            "Fetch.failRequest",
                            json!({"requestId":p["requestId"],"errorReason":"BlockedByClient"}),
                        )?;
                    }
                    PausedRequestAction::Proxy {
                        target_url,
                        live_api_label,
                        record_evidence,
                    } => {
                        if record_evidence {
                            self.requests.insert(url.to_owned());
                        }
                        let record_api_error = record_evidence && live_api_label.is_some();
                        if let Some(label) = live_api_label {
                            self.live_api_requests.insert(label.clone());
                            self.api_provenance.insert(label.clone(), "live-api");
                            if record_evidence {
                                self.tracked_api_requests.insert(
                                    label,
                                    TrackedApiRequest {
                                        url: url.to_owned(),
                                        http_method: http_method.to_owned(),
                                        provenance: dui_core::model::ApiResponseProvenance::LiveApi,
                                        fallback_status: None,
                                        fallback_body: None,
                                    },
                                );
                            }
                        }
                        // The page's own headers (including Authorization) and body go
                        // upstream, with configured `apiHeaders` on top. A worker thread
                        // answers the paused request, so the capture loop keeps running and
                        // several proxied requests can be in flight.
                        let mut headers: Vec<(String, String)> = p["request"]["headers"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                            .filter(|(k, _)| {
                                !self
                                    .api_headers
                                    .iter()
                                    .any(|(name, _)| name.eq_ignore_ascii_case(k))
                            })
                            .collect();
                        headers.extend(self.api_headers.iter().cloned());
                        let body: Option<Vec<u8>> = p["request"]["postDataEntries"]
                            .as_array()
                            .map(|entries| {
                                entries
                                    .iter()
                                    .filter_map(|e| e["bytes"].as_str())
                                    .filter_map(|b| STANDARD.decode(b).ok())
                                    .flatten()
                                    .collect()
                            })
                            .or_else(|| {
                                p["request"]["postData"]
                                    .as_str()
                                    .map(|d| d.as_bytes().to_vec())
                            });
                        let (cdp, done, visit) =
                            (self.cdp.clone(), self.proxy_done.0.clone(), self.visit);
                        let (page_url, method, request_id) = (
                            url.to_owned(),
                            http_method.to_owned(),
                            p["requestId"].clone(),
                        );
                        let session = session.map(str::to_owned);
                        if record_evidence {
                            self.proxy_pending.insert(page_url.clone());
                        }
                        std::thread::spawn(move || {
                            let outcome =
                                forward_live_http(&target_url, &method, &headers, body.as_deref());
                            let reply = match &outcome {
                                Ok((status, response_headers, body)) => (
                                    "Fetch.fulfillRequest",
                                    json!({
                                        "requestId": request_id,
                                        "responseCode": status,
                                        "responseHeaders": response_headers
                                            .iter()
                                            .map(|(name, value)| json!({"name": name, "value": value}))
                                            .collect::<Vec<_>>(),
                                        "body": STANDARD.encode(body),
                                    }),
                                ),
                                Err(reason) => (
                                    "Fetch.failRequest",
                                    json!({
                                        "requestId": request_id,
                                        "errorReason": if reason.starts_with("timed out") { "TimedOut" } else { "ConnectionFailed" },
                                    }),
                                ),
                            };
                            let _ = cdp.send(session.as_deref(), reply.0, reply.1);
                            let _ = done.send(ProxyDone {
                                visit,
                                url: page_url,
                                record_evidence,
                                record_api_error,
                                outcome: outcome.map(|(status, _, _)| status),
                            });
                        });
                    }
                    PausedRequestAction::Continue {
                        attach_api_headers,
                        live_api_label,
                        record_evidence,
                    } => {
                        if record_evidence {
                            self.requests.insert(url.to_owned());
                        }
                        if let Some(label) = live_api_label {
                            self.live_api_requests.insert(label.clone());
                            self.api_provenance.insert(label.clone(), "live-api");
                            if record_evidence {
                                self.tracked_api_requests.insert(
                                    label,
                                    TrackedApiRequest {
                                        url: url.to_owned(),
                                        http_method: http_method.to_owned(),
                                        provenance: dui_core::model::ApiResponseProvenance::LiveApi,
                                        fallback_status: None,
                                        fallback_body: None,
                                    },
                                );
                            }
                        } else if record_evidence
                            && is_api_resource
                            && let Some(rel) = url
                                .strip_prefix(&self.allowed_origin)
                                .filter(|rest| rest.starts_with('/') && !is_static_asset_path(rest))
                        {
                            self.tracked_api_requests.insert(
                                rel.to_owned(),
                                TrackedApiRequest {
                                    url: url.to_owned(),
                                    http_method: http_method.to_owned(),
                                    provenance: dui_core::model::ApiResponseProvenance::SameOrigin,
                                    fallback_status: None,
                                    fallback_body: None,
                                },
                            );
                        }
                        let mut cont = json!({"requestId": p["requestId"]});
                        if attach_api_headers && !self.api_headers.is_empty() {
                            let mut merged: BTreeMap<String, String> = BTreeMap::new();
                            if let Some(orig) = p["request"]["headers"].as_object() {
                                for (k, v) in orig {
                                    if let Some(vs) = v.as_str()
                                        && !self
                                            .api_headers
                                            .iter()
                                            .any(|(name, _)| name.eq_ignore_ascii_case(k))
                                    {
                                        merged.insert(k.clone(), vs.to_owned());
                                    }
                                }
                            }
                            for (k, v) in &self.api_headers {
                                merged.insert(k.clone(), v.clone());
                            }
                            cont["headers"] = json!(
                                merged
                                    .into_iter()
                                    .map(|(name, value)| json!({"name": name, "value": value}))
                                    .collect::<Vec<_>>()
                            );
                        }
                        self.send(session, "Fetch.continueRequest", cont)?;
                    }
                    PausedRequestAction::BlockCrossOrigin => {
                        self.send(
                            session,
                            "Fetch.failRequest",
                            json!({"requestId":p["requestId"],"errorReason":"BlockedByClient"}),
                        )?;
                    }
                }
            }
            if msg["id"].as_u64() == Some(wanted) {
                if let Some(err) = msg.get("error") {
                    return Err(format!("{method}: {err}").into());
                }
                return Ok(msg["result"].take());
            }
        }
    }
    pub fn version(&mut self) -> Result<Value> {
        self.call(None, "Browser.getVersion", json!({}))
    }
}

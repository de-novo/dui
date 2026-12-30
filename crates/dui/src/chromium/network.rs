//! Owns the page's network events: recording them and answering paused requests.

use super::{
    Result,
    api_rules::{ApiRules, MockBody},
    live_proxy::{LiveRequest, ProxyDone},
    request_policy::{
        ApiMode, PausedRequestAction, classify_paused_request, is_api_resource_type,
        is_static_asset_path,
    },
    traffic::{ApiCall, Traffic},
};
use dui_chromium::CdpWriter;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

pub(super) struct PageNetwork {
    cdp: Arc<CdpWriter>,
    pub(super) rules: ApiRules,
    pub(super) traffic: Traffic,
    visit: u64,
    proxy_done: (mpsc::Sender<ProxyDone>, mpsc::Receiver<ProxyDone>),
    /// Requests each tab has sent and not finished, by CDP session and request ID, with when
    /// they started. A screen is not settled while its tab waits for a recent one.
    in_flight: BTreeMap<(String, String), Instant>,
    /// While an HTML snapshot reads its resources, their requests are no evidence of the screen.
    pub(super) in_html_snapshot: bool,
}

impl PageNetwork {
    pub(super) fn new(cdp: Arc<CdpWriter>, rules: ApiRules) -> Self {
        Self {
            cdp,
            rules,
            traffic: Traffic::default(),
            visit: 0,
            proxy_done: mpsc::channel(),
            in_flight: BTreeMap::new(),
            in_html_snapshot: false,
        }
    }

    pub(super) fn begin_visit(&mut self, rules: ApiRules) {
        self.visit += 1;
        self.rules = rules;
        self.traffic = Traffic::default();
        self.in_html_snapshot = false;
    }

    /// Whether a tab waits for a request it started recently. One open for more than two
    /// seconds is a background connection.
    pub(super) fn awaits_response(&self, session: &str) -> bool {
        self.in_flight
            .iter()
            .any(|((tab, _), started)| tab == session && started.elapsed() < Duration::from_secs(2))
    }

    /// Record live proxy requests that finished since the last check.
    pub(super) fn drain_proxy(&mut self) {
        while let Ok(done) = self.proxy_done.1.try_recv() {
            if done.visit == self.visit {
                self.traffic
                    .proxy_finished(done.url, done.outcome, done.record_api_error);
            }
        }
    }

    /// Handles one DevTools message that may be a network event.
    pub(super) fn handle(&mut self, message: &Value) -> Result<()> {
        let event = &message["params"];
        let session = message["sessionId"].as_str();
        let request = session.zip(event["requestId"].as_str());
        match message["method"].as_str() {
            Some("Network.requestWillBeSent") => {
                if let Some((tab, id)) = request {
                    // Long-lived connections (polling, streams) never finish; forget old ones.
                    self.in_flight
                        .retain(|_, started| started.elapsed() < Duration::from_secs(60));
                    self.in_flight
                        .insert((tab.to_owned(), id.to_owned()), Instant::now());
                }
            }
            Some("Network.loadingFinished" | "Network.loadingFailed") => {
                if let Some((tab, id)) = request {
                    self.in_flight.remove(&(tab.to_owned(), id.to_owned()));
                }
            }
            Some("Network.responseReceived") if !self.in_html_snapshot => {
                self.traffic.received(event);
            }
            Some("Fetch.requestPaused") => self.answer(session, event)?,
            _ => {}
        }
        Ok(())
    }

    /// Answers a paused request from the mocks, or lets the request policy decide.
    fn answer(&mut self, session: Option<&str>, paused: &Value) -> Result<()> {
        let request = &paused["request"];
        let call = ApiCall {
            url: request["url"].as_str().unwrap_or(""),
            http_method: request["method"].as_str().unwrap_or("GET"),
        };
        let resource_type = paused["resourceType"].as_str();
        if let Some(mock) = self.mock_for(call, resource_type) {
            self.traffic
                .answered_with_mock(call, &self.rules.allowed_origin, mock.digest);
            let reply = json!({"requestId":paused["requestId"],"responseCode":200,"responseHeaders":[{"name":"Content-Type","value":mock.mime}],"body":mock.base64});
            return self.send(session, "Fetch.fulfillRequest", reply);
        }
        let action = classify_paused_request(&self.rules.paused_request(
            call.url,
            call.http_method,
            resource_type,
            self.in_html_snapshot,
        ));
        match action {
            PausedRequestAction::BlockMutation { label } => {
                self.traffic.blocked_mutation(call, label);
                self.block(session, paused)
            }
            PausedRequestAction::BlockCrossOrigin => self.block(session, paused),
            PausedRequestAction::Proxy {
                target_url,
                live_api_label,
                record_evidence,
            } => {
                let record_api_error = record_evidence && live_api_label.is_some();
                if record_evidence {
                    self.traffic.requested(call.url);
                    self.traffic.proxy_started(call.url);
                }
                if let Some(label) = live_api_label {
                    self.traffic.sent_to_live_api(call, label, record_evidence);
                }
                let live = LiveRequest::from_paused(
                    session,
                    paused,
                    target_url,
                    self.rules.upstream_headers(request),
                );
                self.proxy(live, call.url, record_evidence, record_api_error);
                Ok(())
            }
            PausedRequestAction::Continue {
                attach_api_headers,
                live_api_label,
                record_evidence,
            } => {
                if record_evidence {
                    self.traffic.requested(call.url);
                }
                if let Some(label) = live_api_label {
                    self.traffic.sent_to_live_api(call, label, record_evidence);
                } else if record_evidence
                    && is_api_resource_type(resource_type)
                    && let Some(path) = call
                        .url
                        .strip_prefix(&self.rules.allowed_origin)
                        .filter(|rest| rest.starts_with('/') && !is_static_asset_path(rest))
                {
                    self.traffic.sent_to_own_origin(call, path);
                }
                let mut reply = json!({"requestId": paused["requestId"]});
                if attach_api_headers && !self.rules.headers.is_empty() {
                    let headers: BTreeMap<_, _> =
                        self.rules.upstream_headers(request).into_iter().collect();
                    reply["headers"] = headers
                        .into_iter()
                        .map(|(name, value)| json!({"name": name, "value": value}))
                        .collect();
                }
                self.send(session, "Fetch.continueRequest", reply)
            }
        }
    }

    /// Answers a paused request from the live API. A worker thread does it, so the capture loop
    /// keeps running and several proxied requests can be in flight.
    fn proxy(
        &self,
        request: LiveRequest,
        page_url: &str,
        record_evidence: bool,
        record_api_error: bool,
    ) {
        let (cdp, done, visit) = (self.cdp.clone(), self.proxy_done.0.clone(), self.visit);
        let url = page_url.to_owned();
        std::thread::spawn(move || {
            let outcome = request.answer(&cdp);
            if record_evidence {
                let _ = done.send(ProxyDone {
                    visit,
                    url,
                    record_api_error,
                    outcome,
                });
            }
        });
    }

    fn mock_for(&self, call: ApiCall<'_>, resource_type: Option<&str>) -> Option<MockBody> {
        if self.in_html_snapshot || self.rules.mode == ApiMode::Live {
            return None;
        }
        let generated = (call.http_method == "GET" && is_api_resource_type(resource_type))
            .then(|| self.rules.generated_get(call.url))
            .flatten();
        generated.or_else(|| self.rules.mock(call.url)).cloned()
    }

    fn block(&self, session: Option<&str>, paused: &Value) -> Result<()> {
        self.send(
            session,
            "Fetch.failRequest",
            json!({"requestId":paused["requestId"],"errorReason":"BlockedByClient"}),
        )
    }

    fn send(&self, session: Option<&str>, method: &str, params: Value) -> Result<()> {
        self.cdp.send(session, method, params)?;
        Ok(())
    }
}

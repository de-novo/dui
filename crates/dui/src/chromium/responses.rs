//! Owns reading the API responses a screen received.

use super::{
    api_evidence::{build_api_response_evidence, decode_cdp_response_body},
    connection::Browser,
};
use dui_core::model::ApiResponseEvidence;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl Browser {
    /// Compares responses with the spec's `responseChecks`. A required request that has a mock
    /// but did not use it fails too.
    pub(super) fn check_responses(
        &mut self,
        session: &str,
        spec: &Value,
    ) -> BTreeMap<String, bool> {
        let origin = self.network.rules.allowed_origin.clone();
        let mut checked = BTreeMap::new();
        for (path, expected) in spec["responseChecks"].as_object().into_iter().flatten() {
            let request = self
                .network
                .traffic
                .response_id(&format!("{origin}{path}"))
                .cloned();
            let payload = request
                .and_then(|id| self.response_body(session, id))
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            let matches = expected.as_object().is_some_and(|fields| {
                fields
                    .iter()
                    .all(|(key, value)| payload.as_ref().and_then(|p| p.get(key)) == Some(value))
            });
            checked.insert(path.clone(), matches);
        }
        let required = spec["requiredRequests"].as_array().into_iter().flatten();
        for path in required.filter_map(Value::as_str) {
            let url = format!("{origin}{path}");
            if self.network.rules.mocks_url(&url) && !self.network.traffic.used_mock(&url) {
                checked.insert(path.to_owned(), false);
            }
        }
        checked
    }

    pub(super) fn collect_api_responses(
        &mut self,
        session: &str,
        spec: &Value,
    ) -> BTreeMap<String, ApiResponseEvidence> {
        let origin = &self.network.rules.allowed_origin;
        let consumed = self.network.traffic.consumed_responses(spec, origin);
        consumed
            .into_iter()
            .map(|(label, response)| {
                let evidence = build_api_response_evidence(
                    &response.request,
                    response.api_response_id.as_ref(),
                    response.fallback_id.as_deref(),
                    response.observed_status,
                    response.used_mock,
                    |id| self.response_body(session, json!(id)),
                );
                (label, evidence)
            })
            .collect()
    }

    fn response_body(&mut self, session: &str, request_id: Value) -> Option<Vec<u8>> {
        self.call(
            Some(session),
            "Network.getResponseBody",
            json!({"requestId": request_id}),
        )
        .ok()
        .and_then(|reply| decode_cdp_response_body(&reply))
    }
}

//! Owns the evidence of the API responses a screen consumed.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

/// Decode the exact response body bytes returned by CDP `Network.getResponseBody`.
/// Returns `None` when the CDP result lacks a body string or contains invalid base64.
pub(super) fn decode_cdp_response_body(result: &Value) -> Option<Vec<u8>> {
    let body = result["body"].as_str()?;
    match result["base64Encoded"].as_bool() {
        Some(true) => STANDARD.decode(body).ok(),
        Some(false) | None => Some(body.as_bytes().to_vec()),
    }
}

/// Whether an HTTP method + status pair can carry a browser-consumed response body.
/// Redirects (except 304 Not Modified), 1xx, 204 No Content, and HEAD responses carry no body.
fn is_response_body_applicable(http_method: &str, status: Option<u16>) -> bool {
    if http_method.eq_ignore_ascii_case("HEAD") {
        return false;
    }
    !matches!(status, Some(100..=199 | 204 | 300..=303 | 307..=308))
}

#[derive(Clone, Debug)]
pub(super) struct TrackedApiRequest {
    pub(super) url: String,
    pub(super) http_method: String,
    pub(super) provenance: dui_core::model::ApiResponseProvenance,
    pub(super) fallback_status: Option<u16>,
    pub(super) fallback_body: Option<dui_core::model::ResponseBodyDigest>,
}

pub(super) fn build_api_response_evidence(
    tracked: &TrackedApiRequest,
    api_response_id: Option<&(String, u16)>,
    fallback_response_id: Option<&str>,
    observed_status: Option<u16>,
    fulfilled: bool,
    mut fetch_body: impl FnMut(&str) -> Option<Vec<u8>>,
) -> dui_core::model::ApiResponseEvidence {
    use dui_core::model::{ApiResponseEvidence, ApiResponseProvenance, ResponseBodyDigest};

    if tracked.provenance == ApiResponseProvenance::BlockedMutation {
        return ApiResponseEvidence::new(None, Some(ApiResponseProvenance::BlockedMutation), None);
    }

    let (request_id, status) = match api_response_id {
        Some((id, code)) => (Some(id.as_str()), Some(*code)),
        None => (
            fallback_response_id,
            observed_status.or(tracked.fallback_status),
        ),
    };

    let digest = if is_response_body_applicable(&tracked.http_method, status) {
        request_id
            .and_then(&mut fetch_body)
            .map(|bytes| ResponseBodyDigest::from_bytes(&bytes))
            .or_else(|| {
                if tracked.provenance == ApiResponseProvenance::Mock && fulfilled {
                    tracked.fallback_body.clone()
                } else {
                    None
                }
            })
    } else {
        None
    };

    ApiResponseEvidence::new(status, Some(tracked.provenance), digest)
}

#[cfg(test)]
mod tests {
    use super::{
        TrackedApiRequest, build_api_response_evidence, decode_cdp_response_body,
        is_response_body_applicable,
    };
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use serde_json::json;

    #[test]
    fn decode_cdp_response_body_handles_plain_base64_and_invalid_payloads() {
        let exact = br#"{"marker":"fixture-exact-response","rune":"live-rune"}"#;
        assert_eq!(
            decode_cdp_response_body(&json!({
                "body": std::str::from_utf8(exact).unwrap(),
                "base64Encoded": false,
            })),
            Some(exact.to_vec())
        );
        let binary = vec![0x00, 0x01, 0xfe, 0xff];
        assert_eq!(
            decode_cdp_response_body(&json!({
                "body": STANDARD.encode(&binary),
                "base64Encoded": true,
            })),
            Some(binary)
        );
        assert_eq!(
            decode_cdp_response_body(&json!({ "body": "!!!not-base64!!!", "base64Encoded": true })),
            None
        );
        assert_eq!(decode_cdp_response_body(&json!({})), None);
    }

    #[test]
    fn response_body_evidence_covers_mock_hybrid_live_and_unavailable_cases() {
        use dui_core::model::{ApiResponseProvenance, ResponseBodyDigest};

        let fixture_body = br#"{"marker":"fixture-exact-response","rune":"live-rune"}"#;
        let expected_hash = "56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73";

        // Live API with available CDP body bytes.
        let live_tracked = TrackedApiRequest {
            url: "http://127.0.0.1:4321/api/live-shelf".into(),
            http_method: "GET".into(),
            provenance: ApiResponseProvenance::LiveApi,
            fallback_status: None,
            fallback_body: None,
        };
        let live_ev = build_api_response_evidence(
            &live_tracked,
            Some(&("req-1".into(), 200)),
            None,
            Some(200),
            false,
            |id| {
                assert_eq!(id, "req-1");
                Some(fixture_body.to_vec())
            },
        );
        assert_eq!(live_ev.status, Some(200));
        assert_eq!(live_ev.provenance, Some(ApiResponseProvenance::LiveApi));
        assert_eq!(
            live_ev.sha256.as_ref().map(|h| h.as_str()),
            Some(expected_hash)
        );
        assert_eq!(live_ev.bytes, Some(54));

        // Live API with evicted/unavailable CDP buffer omits sha256 and bytes cleanly.
        let evicted_ev = build_api_response_evidence(
            &live_tracked,
            Some(&("req-2".into(), 200)),
            None,
            Some(200),
            false,
            |_| None,
        );
        assert_eq!(evicted_ev.status, Some(200));
        assert_eq!(evicted_ev.sha256, None);
        assert_eq!(evicted_ev.bytes, None);

        // Redirect (302), 204 No Content, and HEAD responses never fetch or fabricate a body hash.
        for (method, status) in [("GET", 302), ("GET", 204), ("HEAD", 200)] {
            let tracked = TrackedApiRequest {
                url: "http://127.0.0.1:4321/api/nobod".into(),
                http_method: method.into(),
                provenance: ApiResponseProvenance::LiveApi,
                fallback_status: None,
                fallback_body: None,
            };
            let mut called = false;
            let ev = build_api_response_evidence(
                &tracked,
                Some(&("req-nobod".into(), status)),
                None,
                Some(status),
                false,
                |_| {
                    called = true;
                    Some(b"should-not-read".to_vec())
                },
            );
            assert!(!called, "should not read body for {method} {status}");
            assert_eq!(ev.status, Some(status));
            assert_eq!(ev.sha256, None);
            assert_eq!(ev.bytes, None);
        }

        // Mock fulfillment uses CDP body when available and falls back to exact fulfilled mock bytes if CDP buffer is absent.
        let mock_digest = ResponseBodyDigest::from_bytes(fixture_body);
        let mock_tracked = TrackedApiRequest {
            url: "http://127.0.0.1:4321/api/live-shelf".into(),
            http_method: "GET".into(),
            provenance: ApiResponseProvenance::Mock,
            fallback_status: Some(200),
            fallback_body: Some(mock_digest),
        };
        let mock_ev = build_api_response_evidence(&mock_tracked, None, None, None, true, |_| None);
        assert_eq!(mock_ev.status, Some(200));
        assert_eq!(mock_ev.provenance, Some(ApiResponseProvenance::Mock));
        assert_eq!(
            mock_ev.sha256.as_ref().map(|h| h.as_str()),
            Some(expected_hash)
        );
        assert_eq!(mock_ev.bytes, Some(54));

        // Blocked mutation never calls CDP and omits status, sha256, and bytes.
        let blocked_tracked = TrackedApiRequest {
            url: "http://127.0.0.1:4321/api/mutate".into(),
            http_method: "POST".into(),
            provenance: ApiResponseProvenance::BlockedMutation,
            fallback_status: None,
            fallback_body: None,
        };
        let mut called = false;
        let blocked_ev =
            build_api_response_evidence(&blocked_tracked, None, None, None, false, |_| {
                called = true;
                Some(b"nope".to_vec())
            });
        assert!(!called);
        assert_eq!(blocked_ev.status, None);
        assert_eq!(
            blocked_ev.provenance,
            Some(ApiResponseProvenance::BlockedMutation)
        );
        assert_eq!(blocked_ev.sha256, None);
        assert_eq!(blocked_ev.bytes, None);

        // Applicability rules: 304 Not Modified and 4xx/5xx error bodies remain hashable.
        assert!(is_response_body_applicable("GET", Some(200)));
        assert!(is_response_body_applicable("GET", Some(304)));
        assert!(is_response_body_applicable("GET", Some(401)));
        assert!(is_response_body_applicable("GET", Some(500)));
        assert!(!is_response_body_applicable("GET", Some(204)));
        assert!(!is_response_body_applicable("GET", Some(302)));
        assert!(!is_response_body_applicable("HEAD", Some(200)));
    }
}

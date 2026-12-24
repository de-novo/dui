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
    use dui_core::model::{ApiResponseProvenance, ResponseBodyDigest};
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

    const BODY: &[u8] = br#"{"marker":"fixture-exact-response","rune":"live-rune"}"#;
    const BODY_SHA256: &str = "56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73";

    fn tracked(http_method: &str, provenance: ApiResponseProvenance) -> TrackedApiRequest {
        TrackedApiRequest {
            url: "http://127.0.0.1:4321/api/live-shelf".into(),
            http_method: http_method.into(),
            provenance,
            fallback_status: None,
            fallback_body: None,
        }
    }

    #[test]
    fn live_response_evidence_hashes_the_body_the_browser_still_has() {
        let live = tracked("GET", ApiResponseProvenance::LiveApi);
        let id = ("req-1".to_owned(), 200);
        let evidence = |body: Option<&[u8]>| {
            build_api_response_evidence(&live, Some(&id), None, Some(200), false, |id| {
                assert_eq!(id, "req-1");
                body.map(<[u8]>::to_vec)
            })
        };
        let available = evidence(Some(BODY));
        assert_eq!(available.status, Some(200));
        assert_eq!(available.provenance, Some(ApiResponseProvenance::LiveApi));
        assert_eq!(
            available.sha256.as_ref().map(|h| h.as_str()),
            Some(BODY_SHA256)
        );
        assert_eq!(available.bytes, Some(54));

        let evicted = evidence(None);
        assert_eq!(evicted.status, Some(200));
        assert_eq!(evicted.sha256, None);
        assert_eq!(evicted.bytes, None);
    }

    #[test]
    fn a_response_without_a_body_is_never_read() {
        for (method, status) in [("GET", 302), ("GET", 204), ("HEAD", 200)] {
            let mut called = false;
            let evidence = build_api_response_evidence(
                &tracked(method, ApiResponseProvenance::LiveApi),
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
            assert_eq!(evidence.status, Some(status));
            assert_eq!(evidence.sha256, None);
            assert_eq!(evidence.bytes, None);
        }
    }

    #[test]
    fn mock_evidence_falls_back_to_the_fulfilled_bytes() {
        let mock = TrackedApiRequest {
            fallback_status: Some(200),
            fallback_body: Some(ResponseBodyDigest::from_bytes(BODY)),
            ..tracked("GET", ApiResponseProvenance::Mock)
        };
        let evidence = build_api_response_evidence(&mock, None, None, None, true, |_| None);
        assert_eq!(evidence.status, Some(200));
        assert_eq!(evidence.provenance, Some(ApiResponseProvenance::Mock));
        assert_eq!(
            evidence.sha256.as_ref().map(|h| h.as_str()),
            Some(BODY_SHA256)
        );
        assert_eq!(evidence.bytes, Some(54));
    }

    #[test]
    fn a_blocked_mutation_has_no_response() {
        let blocked = tracked("POST", ApiResponseProvenance::BlockedMutation);
        let mut called = false;
        let evidence = build_api_response_evidence(&blocked, None, None, None, false, |_| {
            called = true;
            Some(b"nope".to_vec())
        });
        assert!(!called);
        assert_eq!(evidence.status, None);
        assert_eq!(
            evidence.provenance,
            Some(ApiResponseProvenance::BlockedMutation)
        );
        assert_eq!(evidence.sha256, None);
        assert_eq!(evidence.bytes, None);
    }

    #[test]
    fn not_modified_and_error_responses_can_carry_a_body() {
        for status in [200, 304, 401, 500] {
            assert!(is_response_body_applicable("GET", Some(status)), "{status}");
        }
        for (method, status) in [("GET", 204), ("GET", 302), ("HEAD", 200)] {
            assert!(
                !is_response_body_applicable(method, Some(status)),
                "{status}"
            );
        }
    }
}

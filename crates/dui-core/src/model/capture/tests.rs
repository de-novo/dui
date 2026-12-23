use super::super::{BlobId, ContentHash, DomainError, RunId, Width};
use super::*;
use crate::model::{Commit, Project, Worktree};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn cell_status_and_unrenderable_image_invariants_are_enforced() {
    assert_eq!(
        CellStatus::from_wire("verified", None).unwrap(),
        CellStatus::verified()
    );
    assert!(CellStatus::unverified("   ").is_err());
    assert!(CellStatus::unrenderable("").is_err());
    assert!(CellStatus::from_wire("unknown", None).is_err());

    let screen = Screen::new("/", ScreenOrigin::Entry).unwrap();
    let state = State::new(screen.id().clone(), "default", None, BTreeMap::new(), 0).unwrap();
    let res = Cell::new(
        RunId::parse("run-1").unwrap(),
        screen.id().clone(),
        state.id().clone(),
        Width::new(375).unwrap(),
        None,
        CellStatus::unrenderable("no-render-env").unwrap(),
        Some(BlobId::from_image_bytes(b"png")),
        None,
        None,
    );
    assert_eq!(res, Err(DomainError::UnrenderableHasImage));
}

#[test]
fn edge_requires_replay_confirmation_to_become_verified() {
    let run_id = RunId::parse("run-1").unwrap();
    let s1 = Screen::derive_id("/graph");
    let s2 = Screen::derive_id("/");
    let w = Width::new(1280).unwrap();
    let discovered = Edge::discovered(
        run_id.clone(),
        EdgeEndpoint::Screen { screen_id: s1 },
        EdgeEndpoint::Screen { screen_id: s2 },
        Some("header a[href]".into()),
        BTreeSet::from([w]),
    );
    assert_eq!(discovered.source(), EdgeSource::Extracted);
    assert_eq!(
        discovered.confirm_by_replay(run_id.clone(), BTreeSet::new()),
        Err(DomainError::ReplayRequiresWidths)
    );
    let verified = discovered
        .confirm_by_replay(RunId::parse("run-2").unwrap(), BTreeSet::from([w]))
        .unwrap();
    assert_eq!(verified.source(), EdgeSource::Verified);
}

#[test]
fn run_aggregate_rejects_mismatched_run_ids_and_dangling_references() {
    let project = Project::new("/repo/demo", "demo").unwrap();
    let wt = Worktree::new(project.id().clone(), "/repo/demo", "", None).unwrap();
    let commit = Commit::new(project.id().clone(), Some("abc".into()), false, None);
    let run_id = RunId::parse("run-1").unwrap();
    let run = Run::new(
        run_id.clone(),
        project.id().clone(),
        wt.id().clone(),
        commit.id().clone(),
        RunKind::Capture,
        100,
        RunEnvironment::default(),
        BTreeSet::new(),
    );
    let s1 = Screen::new("/", ScreenOrigin::Entry).unwrap();
    let s2 = Screen::new("/other", ScreenOrigin::Entry).unwrap();
    let st1 = State::new(s1.id().clone(), "default", None, BTreeMap::new(), 0).unwrap();
    let bad_cell = Cell::new(
        RunId::parse("other-run").unwrap(),
        s1.id().clone(),
        st1.id().clone(),
        Width::new(375).unwrap(),
        None,
        CellStatus::verified(),
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        RunAggregate::publish(
            run.clone(),
            vec![s1.clone()],
            vec![st1.clone()],
            vec![bad_cell],
            vec![],
        ),
        Err(DomainError::AggregateRunMismatch("cell"))
    );

    let wrong_screen_cell = Cell::new(
        run_id.clone(),
        s2.id().clone(),
        st1.id().clone(),
        Width::new(375).unwrap(),
        None,
        CellStatus::verified(),
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        RunAggregate::publish(
            run,
            vec![s1, s2],
            vec![st1],
            vec![wrong_screen_cell],
            vec![],
        ),
        Err(DomainError::StateScreenMismatch)
    );
}

#[test]
fn api_response_evidence_hashes_exact_bytes_and_omits_unavailable_bodies() {
    let fixture_body = br#"{"marker":"fixture-exact-response","rune":"live-rune"}"#;
    let observed = ApiResponseEvidence::from_observed_bytes(
        Some(200),
        Some(ApiResponseProvenance::LiveApi),
        Some(fixture_body),
    );
    assert_eq!(observed.status, Some(200));
    assert_eq!(observed.provenance, Some(ApiResponseProvenance::LiveApi));
    assert_eq!(
        observed.sha256.as_ref().map(ContentHash::as_str),
        Some("56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73")
    );
    assert_eq!(observed.bytes, Some(54));

    // Empty body is still hashed with exact length 0, whereas unavailable bodies omit both.
    let empty = ApiResponseEvidence::from_observed_bytes(
        Some(200),
        Some(ApiResponseProvenance::Mock),
        Some(b""),
    );
    assert_eq!(
        empty.sha256.as_ref().map(ContentHash::as_str),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
    assert_eq!(empty.bytes, Some(0));

    // UTF-8 multi-byte and raw binary payloads record exact byte lengths.
    let utf8_body = "{\"label\":\"한글\"}".as_bytes();
    let utf8_digest = ResponseBodyDigest::from_bytes(utf8_body);
    assert_eq!(utf8_digest.bytes, utf8_body.len() as u64);
    assert_eq!(utf8_digest.sha256.as_str().len(), 64);

    let binary_digest = ResponseBodyDigest::from_bytes(&[0x00, 0xff, 0x10, 0x80]);
    assert_eq!(binary_digest.bytes, 4);

    // Unavailable body cleanly omits sha256 and bytes in JSON.
    let unavailable = ApiResponseEvidence::from_observed_bytes(
        Some(302),
        Some(ApiResponseProvenance::LiveApi),
        None,
    );
    let serialized = json!(&unavailable);
    assert_eq!(
        serialized,
        json!({ "status": 302, "provenance": "live-api" })
    );
    assert!(serialized.get("sha256").is_none());
    assert!(serialized.get("bytes").is_none());

    // Blocked mutation omits status, sha256, and bytes.
    let blocked =
        ApiResponseEvidence::new(None, Some(ApiResponseProvenance::BlockedMutation), None);
    assert_eq!(json!(&blocked), json!({ "provenance": "blocked-mutation" }));

    // parse_map strips half-paired digest fields and skips invalid hashes.
    let parsed = ApiResponseEvidence::parse_map(Some(&json!({
        "/api/ok": serialized,
        "/api/half": {
            "status": 200,
            "provenance": "live-api",
            "sha256": "56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73"
        },
        "/api/bad-hash": {
            "status": 200,
            "provenance": "live-api",
            "sha256": "NOT-HEX",
            "bytes": 10
        },
    })));
    assert_eq!(parsed.get("/api/ok"), Some(&unavailable));
    assert_eq!(
        parsed.get("/api/half"),
        Some(&ApiResponseEvidence::new(
            Some(200),
            Some(ApiResponseProvenance::LiveApi),
            None,
        ))
    );
    assert!(!parsed.contains_key("/api/bad-hash"));
}

#[test]
fn evidence_with_api_responses_changes_id_and_round_trips_json() {
    let base = Evidence::new(
        Some("/".into()),
        Some(768),
        Some(true),
        Some(true),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeMap::new(),
        vec![],
        vec![],
    );
    let mut api_responses = BTreeMap::new();
    api_responses.insert(
        "/api/live-shelf".into(),
        ApiResponseEvidence::from_observed_bytes(
            Some(200),
            Some(ApiResponseProvenance::LiveApi),
            Some(br#"{"marker":"fixture-exact-response","rune":"live-rune"}"#),
        ),
    );
    let enriched = base.clone().with_api_responses(api_responses.clone());
    assert_ne!(base.id(), enriched.id());
    assert_eq!(enriched.api_responses(), &api_responses);

    let raw = serde_json::to_value(&enriched).unwrap();
    let decoded: Evidence = serde_json::from_value(raw).unwrap();
    assert_eq!(decoded, enriched);

    // Legacy Evidence JSON without apiResponses still deserializes cleanly.
    let legacy_raw = serde_json::to_value(&base).unwrap();
    assert!(legacy_raw.get("apiResponses").is_none());
    let legacy_decoded: Evidence = serde_json::from_value(legacy_raw).unwrap();
    assert!(legacy_decoded.api_responses().is_empty());
}

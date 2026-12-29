//! Test the CLI-to-viewer boundary, including the opt-in source excerpt.
use super::{App, Value, fixture, fs, json, report_json};
use dui_core::state_machine::viewer::{MAX_PREVIEWS, ReplayArchive, SourceProof};

fn save(app: &App, graph: &Value, index: &str, include: bool, path: &str) -> Value {
    let mut flags = vec![
        "--replay-revision",
        graph["revision"].as_str().expect("revision"),
        "--replay-visit",
        index,
        "--replay-view",
    ];
    if include {
        flags.push("--replay-source");
    }
    app.restore_to("r0", "390", "844", &flags, path)
}

fn record() -> (App, Value) {
    let app = App::entry("schedule.html", "schedule.ts");
    let graph = app.explore_at(&fixture(), 1, 2, (390, 844));
    fs::create_dir(app.root.path().join("visits")).expect("destination");
    (app, graph)
}

const OUT: &str = "visits/graph.json";

#[test]
fn a_visit_number_does_not_select_the_other_response_to_the_same_click() {
    let app = App::entry("variants.html", "variants.ts");
    let graph = app.explore(&super::denied_variant(), 2, 1);
    fs::create_dir(app.root.path().join("visits")).expect("destination");
    let flags = [
        "--replay-revision",
        graph["revision"].as_str().expect("revision"),
        "--replay-visit",
        "1",
        "--replay-view",
    ];
    let response = app.restore_to("r1", "390", "844", &flags, OUT);
    assert_eq!(response["status"], "ok", "{response}");
    let doc = report_json(&app.root.path().join(OUT));
    for marker in ["sample-reader-marker", "sample-body-marker"] {
        assert!(!doc.to_string().contains(marker));
    }
    let archive = ReplayArchive::open(doc).expect("two roots");
    let chosen = archive
        .graph
        .visit(&archive.initial)
        .expect("restored visit");
    assert_eq!(chosen.id.replay, "r1");
    assert_eq!(chosen.id.visit, 1);
    assert_eq!(archive.previews.len(), 4);
    assert!(archive.deliveries().iter().all(Option::is_none));
    for (path, label, action) in [
        ("r0", "Ready", "click open"),
        ("r1", "Denied", "click request"),
    ] {
        let edge = archive
            .graph
            .transitions
            .iter()
            .find(|e| e.from.replay == path)
            .expect("path");
        assert_eq!(edge.action, "click load");
        assert_eq!(edge.to.replay, path);
        assert_eq!(edge.to.visit, 1);
        let key = archive.graph.key(&edge.to);
        let end = archive.graph.visit(&key).expect("outcome");
        assert!(end.available_actions.iter().any(|a| a == action));
        let preview = archive
            .previews
            .iter()
            .find(|p| p.address == edge.to)
            .expect("preview");
        let body =
            super::expanded_text_by_id(&preview.model.to_string(), "index.html#document", "result");
        assert_eq!(body.as_deref(), Some(label));
    }
}

#[test]
fn only_publish_a_complete_verified_archive_in_a_separate_directory() {
    let (app, graph) = record();
    let file = app.root.path().join(OUT);
    assert_ne!(
        save(&app, &graph, "1", false, "screen.json")["status"],
        "ok"
    );
    fs::write(&file, b"{}").expect("unrelated file");
    assert_ne!(save(&app, &graph, "1", false, OUT)["status"], "ok");
    assert_eq!(fs::read(&file).expect("unrelated"), b"{}");
    fs::write(&file, br#"{"replayView":null}"#).expect("unknown graph");
    assert_ne!(save(&app, &graph, "1", false, OUT)["status"], "ok");
    assert_eq!(
        fs::read(&file).expect("original"),
        br#"{"replayView":null}"#
    );
    fs::remove_file(&file).expect("empty");
    let snapshot = file.with_file_name("snapshot.json");
    fs::write(&snapshot, b"{}").expect("mapped run");
    assert_ne!(save(&app, &graph, "1", false, OUT)["status"], "ok");
    assert!(!file.exists());
    fs::remove_file(snapshot).expect("snapshot");
    let summary = save(&app, &graph, "1", false, OUT);
    assert_eq!(summary["status"], "ok", "{summary}");
    assert_eq!(summary["sourceIncluded"], false);
    let archive = ReplayArchive::open(report_json(&file)).expect("read saved visits");
    assert_eq!(archive.previews.len(), 3);
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../../fixtures/state-replay/graph-expected.json"
    ))
    .expect("scheduled visits");
    assert_eq!(json!(archive.deliveries()), expected["deliveries"]);
    assert!(matches!(archive.source, SourceProof::Verified { .. }));
    assert!(archive.source_excerpt.is_none());
    assert_eq!(archive.initial.visit, 1);
    for (i, p) in archive.previews.iter().enumerate() {
        assert_eq!(p.address.visit, i);
        assert_eq!(p.address.replay, "r0");
        assert_eq!(
            p.model["executedDocument"]["replay"]["steps"]
                .as_array()
                .map_or(0, Vec::len),
            i
        );
    }
    let summary = save(&app, &graph, "2", true, OUT);
    assert_eq!(summary["status"], "ok", "{summary}");
    let saved = fs::read(&file).expect("replaced archive");
    let opened = ReplayArchive::open(report_json(&file)).expect("source");
    assert_eq!(opened.initial.visit, 2);
    assert_eq!(
        opened.source_excerpt.as_deref(),
        Some(r#"<html lang="en">"#)
    );
    assert_ne!(save(&app, &graph, "3", false, OUT)["status"], "ok");
    assert_eq!(fs::read(file).expect("last verified archive"), saved);
}

#[test]
fn verify_visit_identity_and_replay_even_for_a_reencoded_document() {
    let (app, graph) = record();
    let summary = save(&app, &graph, "0", true, OUT);
    assert_eq!(summary["status"], "ok", "{summary}");
    let mut doc = report_json(&app.root.path().join(OUT));
    let original = doc.clone();
    doc["replayView"]["initial"]["visit"] = json!(1);
    assert!(ReplayArchive::open(doc).is_err());
    for edit in [
        |a: &mut ReplayArchive| a.previews.swap(1, 2),
        |a: &mut ReplayArchive| a.previews[2].model = a.previews[1].model.clone(),
        |a: &mut ReplayArchive| a.source = SourceProof::Missing,
        |a: &mut ReplayArchive| a.source_excerpt = Some("first\nsecond".into()),
        |a: &mut ReplayArchive| a.graph.transitions[0].guard = Some("inferred".into()),
        |a: &mut ReplayArchive| a.initial.revision = "0".repeat(64),
        |a: &mut ReplayArchive| a.schema_version = 2,
        |a: &mut ReplayArchive| a.viewport[1] = 0,
        |a: &mut ReplayArchive| {
            while a.previews.len() <= MAX_PREVIEWS {
                a.previews.push(dui_core::state_machine::viewer::Preview {
                    address: a.previews[0].address.clone(),
                    model: Value::Null,
                });
            }
        },
    ] {
        let mut changed = ReplayArchive::open(original.clone()).expect("verified");
        edit(&mut changed);
        assert!(changed.document().is_err());
    }
}

#[test]
fn only_dispatched_steps_add_a_screen_after_a_blocked_or_failed_step() {
    use dui_core::state_machine::viewer::GapKind;
    for (target, reason) in [("submit", GapKind::Disabled), ("absent", GapKind::Failed)] {
        let app = App::build();
        let mut inputs = app.inputs.clone();
        inputs["states"]["default"]["execution"]["replay"]["steps"] = json!([
            {"kind":"click","targetId":target},{"kind":"focus","targetId":"query"}
        ]);
        let graph = app.explore(&inputs, 1, 2);
        let summary = save(&app, &graph, "0", false, OUT);
        assert_eq!(summary["status"], "ok", "{summary}");
        let saved = ReplayArchive::open(report_json(&app.root.path().join(OUT))).expect("audit");
        assert_eq!(saved.graph.gaps[0].kind, reason);
        if reason == GapKind::Disabled {
            // Disabled requests do not dispatch, but the later focus still can.
            assert_eq!(saved.graph.gaps.len(), 1);
            assert_eq!(saved.graph.transitions.len(), 1);
            let next = &saved.graph.transitions[0];
            assert_eq!(next.action, "focus query");
            assert_eq!(next.step, "replay/steps/1");
            assert_eq!((next.from.visit, next.to.visit), (0, 1));
            assert_eq!(saved.previews.len(), 2);
            assert_eq!(
                saved.previews[1].model["executedDocument"]["replay"]["steps"]
                    .as_array()
                    .expect("original prefix")
                    .len(),
                2
            );
        } else {
            assert!(saved.graph.transitions.is_empty());
            assert_eq!(saved.graph.gaps.len(), 2);
            assert_eq!(saved.graph.gaps[1].kind, GapKind::Unvisited);
            assert_eq!(saved.previews.len(), 1);
        }
        assert!(saved.previews[0].model["executedDocument"]["replay"].is_null());
    }
}

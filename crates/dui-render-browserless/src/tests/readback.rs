//! The previous layout is usable only while its lookup path is still valid.
mod followed;

use super::{Value, run_prepared_fixture, run_timer_fixture};
use serde_json::json;
const FIRST: &str = "/html[1]/body[1]/div[1]";
const SECOND: &str = "/html[1]/body[1]/div[2]";

fn measured(body: &str, boxes: Value, lookups: Value) -> Value {
    let setup = r#"
    const add = () => document.body.appendChild(document.createElement('div'));
    const a=add(),b=add();
    const rect = (e) => e.getBoundingClientRect();
    const values=[];
    "#;
    let script = format!("{setup}\n{body}\ndocument.body.dataset.values = values.join(',');");
    run_prepared_fixture(
        &script,
        json!({"environment":{"resources":{}}}),
        &[],
        None,
        Some(json!({
          "round":3,"boxes":boxes,"lookups":lookups,"followRectangleReads":true
        })),
    )
}

fn bounds(w: u32) -> Value {
    json!({"x":0,"y":0,"width":w,"height":10})
}

fn pair(body: &str) -> Value {
    measured(
        body,
        json!({(FIRST):bounds(41),(SECOND):bounds(91)}),
        json!([{"xpath":FIRST,"settledXpath":FIRST},{"xpath":SECOND,"settledXpath":SECOND}]),
    )
}

fn check_values(result: &Value, expected: &str) {
    let html = result["html"].as_str().expect("html");
    assert!(
        html.contains(&format!("data-values=\"{expected}\"")),
        "{html}"
    );
}

#[test]
fn the_replay_cursor_does_not_consume_an_extra_identical_rectangle() {
    let out = pair("values.push(rect(a).width,rect(a).width,rect(b).width);");
    check_values(&out, "41,41,91");
    let reads = &out["measurementReads"];
    assert_eq!(reads["round"], 3);
    assert_eq!(reads["lookupCount"], 3);
    assert_eq!(reads["reads"][1]["repeatOf"], 1);
    assert!(reads["reads"][2].get("repeatOf").is_none());
    assert_eq!(reads["nonFiniteAnswers"]["count"], 0);
    assert!(reads["rectangleMisses"].is_object());
}

#[test]
fn the_next_aligned_occurrence_wins_before_an_extra_read_can_repeat_it() {
    let out = measured(
        "values.push(rect(a).width, rect(a).width, rect(a).width, rect(b).width);",
        json!({(FIRST):bounds(41),(SECOND):bounds(91)}),
        json!([
            {"xpath":FIRST,"settledXpath":FIRST},
            {"xpath":FIRST,"settledXpath":SECOND},
            {"xpath":SECOND,"settledXpath":FIRST}
        ]),
    );
    check_values(&out, "41,91,91,41");
    let reads = &out["measurementReads"]["reads"];
    assert!(reads[1].get("repeatOf").is_none());
    assert_eq!(reads[2]["repeatOf"], 2);
    assert!(reads[3].get("repeatOf").is_none());
}

#[test]
fn a_different_api_rejects_the_cached_rectangle_but_keeps_unrelated_paths() {
    let out = pair("values.push(rect(a).width, a.getClientRects()[0].width, rect(b).width);");
    check_values(&out, "41,NaN,91");
    let report = &out["measurementReads"];
    assert!(report["reads"][1].get("repeatOf").is_none());
    assert_eq!(report["nonFiniteAnswers"]["first"]["api"], "getClientRects");
    assert_eq!(report["nonFiniteAnswers"]["first"]["readIndex"], 2);
}

#[test]
fn replacement_at_the_same_path_cannot_inherit_the_previous_nodes_box() {
    let out = pair(
        "values.push(rect(a).width); const copy = a.cloneNode(); a.replaceWith(copy); values.push(rect(copy).width);",
    );
    check_values(&out, "41,NaN");
    let report = &out["measurementReads"];
    assert!(
        report["lookups"][0]
            .get("settledXpath")
            .is_some_and(Value::is_null)
    );
    assert_eq!(report["lookups"][1]["settledXpath"], FIRST);
    assert!(report["reads"][1].get("repeatOf").is_none());
}

#[test]
fn a_mutation_between_repeats_cannot_recover_stale_geometry() {
    let out = pair("values.push(rect(a).width);a.textContent='new';values.push(rect(a).width);");
    check_values(&out, "41,NaN");
    let reads = &out["measurementReads"];
    assert_eq!(reads["reads"][1]["status"], "unknown");
    assert_eq!(reads["nonFiniteAnswers"]["first"]["readIndex"], 2);
    assert_eq!(reads["nonFiniteAnswers"]["first"]["xpath"], FIRST);
}

#[test]
fn a_mutation_after_a_repeat_blocks_even_a_matching_next_path() {
    let out = pair(
        "values.push(rect(a).width, rect(a).width); b.textContent='changed'; values.push(rect(b).width, rect(b).width);",
    );
    check_values(&out, "41,41,NaN,NaN");
    let report = &out["measurementReads"];
    assert_eq!(report["reads"][1]["repeatOf"], 1);
    assert_eq!(report["nonFiniteAnswers"]["first"]["xpath"], SECOND);
    assert_eq!(report["nonFiniteAnswers"]["first"]["readIndex"], 3);
    assert_eq!(report["nonFiniteAnswers"]["count"], 2);
}

#[test]
fn an_aligned_read_uses_its_new_location_and_a_thrown_away_node_keeps_none() {
    let out = measured(
        "values.push(rect(a).width,rect(b).width);b.remove();",
        json!({(FIRST):bounds(41),(SECOND):bounds(91)}),
        json!([{"xpath":FIRST,"settledXpath":SECOND},{"xpath":SECOND,"settledXpath":null}]),
    );
    check_values(&out, "91,NaN");
    let reads = &out["measurementReads"];
    let removed = &reads["reads"][1];
    assert_eq!(removed["status"], "unknown");
    assert!(removed.get("settledXpath").is_some_and(Value::is_null));
    assert!(removed.get("lookupIndex").is_none());
    assert_eq!(reads["lookups"][0]["settledXpath"], FIRST);
}

#[test]
fn later_insertion_preserves_an_ordinary_disconnected_zero() {
    let out = pair("a.remove(); values.push(rect(a).width); document.body.prepend(a);");
    check_values(&out, "0");
    let report = &out["measurementReads"];
    assert_eq!(report["lookups"][0]["disconnected"], true);
    assert_eq!(report["lookups"][0]["settledXpath"], FIRST);
    assert_eq!(report["reads"][0]["status"], "known");
    assert_eq!(report["nonFiniteAnswers"]["count"], 0);
}

#[test]
fn a_known_size_does_not_prove_position_or_survive_a_changed_prefix() {
    let partial = json!({(FIRST):{"sizeOnly":true,"rectSize":{"width":70,"height":11}}});
    let out = measured(
        "const r=rect(a);values.push(r.x,r.width,r.height);",
        partial.clone(),
        json!([{"xpath":FIRST,"settledXpath":FIRST}]),
    );
    check_values(&out, "NaN,70,11");
    assert_eq!(out["measurementReads"]["reads"][0]["status"], "unknown");
    let out = measured(
        "values.push(rect(a).width);",
        partial,
        json!([{"xpath":SECOND,"settledXpath":SECOND}]),
    );
    check_values(&out, "NaN");
}

#[test]
fn settled_flow_requires_a_live_check_even_when_its_coordinates_are_finite() {
    let mut flow = bounds(41);
    flow["scrollFlow"] = json!({"height":10});
    let out = measured(
        "values.push(rect(a).width);",
        json!({(FIRST):flow}),
        json!([{"xpath":FIRST,"settledXpath":FIRST}]),
    );
    check_values(&out, "NaN");
    assert_eq!(out["measurementReads"]["reads"][0]["status"], "unknown");
}

#[test]
fn mixed_feedback_preserves_scheduled_paths_and_rejects_coerced_rounds() {
    for (dictionary, expected) in [
        (None, Value::Null),
        (Some(json!([])), json!(-1)),
        (Some(json!([null])), json!(0)),
    ] {
        let mut feedback = json!({
            "round":"3", "boxes":{(FIRST):bounds(41)},
            "lookups":[{"xpath":FIRST, "settledXpath":FIRST}],
            "probePaths":[null, FIRST]
        });
        if let Some(dictionary) = dictionary {
            feedback["probeTexts"] = dictionary;
        }
        let out = run_prepared_fixture(
            "const e = document.body.appendChild(document.createElement('div')); e.getBoundingClientRect();",
            json!({"environment":{"resources":{}}}),
            &[],
            None,
            Some(feedback),
        );
        let report = &out["measurementReads"];
        assert_eq!(report["round"], 0);
        let text_run = report["lookups"][0]["textRun"]
            .as_array()
            .expect("text run");
        assert_eq!(text_run.first(), Some(&expected));
        assert_eq!(report["reads"][0]["status"], "unknown");
    }
}

#[test]
fn the_first_unknown_after_the_sample_cap_keeps_its_original_ordinal() {
    let body = "rect(a);".repeat(1024) + "a.getClientRects();rect(a);";
    let out = pair(&body);
    let report = &out["measurementReads"];
    assert_eq!(report["count"], 1026);
    assert_eq!(report["truncated"], 2);
    assert_eq!(report["reads"][1023]["repeatOf"], 1);
    assert_eq!(
        report["nonFiniteAnswers"],
        json!({
            "count":2,
            "apis":{"getClientRects":1,"getBoundingClientRect":1},
            "first":{"api":"getClientRects","xpath":FIRST,"readIndex":1025}
        })
    );
}

#[test]
fn bounded_samples_preserve_total_unknown_counts_at_both_limits() {
    let out = run_timer_fixture(
        r#"
      const e = document.body.appendChild(document.createElement('div'));
      for (let i=0;i<4100;i++) e.getBoundingClientRect();
      const detached = document.createElement('section');
      document.body.dataset.width = String(detached.getBoundingClientRect().width);
    "#,
    );
    let report = &out["measurementReads"];
    assert_eq!(report["count"], 4101);
    assert_eq!(report["reads"].as_array().expect("reads").len(), 1024);
    assert_eq!(report["truncated"], 3077);
    assert_eq!(report["lookups"].as_array().expect("lookups").len(), 4096);
    assert_eq!(report["lookupCount"], 4101);
    assert_eq!(report["nonFiniteAnswers"]["count"], 4100);
    assert_eq!(
        report["nonFiniteAnswers"]["apis"]["getBoundingClientRect"],
        4100
    );
    assert_eq!(report["nonFiniteAnswers"]["first"]["readIndex"], 1);
    assert!(
        out["html"]
            .as_str()
            .expect("html")
            .contains("data-width=\"0\"")
    );
}

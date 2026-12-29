//! The observed worker report, independent of Rust's deadline storage.
use super::run_selected_fixture;
use serde_json::{Value, json};

fn choose(script: &str, request: Value) -> Value {
    run_selected_fixture(script, json!({"executionTime":request}), &[])["timeStates"].take()
}

#[test]
fn a_requested_deadline_can_be_settle_but_not_an_unobserved_time() {
    let script = r#"
setTimeout(() => { document.body.dataset.stage = "ready"; }, 800);
setTimeout(() => { document.body.dataset.second = "done"; }, 800);
setTimeout(() => { document.body.dataset.last = "visible"; }, 10500);
"#;
    for (at, error) in [
        (499.0_f64, Some("time-before-settle")),
        (500., None),
        (799.5, None),
        (900., Some("not-an-offered-due-time")),
        (10500., None),
        (10501., Some("beyond-virtual-horizon")),
    ] {
        let report = choose(script, json!({"selection":"time", "timeMs":at}));
        assert_eq!(report["selectionError"], json!(error), "{at} {report}");
        assert_eq!(report["beyondHorizon"], false);
        assert_eq!(report["capped"], false);
        assert_eq!(report["unfinishedFromMs"], Value::Null);
        assert!(report.get("unknown").is_none());
        let offered = report["offered"].as_array().expect("choices");
        assert_eq!(offered.len(), 3);
        assert_eq!(offered[0]["provenance"], "time:settle");
        assert_eq!(offered[1]["provenance"], "time:t800");
        assert_eq!(offered[2]["afterSettleMs"], 10000);
        if error.is_none() {
            assert_eq!(report["selection"]["timeMs"], at.round() as u64);
        } else {
            assert!(report["selection"].is_null());
        }
    }
}

#[test]
fn horizon_and_count_limits_keep_the_first_completed_choices() {
    let script = r#"
for (const at of [1500, 800, 900, 1000, 600, 700, 1200, 1400, 1100, 10501]) {
  setTimeout(() => { document.body.dataset.clock = String(at); }, at);
}
"#;
    let report = choose(script, json!({"selection":"shown"}));
    assert_eq!(report["beyondHorizon"], true);
    assert_eq!(report["capped"], true);
    assert_eq!(
        report["unknown"],
        "time-states-beyond-the-count-or-horizon-bound-are-unknown"
    );
    assert_eq!(report["offered"].as_array().expect("choices").len(), 8);
    assert_eq!(report["offered"][7]["timeMs"], 1200);
    assert_eq!(report["shown"], "settled");
    assert_eq!(report["selection"]["kind"], "settle");
}

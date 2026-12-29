//! The states of a page over virtual time.

use crate::expanded::{
    expanded_element_by_id, expanded_model, expanded_root, expanded_text, find_element_by_class,
    find_element_by_tag, report_json, style_entries,
};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use crate::runtime_fixture::{overflow_switch_script, runtime_style_script, runtime_target_script};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn write_time_state_fixture(root: &Path) {
    write_fixture(
        root,
        &runtime_style_script(
            r#"
const target = document.createElement('span');
target.id = 'auto-hide';
target.textContent = 'hide me';
const carousel = document.createElement('section');
carousel.id = 'carousel';
const slide = document.createElement('div');
slide.id = 'slide';
slide.textContent = 'slide one';
carousel.appendChild(slide);
const wrapper = document.createElement('div');
wrapper.appendChild(target);
wrapper.appendChild(carousel);
window.__duiTarget = wrapper;
setTimeout(() => {
  target.style.display = 'none';
  setTimeout(() => {
    slide.setAttribute('data-continuation', 'yes');
    slide.textContent = 'slide one continued';
  }, 0);
}, 3000);
let index = 1;
setInterval(() => {
  index += 1;
  carousel.setAttribute('data-slide-index', String(index));
}, 4000);
"#,
        ),
    );
}

/// The moment of the default output, the label of the state, and the text of the target.
fn shown_by_default(script: &str) -> (Value, bool, String) {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_target_script(script));
    let out = directory.path().join("shown.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let model = expanded_model(&out);
    let labelled = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|one| one["code"] == "shown-before-the-end");
    let text = serde_json::to_string(&model["components"]).expect("components");
    let time = model["executedDocument"]["time"]["selection"]["id"].clone();
    (time, labelled, text)
}

#[test]
fn a_page_is_shown_after_its_last_change_or_as_it_settled() {
    let steps = "target.textContent = 'step-first';
setTimeout(() => target.textContent = 'step-last', 3000);";
    let (time, labelled, text) = shown_by_default(steps);
    assert_eq!((time, labelled), (json!("t3000"), false));
    assert!(text.contains("step-last"));
    let endless = format!("{steps} setInterval(() => target.title += 'x', 2000);");
    let (time, labelled, text) = shown_by_default(&endless);
    assert_eq!((time, labelled), (json!("settle"), true));
    assert!(text.contains("step-first") && !text.contains("step-last"));
}

#[test]
fn the_combined_output_is_no_selected_time() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    let out = directory.path().join("time-combined.json");
    let report = directory.path().join("time-combined-report.json");
    let report_arg = report.to_string_lossy().into_owned();
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execute-time-ms",
            "combined",
            "--execution-report",
            &report_arg,
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let time = &model["executedDocument"]["time"];
    assert!(
        time.get("selection").is_none(),
        "the combined view is not a selected time state: {model}"
    );
    assert_eq!(time["maxStates"], 8, "{model}");
    assert_eq!(time["horizonMs"], 10000, "{model}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
    let display = style_entries(target, "display");
    assert!(
        display.iter().any(|entry| {
            entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.starts_with("time-dependent:"))
        }),
        "the final post-settle display value stays unresolved in the combined view: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let slide = expanded_element_by_id(&root, "slide").expect("carousel slide");
    assert_eq!(
        expanded_text(slide),
        "slide one continued",
        "the combined view uses the final document rather than the settle snapshot"
    );
    let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
    assert!(
        carousel["props"]["data-slide-index"].is_object(),
        "a later interval mutation is present in the final combined document: {}",
        serde_json::to_string_pretty(carousel).unwrap_or_default()
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("execution report"))
        .expect("execution report json");
    assert!(
        raw.pointer("/timeStates/offered")
            .and_then(Value::as_array)
            .is_some_and(|states| states.iter().any(|state| state["id"] == "t3000")),
        "{raw}"
    );
    assert!(
        raw.pointer("/timeStates/selection")
            .is_some_and(Value::is_null),
        "{raw}"
    );
    assert!(
        raw.pointer("/timeStates/selectionError")
            .is_some_and(Value::is_null),
        "{raw}"
    );
}

fn write_never_settled_fixture(root: &Path, setup: &str) {
    write_fixture(
        root,
        &runtime_target_script(&format!(
            r#"
target.id = 'never-settled-target';
target.style.width = '42px';
{setup}
"#
        )),
    );
}

fn assert_never_settled_target_is_time_dependent(root: &Path, label: &str) {
    let out = root.join(format!("{label}.json"));
    let report = root.join(format!("{label}-report.json"));
    let report_arg = report.to_string_lossy().into_owned();
    let (response, stderr) = run_expand(
        root,
        &out,
        &["--execute", "--execution-report", &report_arg],
    );
    assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{label}: {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{label}: the combined output of a never-settled execution is not verification evidence: {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "never-settled-time-dependent",
        "{label}: {response}"
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("execution report"))
        .expect("execution report json");
    assert_eq!(raw["settled"], false, "{label}: {raw}");
    assert_eq!(raw["completedWithoutFatalError"], true, "{label}: {raw}");
    assert!(
        raw.pointer("/settle/virtualTime")
            .is_some_and(Value::is_null),
        "{label}: {raw}"
    );
    assert!(
        raw.pointer("/settle/pendingTimers")
            .and_then(Value::as_u64)
            .is_some_and(|pending| pending > 0),
        "{label}: {raw}"
    );
    let expanded_root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&expanded_root, "never-settled-target")
        .expect("never-settled target");
    let widths = style_entries(target, "width");
    assert!(
        widths.iter().any(|entry| {
            entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.starts_with("time-dependent:"))
        }),
        "{label}: a never-settled timer mutation must not leave width as a bound-dependent fact: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn never_settled_self_rescheduling_closure_chain_is_time_dependent() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_never_settled_fixture(
        directory.path(),
        r#"
let count = 0;
function tick() {
  count += 1;
  target.textContent = 'tick ' + count;
  setTimeout(() => tick(), 100);
}
setTimeout(() => tick(), 100);
"#,
    );
    assert_never_settled_target_is_time_dependent(directory.path(), "closure-chain");
}

#[test]
fn never_settled_zero_delay_chain_is_time_dependent() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_never_settled_fixture(
        directory.path(),
        r#"
let count = 0;
function step() {
  count += 1;
  target.setAttribute('data-count', String(count));
  setTimeout(() => step(), 0);
}
setTimeout(() => step(), 0);
"#,
    );
    assert_never_settled_target_is_time_dependent(directory.path(), "zero-delay-chain");
}

#[test]
fn explicit_time_selection_waits_for_layout_feedback_but_requires_a_final_offer() {
    // A first-pass unknown width can move settle in either direction.
    // Even a persistent early mutation must never select the default tree.
    for (condition, selectable) in [
        ("!Number.isFinite(width)", true),
        ("width > 0", false),
        ("true", false),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        let script = overflow_switch_script("false")
            + &format!(
                r#"
const width = cell.getBoundingClientRect().width;
if ({condition}) {{
  setTimeout(() => {{ status.textContent = 'still loading'; }}, 300);
}}
setTimeout(() => {{ status.textContent = 'selected'; }}, 600);
"#
            );
        write_fixture(root, &script);
        let out = root.join("time-layout.json");
        let (response, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "600"]);
        if selectable {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response}"
            );
            let model = expanded_model(&out);
            let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            let status = find_element_by_class(&tree, "status").expect("status");
            assert_eq!(expanded_text(status), "selected");
            assert_eq!(
                model["executedDocument"]["time"]["selection"]["timeMs"],
                600
            );
        } else {
            assert_eq!(
                response["execution"]["status"], "execution-failed",
                "{stderr} {response}"
            );
            assert!(
                response.to_string().contains("time-before-settle"),
                "{response}"
            );
        }
    }
}

#[test]
fn settle_time_state_can_be_selected_explicitly() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    for time in ["500", "settle"] {
        let out = directory.path().join(format!("time-{time}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &["--execute", "--execute-time-ms", time],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        let state = &model["executedDocument"]["time"];
        assert_eq!(state["selection"]["id"], "settle", "{model}");
        assert_eq!(state["selection"]["provenance"], "time:settle", "{model}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
        assert!(
            style_entries(target, "display").is_empty(),
            "the exact settle state still draws the element: {}",
            serde_json::to_string_pretty(target).unwrap_or_default()
        );
        let slide = expanded_element_by_id(&root, "slide").expect("first carousel slide");
        assert_eq!(expanded_text(slide), "slide one");
        let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
        assert!(
            carousel["props"]["data-slide-index"].is_null(),
            "no post-settle interval mutation is part of settle: {}",
            serde_json::to_string_pretty(carousel).unwrap_or_default()
        );
    }
}

#[test]
fn selected_time_state_makes_timer_and_zero_delay_continuation_facts() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    let out = directory.path().join("time-3000.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-time-ms", "3000"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["selection"]["id"], "t3000", "{model}");
    assert_eq!(time["selection"]["provenance"], "time:t3000", "{model}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
    let display = style_entries(target, "display");
    assert!(
        display
            .iter()
            .any(|entry| entry["value"]["kind"] != "unresolved"
                && serde_json::to_string(&entry["value"]).is_ok_and(|text| text.contains("none"))),
        "t=3000 must draw the element hidden as a fact: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let slide = expanded_element_by_id(&root, "slide").expect("carousel slide");
    assert_eq!(expanded_text(slide), "slide one continued");
    assert!(
        slide["props"]["data-continuation"]["value"] == "yes",
        "the zero-delay continuation belongs to t3000: {}",
        serde_json::to_string_pretty(slide).unwrap_or_default()
    );
    let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
    assert!(
        carousel["props"]["data-slide-index"].is_null(),
        "the later interval state is not part of t3000: {}",
        serde_json::to_string_pretty(carousel).unwrap_or_default()
    );
}

#[test]
fn interval_states_belong_to_the_firing_and_requeue_after_existing_deadlines() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'ticks';
target.textContent = '';
let count = 0;
const timer = setInterval(() => {
  count += 1;
  target.textContent += 'tick' + count;
  Promise.resolve().then(() => setTimeout(() => {
    target.textContent += '/continued';
  }, 0));
  if (count === 2) clearInterval(timer);
}, 1000);
setTimeout(() => { target.textContent += '/already-queued/'; }, 2000);
"#,
        ),
    );
    for (time, expected) in [
        ("1000", "tick1/continued"),
        ("2000", "tick1/continued/already-queued/tick2/continued"),
    ] {
        let out = root.join(format!("tick-{time}.json"));
        let report = root.join(format!("report-{time}.json"));
        let (reply, stderr) = run_expand(
            root,
            &out,
            &[
                "--execute",
                "--execute-time-ms",
                time,
                "--execution-report",
                report.to_str().expect("report path"),
            ],
        );
        let raw = report_json(&report);
        let times: Vec<_> = raw["timeStates"]["offered"]
            .as_array()
            .expect("offered times")
            .iter()
            .filter(|s| s["kind"] == "time")
            .filter_map(|s| s["timeMs"].as_u64())
            .collect();
        assert_eq!(times, [1000, 2000]);
        assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
        let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let target = expanded_element_by_id(&tree, "ticks").expect("selected target");
        assert_eq!(expanded_text(target), expected);
    }
}

#[test]
fn fractional_window_timers_share_one_selectable_millisecond_in_the_model() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'ticks';
target.textContent = '';
const interval = setInterval(() => {
  target.textContent += 'first';
  clearInterval(interval);
}, 1000.8);
setTimeout(() => { target.textContent += '/second'; }, 1000.2);
"#,
        ),
    );
    let out = root.join("expanded.json");
    let report = root.join("report.json");
    let (reply, stderr) = run_expand(
        root,
        &out,
        &[
            "--execute",
            "--execute-time-ms",
            "1000",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let raw = report_json(&report);
    let model = report_json(&out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["offered"], raw["timeStates"]["offered"]);
    assert_eq!(time["offered"].as_array().expect("times").len(), 2);
    assert_eq!(time["selection"]["timeMs"], 1000);
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&tree, "ticks").expect("target");
    assert_eq!(expanded_text(target), "first/second");
}

#[test]
fn cancelled_interval_does_not_invent_a_state_beyond_the_horizon() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
const interval = setInterval(() => {
  clearInterval(interval);
  target.textContent = 'done';
}, 6000);
"#,
        ),
    );
    let report = root.join("report.json");
    let (reply, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &report);
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let raw = report_json(&report);
    let states = &raw["timeStates"];
    assert_eq!(states["beyondHorizon"], false);
    assert_eq!(states["capped"], false);
    let offered = states["offered"].as_array().expect("offered times");
    assert_eq!(offered.len(), 2);
    assert_eq!(offered[1]["timeMs"], 6000);
}

#[test]
fn zero_delay_interval_yields_to_a_queued_cancellation_without_changing_its_id() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'counter';
let calls = 0;
const interval = setInterval(() => { calls++; }, 0);
setTimeout(() => {
  clearInterval(interval);
  target.textContent = String(calls);
}, 0);
"#,
        ),
    );
    let out = root.join("counter.json");
    let (reply, stderr) = run_expand(root, &out, &["--execute"]);
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&tree, "counter").expect("counter");
    assert_eq!(expanded_text(target), "1");
}

#[test]
fn unfinished_timer_deadline_keeps_combined_preview_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
setTimeout(() => target.textContent = 'complete', 600);
setTimeout(() => {
  target.textContent = 'partial';
  setInterval(() => {}, 0);
}, 700);
setTimeout(() => target.textContent = 'later', 800);
"#,
        ),
    );
    for label in ["fresh", "repeat"] {
        let path = directory.path().join(format!("{label}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &path,
            &["--execute", "--execute-time-ms", "combined"],
        );
        let execution = &response["execution"];
        assert_eq!(execution["status"], "executed", "{stderr} {response}");
        assert_eq!(
            execution["verification"]["reason"], "timer-drain-incomplete",
            "{response}"
        );
        let model = expanded_model(&path);
        let times = &model["executedDocument"]["time"];
        assert_eq!(
            times["offered"].as_array().expect("states").len(),
            2,
            "{times}"
        );
        assert_eq!(times["offered"][1]["timeMs"], 600);
    }
    for ms in ["600", "700", "800"] {
        let path = directory.path().join(format!("at-{ms}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &path,
            &["--execute", "--execute-time-ms", ms],
        );
        let execution = &response["execution"];
        if ms == "600" {
            assert_eq!(execution["status"], "executed", "{stderr} {response}");
            assert!(execution["verification"].is_null(), "{response}");
            assert_eq!(
                expanded_model(&path)["executedDocument"]["time"]["selection"]["id"],
                "t600"
            );
        } else {
            assert!(
                execution["reason"]
                    .as_str()
                    .is_some_and(|s| s.contains("not-an-offered-due-time")),
                "{stderr} {response}"
            );
        }
    }
}

#[test]
fn recurring_work_past_the_horizon_keeps_combined_preview_verifiable() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
let ticks = 0;
setInterval(() => target.textContent = String(++ticks), 2000);
"#,
        ),
    );
    let path = directory.path().join("interval.json");
    let (response, stderr) = run_expand(directory.path(), &path, &["--execute"]);
    let execution = &response["execution"];
    assert_eq!(execution["status"], "executed", "{stderr} {response}");
    assert!(execution["verification"].is_null(), "{response}");
    let model = expanded_model(&path);
    assert!(
        model["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .all(|diagnostic| diagnostic["code"] != "timer-drain-incomplete"),
        "{}",
        model["diagnostics"]
    );
    assert_eq!(model["executedDocument"]["time"]["beyondHorizon"], true);
}

#[test]
fn time_state_beyond_the_virtual_horizon_is_explicitly_unavailable() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
setTimeout(() => target.setAttribute('data-late', 'yes'), 11000);
"#,
        ),
    );
    let out = directory.path().join("time-late.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-time-ms", "11000"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("beyond-virtual-horizon")),
        "{stderr} {response}"
    );
}

#[test]
fn performance_now_animation_reaches_its_final_virtual_time_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const start = performance.now();
const frame = () => {
  const progress = Math.min(1, (performance.now() - start) / 100);
  target.style.opacity = String(progress);
  if (progress < 1) requestAnimationFrame(frame);
};
requestAnimationFrame(frame);
"#,
        ),
    );
    let out = directory.path().join("performance-animation.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    let opacity = style_entries(target, "opacity")
        .into_iter()
        .find_map(|entry| entry["value"]["value"].as_f64());
    assert_eq!(
        opacity,
        Some(1.0),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn a_late_finish_cannot_retime_an_earlier_animation_snapshot() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const effect = target.animate([{opacity:0},{opacity:1}],4000);
fetch('/pending');
setTimeout(() => {
  effect.finish();
  target.textContent = 'ready';
}, 3000);
"#,
        ),
    );
    let out = directory.path().join("snapshot.json");
    let report = directory.path().join("report.json");
    for (selection, time, start) in [("settle", 500, 0), ("3000", 3000, -1000)] {
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execute-time-ms",
                selection,
                "--execution-report",
                &report.to_string_lossy(),
            ],
        );
        let execution = &response["execution"];
        assert_eq!(execution["status"], "executed", "{stderr} {response}");
        let timing = &execution["evidence"]["timing"];
        assert_eq!(timing["selectedMs"], time, "{timing}");
        assert_eq!(timing["settleMs"], 500);
        assert_eq!(timing["pendingRequests"], 1);
        assert_eq!(timing["scriptAnimations"], 1);
        assert_eq!(timing["recordedEffects"], 1);
        assert_eq!(timing["drain"]["pendingTimers"], 0);
        assert_eq!(
            execution["verification"]["reason"],
            "script-animation-unverified"
        );
        let raw: Value = serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
        assert_eq!(raw["scriptEffects"][0]["startMs"], start);
    }
}

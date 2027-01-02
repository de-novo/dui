//! Virtual timers, their order and the bounds of a drain.

mod classic;
mod deadlines;

use super::*;

#[test]
fn microtask_continuations_finish_before_later_virtual_timers() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let html = build.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><head><script type="module">
const status = document.createElement('div');
status.id = 'status';
status.textContent = 'loading';
document.body.appendChild(status);
setTimeout(() => {
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => {
      setTimeout(() => {
        const row = document.createElement('div');
        row.id = 'row';
        row.textContent = 'loaded row';
        document.body.appendChild(row);
      }, 0);
    });
}, 1000);
setTimeout(() => {
  document.body.setAttribute('data-' + 'late', 'yes');
}, 300000);
</script></head><body></body></html>"#,
    )
    .expect("html");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: None,
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({
            "executionTime": {"selection": "time", "timeMs": 1000},
            "environment": {"resources": {}}
        }),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    assert_eq!(
        output.output["timeStates"]["selection"]["timeMs"],
        serde_json::json!(1000),
        "{}",
        output.output
    );
    assert_eq!(
        output.output["timeStates"]["selectionError"],
        serde_json::Value::Null,
        "{}",
        output.output
    );
    let html = output.output["html"].as_str().expect("html");
    assert!(html.contains(r#"id="row""#), "{html}");
    assert!(!html.contains("data-late"), "{html}");
}

#[test]
fn a_timer_that_reschedules_its_own_callback_stops_at_the_recurring_bound() {
    let output =
        run_timer_fixture("function poll() { setTimeout(poll, 1000); }\nsetTimeout(poll, 1000);");
    assert_eq!(output["settled"], true, "{output}");
    let drain = &output["timerDrain"];
    assert_eq!(drain["recurringFired"], serde_json::json!(512), "{drain}");
    assert_eq!(drain["remaining"], serde_json::json!(1), "{drain}");
}

#[test]
fn finite_one_shot_work_past_the_recurring_bound_finishes_before_settle() {
    let output = run_timer_fixture(
        "let steps = 0;\nfunction step() {\n  steps += 1;\n  if (steps < 3000) { setTimeout(() => step(), 0); return; }\n  const done = document.createElement('div');\n  done.id = 'done';\n  document.body.appendChild(done);\n}\nsetTimeout(() => step(), 100);",
    );
    assert_eq!(output["settled"], true, "{output}");
    assert_eq!(
        output["settle"]["pendingTimers"],
        serde_json::json!(0),
        "{}",
        output["settle"]
    );
    let html = output["html"].as_str().expect("html");
    assert!(html.contains(r#"id="done""#), "{}", output["timerDrain"]);
}

#[test]
fn unfinished_timer_deadlines_are_not_selectable() {
    let script = r#"
setTimeout(() => { document.body.dataset.first = 'complete'; }, 600);
setTimeout(() => {
  document.body.dataset.partial = 'yes';
  setInterval(() => {}, 0);
}, 700);
setTimeout(() => { document.body.dataset.future = 'yes'; }, 800);
"#;
    for ms in [600, 700, 800] {
        let out = run_selected_fixture(
            script,
            serde_json::json!({"executionTime": {"selection":"time","timeMs":ms}}),
            &[],
        );
        assert_eq!(out["settle"]["pendingTimers"], 2);
        let times = &out["timeStates"];
        assert_eq!(
            times["offered"].as_array().expect("times").len(),
            2,
            "{times}"
        );
        assert_eq!(times["offered"][1]["timeMs"], 600);
        assert_eq!(times["beyondHorizon"], false);
        assert_eq!(times["capped"], false);
        assert_eq!(times["unfinishedFromMs"], 700);
        if ms == 600 {
            assert_eq!(times["selection"]["timeMs"], 600);
            let html = out["html"].as_str().expect("html");
            assert!(html.contains("data-first"));
            assert!(!html.contains("data-partial"));
        } else {
            assert!(times["selection"].is_null());
            assert_eq!(times["selectionError"], "not-an-offered-due-time");
        }
    }
}

#[test]
fn recurring_work_pending_only_past_the_horizon_is_not_unfinished() {
    let output = run_timer_fixture(
        r#"
let ticks = 0;
setInterval(() => { document.body.dataset.ticks = String(++ticks); }, 2000);
"#,
    );
    let times = &output["timeStates"];
    assert_eq!(output["settle"]["pendingTimers"], 1);
    assert_eq!(times["beyondHorizon"], true, "{times}");
    assert!(times["unfinishedFromMs"].is_null(), "{times}");
    let offered = times["offered"].as_array().expect("times");
    assert_eq!(offered.len(), 6, "{times}");
    assert!(
        offered
            .iter()
            .all(|state| state["afterSettleMs"].as_u64() <= Some(10000))
    );
}

#[test]
fn distant_callback_chain_preserves_pending_order_across_drains() {
    let output = run_timer_fixture(
        r#"
const channel = new MessageChannel();
let ticks = 0;
function schedule() {
  setTimeout(() => channel.port2.postMessage('advance'), 30000);
}
channel.port1.onmessage = () => {
  document.body.dataset.ticks = String(++ticks);
  Promise.resolve().then(schedule);
};
schedule();
setTimeout(() => { document.body.dataset.overtook = 'yes'; }, 30000 * 514);
"#,
    );
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let html = output["html"].as_str().expect("html");
    assert!(html.contains(r#"data-ticks="512""#), "{html}");
    assert!(!html.contains("data-overtook"), "{html}");
    assert_eq!(output["timerDrain"]["remaining"], 2);
    assert_eq!(output["timeStates"]["beyondHorizon"], true);
    assert_eq!(
        output["timeStates"]["offered"]
            .as_array()
            .expect("states")
            .len(),
        1
    );
}

#[test]
fn window_timer_delays_convert_once_before_ordering_and_requeue() {
    let output = run_timer_fixture(
        r#"
const log = [];
let conversions = 0;
const timer = setInterval((label) => {
  log.push(label);
  if (log.filter(s => s === label).length === 2) clearTimeout(String(timer));
}, {valueOf() { conversions++; return 1000.8; }}, 'tick');
setTimeout(() => log.push('timeout'), '1000.2');
setTimeout(() => log.push('overflow'), 2147483648);
setTimeout(() => log.push('infinite'), Infinity);
setTimeout(() => log.push('wrapped'), 4294967297);
setTimeout(() => log.push('zero'), -1);
setTimeout(() => {
  document.body.dataset.result = conversions + ':' + log.join(',');
}, 2001);
"#,
    );
    let html = output["html"].as_str().expect("html");
    assert!(
        html.contains("1:overflow,infinite,zero,wrapped,tick,timeout,tick"),
        "{html}"
    );
    assert_eq!(output["timerDrain"]["remaining"], 0);
    assert_eq!(output["timeStates"]["beyondHorizon"], false);
}

#[test]
fn late_one_shot_continuations_and_independent_timers_still_run() {
    let output = run_timer_fixture(
        r#"
setTimeout(() => {
  document.body.dataset.late = 'yes';
  setTimeout(() => { document.body.dataset.continued = 'yes'; }, 0);
  for (let i = 0; i < 640; i++) {
    setTimeout(() => { document.body.dataset.last = String(i); }, 30000);
  }
}, 11000);
"#,
    );
    let html = output["html"].as_str().expect("html");
    assert!(html.contains(r#"data-late="yes""#), "{html}");
    assert!(html.contains(r#"data-continued="yes""#), "{html}");
    assert!(html.contains(r#"data-last="639""#), "{html}");
    assert_eq!(output["timerDrain"]["remaining"], 0);
    assert_eq!(output["timeStates"]["beyondHorizon"], true);
}

#[test]
fn an_endless_one_shot_chain_stops_at_the_backstop() {
    let output = run_timer_fixture("function poll() { setTimeout(() => poll(), 1000); }\npoll();");
    assert_eq!(output["settled"], true, "{output}");
    let drain = &output["timerDrain"];
    assert_eq!(drain["fired"], serde_json::json!(8192), "{drain}");
    assert_eq!(drain["recurringFired"], serde_json::json!(0), "{drain}");
    assert_eq!(drain["remaining"], serde_json::json!(1), "{drain}");
}

#[test]
fn a_finite_loader_keeps_its_last_deadline_after_the_offer_limit() {
    let script = r#"
const target = document.body.appendChild(document.createElement('p'));
target.textContent = 'loading';
for (let i=1;i<=8;i++) setTimeout(() => target.textContent = i,500 + i * 250);
setTimeout(() => target.textContent = 'ready',3000);
"#;
    for selection in [
        serde_json::json!({"selection":"shown"}),
        serde_json::json!({"selection":"time","timeMs":3000}),
    ] {
        let output =
            run_selected_fixture(script, serde_json::json!({"executionTime":selection}), &[]);
        assert_eq!(output["errors"], serde_json::json!([]), "{output}");
        assert!(
            output["html"]
                .as_str()
                .is_some_and(|html| html.contains("<p>ready</p>")),
            "{output}"
        );
        assert_eq!(output["timeStates"]["capped"], true, "{output}");
        let offered: Vec<_> = output["timeStates"]["offered"]
            .as_array()
            .expect("time options")
            .iter()
            .filter(|item| item["kind"] == "time")
            .map(|item| item["timeMs"].as_u64().expect("deadline"))
            .collect();
        assert_eq!(offered, [750, 1000, 1250, 1500, 1750, 2000, 3000]);
    }
}

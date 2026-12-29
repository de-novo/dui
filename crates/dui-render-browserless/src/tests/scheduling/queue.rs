//! These cases cross the worker boundary with a live document and event loop.
use super::*;

#[path = "../../../../../fixtures/state-replay/focus_timers.rs"]
mod focus_timers;

#[test]
fn idle_starts_at_a_full_fifty_millisecond_gap() {
    for (delay, expected) in [(49, "busy;idle;"), (50, "idle;busy;")] {
        let output = run_timer_fixture(&order_recorder(&format!(
            "setTimeout(() => mark('busy'), {delay});
             requestIdleCallback(() => mark('idle'));"
        )));
        assert_eq!(order_attribute(&output), expected, "{output}");
    }
}

#[test]
fn a_checkpoint_can_cancel_an_interval_and_promote_another_task() {
    let output = run_timer_fixture(&order_recorder(
        r#"const c = new TaskController({priority:'background'});
const id = setInterval(() => {
  mark('interval');
  Promise.resolve().then(() => {
    clearInterval(id);
    c.setPriority('user-blocking');
    mark('change');
  });
}, 0);
setTimeout(() => mark('once'), 0);
scheduler.postTask(() => mark('promoted'), {signal:c.signal});"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "interval;change;promoted;once;",
        "{output}"
    );
}

#[test]
fn refocusing_during_blur_drains_the_listeners_promise_before_the_next_timer() {
    for synchronous in [false, true] {
        let output = run_timer_fixture(&order_recorder(&focus_timers::input(synchronous)));
        assert_eq!(
            order_attribute(&output),
            "blur;reaction;last;",
            "sync={synchronous}: {output}"
        );
    }
}

#[test]
fn focus_work_from_the_last_checkpoint_precedes_the_settled_picture() {
    let script = focus_timers::repeat(2);
    let at_rest = run_selected_fixture(
        &script,
        serde_json::json!({"executionTime":{"selection":"settle"}}),
        &[],
    );
    let last = run_timer_fixture(&script);
    for output in [&at_rest, &last] {
        let html = output["html"].as_str().expect("html");
        assert!(html.contains(r#"data-blurs="2""#), "{html}");
        assert_eq!(output["settle"]["pendingTimers"], 0);
    }
    assert_eq!(at_rest["timeStates"]["selection"]["kind"], "settle");
}

#[test]
fn focus_work_that_repeats_keeps_its_deadline_when_the_budget_runs_out() {
    for timer in [false, true] {
        let mut script = focus_timers::repeat(1600);
        if timer {
            script.push_str("setTimeout(() => document.body.dataset.late = 'fired', 16);");
        }
        let output = run_timer_fixture(&script);
        let html = output["html"].as_str().expect("html");
        assert!(!html.contains("data-late="), "{html}");
        let drain = &output["timerDrain"];
        assert_eq!(drain["recurringFired"], 512, "{drain}");
        assert_eq!(drain["remaining"], 1 + u32::from(timer), "{drain}");
        assert_eq!(output["settle"]["pendingTimers"], drain["remaining"]);
        assert!(output["settle"]["virtualTime"].is_null());
        // Until settlement there is no selectable time axis. The queue
        // still has the original deadline, checked by the driver tests.
        assert!(output["timeStates"]["unfinishedFromMs"].is_null());
        assert_eq!(output["timeStates"]["offered"], serde_json::json!([]));
    }
}

#[test]
fn focus_work_after_settlement_blocks_the_next_unfinished_deadline() {
    let output = run_timer_fixture(&format!(
        "setTimeout(() => {{ {} }}, 600);",
        focus_timers::repeat(1600)
    ));
    assert_eq!(output["settle"]["virtualTime"], 500);
    assert_eq!(output["settle"]["pendingTimers"], 1);
    assert_eq!(output["timeStates"]["unfinishedFromMs"], 616);
}

#[test]
fn cancellation_checks_the_realm_and_task_kind() {
    let output = run_timer_fixture(&order_recorder(
        r#"const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
const id = frame.setTimeout(() => mark('frame'), 1);
clearTimeout(id);
frame.cancelAnimationFrame(id);
const animation = requestAnimationFrame(() => mark('animation'));
clearInterval(animation);
frame.cancelAnimationFrame(animation);
frame.clearTimeout(frame.setTimeout(() => mark('cancelled'), 1));"#,
    ));
    assert_eq!(order_attribute(&output), "frame;animation;", "{output}");
}

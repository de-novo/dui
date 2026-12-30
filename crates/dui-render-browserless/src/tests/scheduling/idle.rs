//! Idle callbacks with a timeout, and what the page finds instead of a scheduler.
use super::*;

#[test]
fn cancelled_idle_callbacks_and_invalid_options_leave_no_work() {
    let output = run_timer_fixture(&order_recorder(
        r#"const bad = () => mark('unexpected');
const id = requestIdleCallback(bad, {timeout:8});
cancelIdleCallback(id);
cancelIdleCallback(id);
for (const attempt of [
  () => requestIdleCallback(bad, {timeout:-1}),
  () => requestIdleCallback(bad, {timeout:Infinity}),
]) {
  try { attempt(); } catch (error) { mark(error.name); }
}
const keep = requestIdleCallback(d => mark(String(d.timeRemaining())), {timeout:11});
cancelIdleCallback(keep + 4294967296);
setTimeout(() => mark('done'), 50);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "TypeError;TypeError;11;done;",
        "{output}"
    );
}

#[test]
fn idle_timeout_precedes_a_short_gap_and_fires_once() {
    let output = run_timer_fixture(&order_recorder(
        r#"requestIdleCallback(d => mark('timeout:' + d.didTimeout + ':' + d.timeRemaining()), {timeout:10});
setTimeout(() => mark('busy'), 11);
requestIdleCallback(d => mark('idle:' + d.didTimeout + ':' + d.timeRemaining()));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "timeout:true:0;busy;idle:false:50;",
        "{output}"
    );
}

/// Pages look for `scheduler.yield` first and use a timer without it.
#[test]
fn a_page_without_a_scheduler_uses_its_timer_and_the_report_names_it() {
    let output = run_timer_fixture(&order_recorder(
        r#"const pause = globalThis.scheduler?.yield
  ? () => scheduler.yield()
  : () => new Promise((done) => setTimeout(done, 0));
pause().then(() => mark('continued'));
mark('scheduler' in window ? 'present' : 'absent');
try { new TaskController(); } catch (error) { mark(error.name); }"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "absent;ReferenceError;continued;",
        "{output}"
    );
    let missing = output["missingBrowserApis"]
        .as_array()
        .expect("missingBrowserApis");
    for name in ["scheduler", "TaskController"] {
        assert!(missing.iter().any(|own| own == name), "{missing:?}");
    }
}

//! These cases cross the worker boundary with a live document and event loop.
use super::*;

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

//! Messages, idle callbacks and prioritized tasks against timers.

use super::*;

mod broadcast;
mod focus;
#[path = "../../../../fixtures/state-replay/focus_timers.rs"]
mod focus_timers;
mod messages;
mod priority;
mod queue;

#[test]
fn message_channel_after_timeout_matches_browser_order() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('timeout'), 0);
const channel = new MessageChannel();
channel.port1.onmessage = () => mark('channel');
channel.port2.postMessage(null);
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;timeout;channel;",
        "{output}"
    );
}

#[test]
fn message_channel_before_timeout_matches_browser_order() {
    let output = run_timer_fixture(&order_recorder(
        r#"const channel = new MessageChannel();
channel.port1.onmessage = () => mark('channel');
channel.port2.postMessage(null);
setTimeout(() => mark('timeout'), 0);
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;channel;timeout;",
        "{output}"
    );
}

#[test]
fn window_post_message_is_virtual_and_ordered_against_timers() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('timeout'), 0);
window.addEventListener('message', () => mark('window-message'));
window.postMessage(null, '*');
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;timeout;window-message;",
        "{output}"
    );
}

#[test]
fn message_channel_delivery_is_fifo_across_ports() {
    let output = run_timer_fixture(&order_recorder(
        r#"const first = new MessageChannel();
const second = new MessageChannel();
first.port1.onmessage = () => {
  mark('first');
  if (!document.body.hasAttribute('data-reposted')) {
    document.body.setAttribute('data-reposted', 'yes');
    first.port2.postMessage(null);
  }
};
second.port1.onmessage = () => mark('second');
first.port2.postMessage(null);
second.port2.postMessage(null);
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;first;second;first;",
        "{output}"
    );
}

#[test]
fn message_channel_close_drops_an_already_enqueued_delivery() {
    let output = run_timer_fixture(&order_recorder(
        r#"const channel = new MessageChannel();
channel.port1.onmessage = () => mark('message');
channel.port2.postMessage(null);
channel.port1.close();
setTimeout(() => mark('timeout'), 0);"#,
    ));
    assert_eq!(order_attribute(&output), "timeout;", "{output}");
}

#[test]
fn idle_callbacks_run_after_ready_tasks_with_a_deterministic_deadline() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('timeout'), 0);
requestIdleCallback((deadline) => {
  const bounded = deadline.timeRemaining() > 0 && deadline.timeRemaining() <= 50;
  mark(`idle-first:${deadline.didTimeout}:${bounded}`);
});
requestIdleCallback((deadline) => {
  const bounded = deadline.timeRemaining() > 0 && deadline.timeRemaining() <= 50;
  mark(`idle-second:${deadline.didTimeout}:${bounded}`);
});
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;timeout;idle-first:false:true;idle-second:false:true;",
        "{output}"
    );
}

#[test]
fn idle_callback_timeout_caps_the_deadline_without_forcing_timeout() {
    let output = run_timer_fixture(&order_recorder(
        r#"requestIdleCallback((deadline) => mark(`idle:${deadline.didTimeout}:${deadline.timeRemaining()}`), { timeout: 20 });"#,
    ));
    assert_eq!(order_attribute(&output), "idle:false:20;", "{output}");
}

#[test]
fn idle_callback_timeout_fires_when_virtual_work_keeps_the_loop_busy() {
    let output = run_timer_fixture(&order_recorder(
        r#"let step = 0;
function busy() {
  mark(`busy${step}`);
  step += 1;
  if (step < 8) setTimeout(busy, 10);
}
setTimeout(busy, 0);
requestIdleCallback((deadline) => mark(`idle:${deadline.didTimeout}:${deadline.timeRemaining()}`), { timeout: 55 });"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "busy0;busy1;busy2;busy3;busy4;busy5;idle:true:0;busy6;busy7;",
        "{output}"
    );
}

#[test]
fn scheduler_yield_inside_an_idle_callback_is_a_background_continuation() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('outer-timeout'), 0);
requestIdleCallback(async () => {
  mark('idle');
  setTimeout(() => mark('inner-timeout'), 0);
  await scheduler.yield();
  mark('idle-continuation');
});"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "outer-timeout;idle;inner-timeout;idle-continuation;",
        "{output}"
    );
}

#[test]
fn scheduler_tasks_order_by_priority_against_timers_and_microtasks() {
    let output = run_timer_fixture(&order_recorder(
        r#"scheduler.postTask(() => mark('background'), { priority: 'background' }).then(() => mark('background-then'));
setTimeout(() => mark('timeout'), 0);
scheduler.postTask(() => mark('visible'), { priority: 'user-visible' }).then(() => mark('visible-then'));
scheduler.postTask(() => mark('blocking'), { priority: 'user-blocking' }).then(() => mark('blocking-then'));
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;blocking;blocking-then;timeout;visible;visible-then;background;background-then;",
        "{output}"
    );
}

#[test]
fn scheduler_tasks_with_equal_priority_run_in_posting_order() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('timeout'), 0);
scheduler.postTask(() => mark('default-first'));
scheduler.postTask(() => mark('default-second'));
Promise.resolve().then(() => mark('promise'));"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "promise;timeout;default-first;default-second;",
        "{output}"
    );
}

#[test]
fn scheduler_yield_inherits_priority_as_a_continuation() {
    let output = run_timer_fixture(&order_recorder(
        r#"scheduler.postTask(async () => {
  mark('task');
  await scheduler.yield();
  mark('continuation');
}, { priority: 'background' });
scheduler.postTask(() => mark('background'), { priority: 'background' });
setTimeout(() => mark('timeout'), 0);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "timeout;task;continuation;background;",
        "{output}"
    );
}

#[test]
fn scheduler_yield_state_crosses_promise_continuations() {
    let output = run_timer_fixture(&order_recorder(
        r#"setTimeout(() => mark('outer-timeout'), 0);
scheduler.postTask(() => {
  mark('task');
  Promise.resolve().then(async () => {
    mark('promise-continuation');
    setTimeout(() => mark('inner-timeout'), 0);
    await scheduler.yield();
    mark('yield-continuation');
  });
}, { priority: 'background' });"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "outer-timeout;task;promise-continuation;inner-timeout;yield-continuation;",
        "{output}"
    );
}

#[test]
fn scheduler_yield_state_does_not_enter_continuations_registered_outside_the_task() {
    let output = run_timer_fixture(&order_recorder(
        r#"let resolveOutside;
new Promise((resolve) => { resolveOutside = resolve; }).then(async () => {
  mark('promise-continuation');
  setTimeout(() => mark('inner-timeout'), 0);
  await scheduler.yield();
  mark('yield-continuation');
});
setTimeout(() => mark('outer-timeout'), 0);
scheduler.postTask(() => {
  mark('task');
  resolveOutside();
}, { priority: 'background' });"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "outer-timeout;task;promise-continuation;yield-continuation;inner-timeout;",
        "{output}"
    );
}

#[test]
fn scheduler_delays_are_timer_tasks_before_priority_tasks() {
    let output = run_timer_fixture(&order_recorder(
        r#"scheduler.postTask(() => mark('background-0'), { priority: 'background' });
scheduler.postTask(() => mark('visible-10'), { priority: 'user-visible', delay: 10 });
scheduler.postTask(() => mark('blocking-10'), { priority: 'user-blocking', delay: 10 });
scheduler.postTask(() => mark('visible-0'), { priority: 'user-visible' });
setTimeout(() => mark('timeout-10'), 10);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "visible-0;background-0;blocking-10;timeout-10;visible-10;",
        "{output}"
    );
}

#[test]
fn task_controller_repriortizes_pending_scheduler_tasks() {
    let output = run_timer_fixture(&order_recorder(
        r#"const controller = new TaskController({ priority: 'background' });
scheduler.postTask(() => mark('dynamic'), { signal: controller.signal });
setTimeout(() => mark('timeout'), 0);
controller.signal.addEventListener('prioritychange', (event) => mark(`prioritychange:${event.previousPriority}`));
controller.setPriority('user-blocking');"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "prioritychange:background;dynamic;timeout;",
        "{output}"
    );
}

#[test]
fn task_controller_abort_rejects_and_removes_pending_scheduler_tasks() {
    let output = run_timer_fixture(&order_recorder(
        r#"const controller = new TaskController();
scheduler.postTask(() => mark('aborted-task'), { signal: controller.signal }).then(
  () => mark('resolved'),
  (reason) => mark(`rejected:${reason && reason.name}`),
);
scheduler.postTask(() => mark('survivor'));
controller.abort();"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "rejected:AbortError;survivor;",
        "{output}"
    );
}

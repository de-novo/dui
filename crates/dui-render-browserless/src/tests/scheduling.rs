//! Messages and idle callbacks against timers.

use super::*;

mod broadcast;
mod focus;
#[path = "../../../../fixtures/state-replay/focus_timers.rs"]
mod focus_timers;
mod idle;
mod messages;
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

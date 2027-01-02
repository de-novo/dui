//! End events are scheduled in page time, without sampling animation frames.
mod support;

use serde_json::json;
use support::observe;

#[test]
fn finite_animations_end_once_and_retire_an_exiting_element() {
    let seen = observe(
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@keyframes fade { to { opacity: 0 } } @keyframes shrink { to { opacity: 0.2 } }';
document.head.append(sheet);
const box = document.createElement('div');
box.style.animationName = 'fade, shrink';
box.style.animationDuration = '200ms, 50ms';
box.style.animationIterationCount = '2, 1';
box.style.animationDelay = '-100ms, 20ms';
document.body.append(box);
const log = [];
const start = performance.now();
box.addEventListener('animationend', e => {
  log.push([e.animationName,e.elapsedTime,Math.round(performance.now()-start),e.bubbles,e.target===box]);
  if (e.animationName === 'fade') box.remove();
});
document.body.addEventListener('animationend', e => log.push(e.animationName));
setTimeout(() => document.getElementById('answer').textContent = JSON.stringify([log,box.isConnected]),500);
return null;"#,
    );
    assert_eq!(
        seen,
        json!([
            [
                ["shrink", 0.05, 70, true, true],
                "shrink",
                ["fade", 0.4, 300, true, true],
                "fade"
            ],
            false
        ])
    );
}

#[test]
fn hidden_detached_paused_infinite_and_replaced_tracks_do_not_finish() {
    let seen = observe(
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@keyframes fade { to { opacity: 0 } }';
document.head.append(sheet);
const log = [];
for(const kind of ['hidden','ancestor','removed','paused','infinite','cancelled','normal']) {
  const parent = document.createElement('div');
  const box = document.createElement('div');
  document.body.append(parent);
  parent.append(box);
  box.style.animationName = 'fade';
  box.style.animationDuration = '50ms';
  if (kind === 'paused') box.style.animationPlayState = 'paused';
  if (kind === 'infinite') box.style.animationIterationCount = 'infinite';
  if(kind === 'hidden') box.style.display = 'none';
  if(kind === 'ancestor') parent.style.display = 'none';
  box.addEventListener('animationend', () => log.push(kind));
  if(kind === 'removed') setTimeout(() => box.remove(),10);
  if(kind === 'cancelled') setTimeout(() => box.style.animation = 'none',10);
}
setTimeout(() => document.getElementById('answer').textContent = JSON.stringify(log),200);
return null;"#,
    );
    assert_eq!(seen, json!(["normal"]));
}

#[test]
fn only_a_live_keyframe_rule_can_finish_and_a_failed_read_is_harmless() {
    let seen = observe(
        r#"
const sheet = document.createElement("style");
sheet.textContent = "@keyframes exit { to { opacity: 0 } }";
document.head.append(sheet);
const log = [];
for (const name of ["exit", "absent"]) {
  const el = document.body.appendChild(document.createElement("div"));
  el.style.animation = name + " 100ms";
  el.addEventListener("animationend", e => log.push(e.animationName));
}
const broken = document.body.appendChild(document.createElement("section"));
broken.style.animation = "var(--missing)";
broken.addEventListener("animationend", () => log.push("broken"));
setTimeout(() => document.getElementById("answer").textContent = JSON.stringify(log), 200);
return null;"#,
    );
    assert_eq!(seen, json!(["exit"]));
}

//! Script animations on the virtual clock.

use super::*;

#[test]
fn finite_script_effects_follow_virtual_time_and_do_not_install_keyframes() {
    let result = run_timer_fixture(
        r#"
const target = document.body.appendChild(document.createElement('span'));
target.style.width = '12px';
const a = target.animate([{width:'6px'},{width:'8px'}],{id:'fade',delay:10,duration:20,iterations:2});
const entries = [a.id, a.playState, document.getAnimations().length, document.body.getAnimations().length,
  document.body.getAnimations({subtree:true})[0] === a, a.finished === a.finished];
a.finished.then(done => entries.push(done === a, a.playState, a.currentTime, target.getAnimations().length));
a.onfinish = () => {document.body.dataset.track = entries.join(',') + ',' + target.style.width;};
setTimeout(() => entries.push(a.currentTime),25);
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(
        html.contains("fade,running,1,0,true,true,25,true,finished,50,0,12px"),
        "{html}"
    );
    assert_eq!(result["scriptAnimationCount"], 1);
    assert_eq!(result["settle"]["pendingTimers"], 0);
}

#[test]
fn forward_fill_keeps_the_finished_effect_until_cancellation() {
    let result = run_timer_fixture(
        r#"
const a = document.body.animate({opacity:[0,1]}, {delay:100,duration:0,fill:'both'});
a.onfinish = () => {
  const before = [a.playState, a.currentTime, a.playbackRate, document.getAnimations().length];
  a.cancel();
  document.body.dataset.track = [...before, a.playState, document.getAnimations().length].join(',');
};
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("finished,100,1,1,idle,0"), "{html}");
    assert_eq!(result["settle"]["pendingTimers"], 0);
}

#[test]
fn script_effect_cancel_finish_and_unsupported_timing_are_distinct() {
    let result = run_timer_fixture(
        r#"
const a = document.body.animate([], 50);
a.finished.catch(e => document.body.dataset.error = e.name);
a.addEventListener('cancel', () => document.body.dataset.cancel = a.playState);
a.onfinish = () => document.body.dataset.bad = 'finished';
a.cancel(); a.cancel();
const b = document.body.animate([], 500);
b.finish(); b.finish();
b.finished.then(() => document.body.dataset.done = String(b.currentTime));
const rejected = [];
for (const timing of [-1,{duration:10001},{pseudoElement:'::before'}]) {
  try {document.body.animate([],timing);} catch(e) {rejected.push(e.name);}
}
document.body.dataset.unsupported = rejected.join(',');
"#,
    );
    let html = result["html"].as_str().expect("html");
    for marker in [
        "data-error=\"AbortError\"",
        "data-cancel=\"idle\"",
        "data-done=\"500\"",
        "TypeError,NotSupportedError,NotSupportedError",
    ] {
        assert!(html.contains(marker), "{html}");
    }
    assert!(!html.contains("data-bad="));
    assert_eq!(result["scriptAnimationCount"], 2);
    assert_eq!(result["settle"]["pendingTimers"], 0);
}

#[test]
fn effects_reach_the_output_with_their_start_and_target() {
    let result = run_timer_fixture(
        r#"
document.body.innerHTML = '<i></i><b></b>';
const [i, b] = document.body.children;
i.animate({ opacity: [0, 1] }, { duration: 100, iterations: Infinity, easing: 'ease-in' });
i.animate({ opacity: [1, 0] }, 50).cancel();
setTimeout(() => {
  const finished = b.animate([{ left: '1px' }], { duration: 400, fill: 'forwards' });
  setTimeout(() => finished.finish(), 100);
}, 300);
let end = 'none';
try { i.getAnimations()[0].finish(); } catch (error) { end = error.name; }
document.body.dataset.end = end;
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("data-end=\"InvalidStateError\""), "{html}");
    let effects = result["scriptEffects"].as_array().expect("effects");
    let [endless, finished] = &effects[..] else {
        panic!("the cancelled effect is gone: {effects:?}");
    };
    assert_eq!(endless["timing"]["iterations"], "infinite");
    assert_eq!(endless["startMs"], 0);
    // The end of the effect, 400 ms after its start, comes at 400 ms.
    assert_eq!(finished["startMs"], 0);
    let tree = result["tree"].to_string();
    let names = [endless, finished].map(|effect| effect["name"].as_str().expect("a name"));
    for name in names {
        assert!(
            tree.contains(&format!("\"scriptEffects\":[\"{name}\"]")),
            "{tree}"
        );
    }
    assert_eq!(result["settle"]["pendingTimers"], 0);
}

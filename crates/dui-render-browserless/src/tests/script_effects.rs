//! Script animations on the virtual clock.

use super::*;

mod frames;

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

/// Read the built worker's actual CSSOM values, including the live
/// declaration object, rather than invoking the numeric helper in isolation.
fn computed_opacity(script: &str, expected: &str) {
    let output = run_timer_fixture(&format!(
        r#"
const el = document.body;
el.style.opacity = '0.2';
const values = [];
const read = () => getComputedStyle(el).opacity;
const finish = () => el.dataset.observed = values.join(',');
{script}
"#,
    ));
    assert_eq!(output["errors"], serde_json::json!([]), "{output}");
    let html = output["html"].as_str().expect("document");
    assert!(
        html.contains(&format!(r#"data-observed="{expected}""#)),
        "{html}"
    );
}

#[test]
fn live_opacity_advances_without_writing_to_inline_style() {
    computed_opacity(
        r#"
el.style.opacity = '0.8';
const saved = getComputedStyle(el);
const anim = el.animate([{opacity:0},{opacity:'60%',offset:0.25},{opacity:1}],{duration:400,delay:100,fill:'forwards'});
values.push(saved.opacity);
setTimeout(() => {
  values.push(saved.opacity, getComputedStyle(el).getPropertyValue('opacity'), el.style.opacity);
  setTimeout(() => {
    values.push(saved.opacity);
    anim.finish();
    values.push(saved.opacity);
    anim.cancel();
    values.push(read());
    finish();
  }, 150);
}, 200);
"#,
        "0.8,0.6,0.6,0.8,0.8,1,0.8",
    );
}

#[test]
fn active_replacements_follow_composite_order_in_both_delay_orders() {
    computed_opacity(
        r#"
const ramp = {opacity:[0,1]}, fixed = {opacity:[0.7,0.7]};
for (const delayedFirst of [true,false]) {
  const a = delayedFirst ? el.animate(ramp,{duration:100,delay:10}) : el.animate(fixed,100);
  const b = delayedFirst ? el.animate(fixed,100) : el.animate(ramp,{duration:100,delay:10});
  values.push(read());
  a.cancel();
  b.cancel();
}
const a = el.animate(ramp,100);
const b = el.animate(fixed,100);
setTimeout(() => {
  values.push(read());
  b.cancel();
  values.push(read());
  const other = el.animate({transform:['translateX(0)','translateX(10px)']},100);
  values.push(read());
  other.cancel();
  el.style.setProperty('opacity','0.1','important');
  values.push(read());
  el.style.opacity = '0.2';
  a.cancel();
  values.push(read());
  finish();
},35);
"#,
        "0.7,0.7,0.7,0.35,0.35,0.1,0.2",
    );
}

#[test]
fn alternate_progress_and_unsupported_effects_preserve_priority() {
    computed_opacity(
        r#"
const ramp = {opacity:[0,1]};
for (const options of [{composite:'add'}, {easing:'ease'}]) {
  const unsupported = el.animate(ramp, {duration:200,...options});
  values.push(read());
  unsupported.cancel();
}
const anim = el.animate(ramp,{duration:100,iterations:2,direction:'alternate',fill:'both'});
setTimeout(() => {
  values.push(read());
  el.style.setProperty('opacity','0.2','important');
  values.push(read());
  el.style.removeProperty('opacity');
  anim.finish();
  values.push(read());
  finish();
},125);
"#,
        "0.2,0.2,0.75,0.2,0",
    );
}

#[test]
fn decimal_finish_and_exact_offsets_use_the_chromium_serialization_profile() {
    computed_opacity(
        r#"
const fraction = el.animate({opacity:[0,1]},{duration:0.1,iterations:3,fill:'forwards'});
fraction.finish();
values.push(read());
fraction.cancel();
const tie = el.animate({opacity:[1/512,1/512]},100);
values.push(read());
tie.cancel();
const tiny = el.animate({opacity:[1,1e-18,0]},100);
setTimeout(() => {values.push(read());finish();},50);
"#,
        "1,0.00195312,1e-18",
    );
}

#[test]
fn only_a_matching_important_style_can_cover_a_sample() {
    computed_opacity(
        r#"
const sheet = document.head.appendChild(document.createElement('style'));
sheet.textContent = '.priority {opacity: 0.8 !important}';
el.style.removeProperty('opacity');
el.animate({opacity:[0.5,0.5]},200);
values.push(read());
el.className = 'priority';
values.push(read());
el.className = '';
values.push(read());
finish();
"#,
        "0.5,0.8,0.5",
    );
}

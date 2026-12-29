//! Exercise the scheduler through promises and real signal objects in the worker.
use super::*;

#[test]
fn changing_a_source_notifies_its_dependents_before_the_pending_task() {
    let output = run_timer_fixture(&order_recorder(
        r#"const c = new TaskController({priority:'background'});
const child = TaskSignal.any([], {priority:c.signal});
const nested = TaskSignal.any([], {priority:child});
c.signal.onprioritychange = e => {
  mark('source:' + e.previousPriority);
  try { c.setPriority('user-visible'); } catch (error) { mark(error.name); }
};
child.onprioritychange = () => mark('child:' + child.priority);
nested.onprioritychange = () => mark('nested:' + nested.priority);
setTimeout(() => mark('timer'), 0);
scheduler.postTask(() => mark('promoted'), {signal:nested});
c.setPriority('user-blocking');
c.setPriority('user-blocking');"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "source:background;NotAllowedError;nested:user-blocking;child:user-blocking;promoted;timer;",
        "{output}"
    );
}

#[test]
fn delayed_work_can_be_aborted_before_and_after_its_timer_fires() {
    let output = run_timer_fixture(&order_recorder(
        r#"const before = new TaskController();
before.abort('before');
const during = new TaskController();
const after = new TaskController();
for (const c of [before, during, after]) {
  scheduler.postTask(() => mark('unexpected'), {signal:c.signal, delay:8, priority:'background'})
      .catch(reason => mark(reason));
}
setTimeout(() => during.abort('during'), 1);
setTimeout(() => after.abort('after'), 8);
setTimeout(() => mark('finished'), 9);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "before;during;after;finished;",
        "{output}"
    );
}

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
  () => scheduler.postTask(bad, {delay:0.5}),
  () => scheduler.postTask(bad, {delay:Number.MAX_SAFE_INTEGER+1}),
  () => scheduler.postTask(bad, {priority:'high'}),
  () => scheduler.postTask(bad, {signal:{}}),
]) {
  try { attempt(); } catch (error) { mark(error.name); }
}
const keep = requestIdleCallback(d => mark(String(d.timeRemaining())), {timeout:11});
cancelIdleCallback(keep + 4294967296);
setTimeout(() => mark('done'), 50);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "TypeError;TypeError;TypeError;TypeError;TypeError;TypeError;11;done;",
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

#[test]
fn changing_priority_during_option_reads_cannot_enqueue_an_invalid_task() {
    let output = run_timer_fixture(&order_recorder(
        r#"let reads = 0;
const options = {
  get priority() {
    mark('read' + ++reads);
    return reads === 1 ? 'user-blocking' : undefined;
  }
};
try { scheduler.postTask(() => mark('unexpected'), options); }
catch (error) { mark(error.name + ':' + error.message); }
scheduler.postTask(() => mark('valid'), {get priority(){mark('absent');}});
setTimeout(() => mark('timer'), 0);"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "read1;read2;TypeError:Invalid priority: undefined;absent;valid;timer;",
        "{output}"
    );
}

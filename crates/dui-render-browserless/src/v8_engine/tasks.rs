//! The host's one event loop. Timers and immediates of the worker run on real time; the page's
//! own clock is virtual and lives in the worker. After every task the microtasks run, then the
//! rejections that no code handled are reported. The loop ends when no task keeps it alive.

use super::bind::{set_function, string, text, whole};
use super::state::{Host, Timer, host};
use std::{
    io::Write as _,
    time::{Duration, Instant},
};

/// `setTaskRunner(run)`: `run(kind, id)` runs the callback of a due timer or immediate.
fn set_task_runner<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let runner = v8::Local::<v8::Function>::try_from(args.get(0))
        .ok()
        .map(|function| v8::Global::new(scope, function));
    if let Some(host) = host(scope) {
        host.task_runner = runner;
    }
}

/// `setErrorHandlers(uncaught, unhandled)`: where an uncaught exception and an unhandled
/// rejection go, as Node's `process` events.
fn set_error_handlers<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let handler = |scope: &mut v8::PinScope<'s, '_>, index: i32| {
        v8::Local::<v8::Function>::try_from(args.get(index))
            .ok()
            .map(|function| v8::Global::new(scope, function))
    };
    let uncaught = handler(scope, 0);
    let unhandled = handler(scope, 1);
    if let Some(host) = host(scope) {
        host.uncaught = uncaught;
        host.unhandled = unhandled;
    }
}

/// `schedule(delay)`: a new timer id, due after `delay` milliseconds of real time.
fn schedule<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let delay = super::bind::number(args.get(0))
        .filter(|delay| delay.is_finite() && *delay >= 1.0)
        .unwrap_or(1.0);
    let Some(host) = host(scope) else { return };
    host.next_timer += 1;
    let id = host.next_timer;
    let key = (
        Instant::now() + Duration::from_secs_f64(delay.min(2.0e9) / 1000.0),
        id,
    );
    host.timers.insert(key, Timer { keeps_alive: true });
    host.timer_deadlines.insert(id, key);
    rv.set(v8::Number::new(scope, id as f64).into());
}

fn cancel<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let Some(id) = whole(args.get(0)) else { return };
    let Some(host) = host(scope) else { return };
    if let Some(key) = host.timer_deadlines.remove(&id) {
        host.timers.remove(&key);
    }
    host.immediates.retain(|queued| *queued != id);
}

/// `keepAlive(id, keeps)`: Node's `ref()` and `unref()`.
fn keep_alive<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let keeps = args.get(1).boolean_value(scope);
    let Some(id) = whole(args.get(0)) else { return };
    let Some(host) = host(scope) else { return };
    if let Some(key) = host.timer_deadlines.get(&id).copied()
        && let Some(timer) = host.timers.get_mut(&key)
    {
        timer.keeps_alive = keeps;
    }
}

/// `immediate()`: a new id that runs in the next turn of the loop.
fn immediate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let Some(host) = host(scope) else { return };
    host.next_timer += 1;
    let id = host.next_timer;
    host.immediates.push_back(id);
    rv.set(v8::Number::new(scope, id as f64).into());
}

/// `monotonicNow()`: milliseconds since the host started, for `performance.now()`.
fn monotonic_now<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let elapsed = host(scope)
        .and_then(|host| host.started)
        .map_or(0.0, |started| started.elapsed().as_secs_f64() * 1000.0);
    rv.set(v8::Number::new(scope, elapsed).into());
}

/// `exit(code)`: ends the process after the running code unwinds, as `process.exit`.
fn exit<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let code = whole(args.get(0)).map_or(0, |code| code.min(255) as i32);
    if let Some(host) = host(scope) {
        host.exit_code = Some(code);
    }
    scope.terminate_execution();
}

pub(super) extern "C" fn promise_rejected(message: v8::PromiseRejectMessage) {
    v8::callback_scope!(unsafe scope, &message);
    let promise = message.get_promise();
    match message.get_event() {
        v8::PromiseRejectEvent::PromiseRejectWithNoHandler => {
            let value = message
                .get_value()
                .unwrap_or_else(|| v8::undefined(scope).into());
            let entry = (
                v8::Global::new(scope, promise),
                v8::Global::new(scope, value),
            );
            if let Some(host) = host(scope) {
                host.rejections.push(entry);
            }
        }
        v8::PromiseRejectEvent::PromiseHandlerAddedAfterReject => {
            let known: Vec<v8::Global<v8::Promise>> = host(scope)
                .map(|host| {
                    host.rejections
                        .iter()
                        .map(|(promise, _)| promise.clone())
                        .collect()
                })
                .unwrap_or_default();
            let index = known
                .into_iter()
                .position(|global| v8::Local::new(scope, global) == promise);
            if let (Some(index), Some(host)) = (index, host(scope)) {
                host.rejections.remove(index);
            }
        }
        v8::PromiseRejectEvent::PromiseRejectAfterResolved
        | v8::PromiseRejectEvent::PromiseResolveAfterResolved => {}
    }
}

/// Writes an error with its stack to standard error.
pub(super) fn write_error(scope: &mut v8::PinScope<'_, '_>, error: v8::Local<'_, v8::Value>) {
    let stack = v8::Local::<v8::Object>::try_from(error)
        .ok()
        .and_then(|object| {
            let key = string(scope, "stack");
            object.get(scope, key.into())
        })
        .filter(|stack| stack.is_string())
        .unwrap_or(error);
    let stack = text(scope, stack);
    let _ = writeln!(std::io::stderr(), "{stack}");
}

/// Writes an error the way Node does when nothing handles it, and asks the process to end with 1.
fn fail(scope: &mut v8::PinScope<'_, '_>, error: v8::Local<'_, v8::Value>) {
    write_error(scope, error);
    if let Some(host) = host(scope) {
        host.exit_code.get_or_insert(1);
    }
    scope.terminate_execution();
}

/// An exception that escaped a task: to the worker's handler, else the process fails.
pub(super) fn report_uncaught(scope: &mut v8::PinScope<'_, '_>, error: v8::Local<'_, v8::Value>) {
    let handler = host(scope).and_then(|host| host.uncaught.clone());
    let Some(handler) = handler else {
        return fail(scope, error);
    };
    let handler = v8::Local::new(scope, handler);
    let receiver = v8::undefined(scope).into();
    v8::tc_scope!(let tc, scope);
    if handler.call(tc, receiver, &[error]).is_none()
        && let Some(thrown) = tc.exception()
    {
        fail(tc, thrown);
    }
}

/// Runs the microtasks, then reports the rejections that are still unhandled after them.
pub(super) fn after_task(scope: &mut v8::PinScope<'_, '_>) {
    scope.perform_microtask_checkpoint();
    loop {
        let rejections = host(scope)
            .map(|host| std::mem::take(&mut host.rejections))
            .unwrap_or_default();
        if rejections.is_empty() || terminating(scope) {
            return;
        }
        let handler = host(scope).and_then(|host| host.unhandled.clone());
        for (promise, reason) in rejections {
            let promise = v8::Local::new(scope, promise);
            let reason = v8::Local::new(scope, reason);
            let Some(handler) = &handler else {
                return fail(scope, reason);
            };
            let handler = v8::Local::new(scope, handler.clone());
            let receiver = v8::undefined(scope).into();
            v8::tc_scope!(let tc, scope);
            if handler
                .call(tc, receiver, &[reason, promise.into()])
                .is_none()
                && let Some(thrown) = tc.exception()
            {
                report_uncaught(tc, thrown);
            }
        }
        scope.perform_microtask_checkpoint();
    }
}

fn terminating(scope: &mut v8::PinScope<'_, '_>) -> bool {
    scope.is_execution_terminating() || host(scope).is_some_and(|host| host.exit_code.is_some())
}

/// Runs one task: the runner with `kind` and `id`, then the microtasks.
fn run_task(scope: &mut v8::PinScope<'_, '_>, kind: &str, id: u64) {
    let Some(runner) = host(scope).and_then(|host| host.task_runner.clone()) else {
        return;
    };
    let runner = v8::Local::new(scope, runner);
    let receiver = v8::undefined(scope).into();
    let kind = string(scope, kind).into();
    let id = v8::Number::new(scope, id as f64).into();
    {
        v8::tc_scope!(let tc, scope);
        if runner.call(tc, receiver, &[kind, id]).is_none()
            && !tc.is_execution_terminating()
            && let Some(thrown) = tc.exception()
        {
            report_uncaught(tc, thrown);
        }
    }
    if !terminating(scope) {
        after_task(scope);
    }
}

/// What the loop does next.
enum Next {
    Immediates(Vec<u64>),
    Timer(u64),
    Wait(Duration),
    Done,
}

fn next(host: &mut Host) -> Next {
    if !host.immediates.is_empty() {
        return Next::Immediates(host.immediates.drain(..).collect());
    }
    let now = Instant::now();
    let Some((&key, _)) = host.timers.first_key_value() else {
        return Next::Done;
    };
    if key.0 <= now {
        host.timers.remove(&key);
        host.timer_deadlines.remove(&key.1);
        return Next::Timer(key.1);
    }
    if !host.timers.values().any(|timer| timer.keeps_alive) {
        return Next::Done;
    }
    Next::Wait(key.0 - now)
}

/// Runs tasks until none keeps the process alive, or it is asked to end.
pub(super) fn run_loop(scope: &mut v8::PinScope<'_, '_>) {
    while !terminating(scope) {
        let Some(host) = host(scope) else { return };
        match next(host) {
            Next::Immediates(ids) => {
                for id in ids {
                    run_task(scope, "immediate", id);
                    if terminating(scope) {
                        return;
                    }
                }
            }
            Next::Timer(id) => run_task(scope, "timer", id),
            Next::Wait(duration) => std::thread::sleep(duration),
            Next::Done => return,
        }
    }
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "setTaskRunner", set_task_runner);
    set_function(scope, object, "setErrorHandlers", set_error_handlers);
    set_function(scope, object, "schedule", schedule);
    set_function(scope, object, "cancel", cancel);
    set_function(scope, object, "keepAlive", keep_alive);
    set_function(scope, object, "immediate", immediate);
    set_function(scope, object, "monotonicNow", monotonic_now);
    set_function(scope, object, "exit", exit);
}

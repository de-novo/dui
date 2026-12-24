//! The heap cap and the figures of memory and time the worker reports. A heap that reaches its
//! cap stops the running code and ends this process with Node's own message; dui's process,
//! which waits for this one, goes on.

use super::bind::{set_function, set_value, text};
use std::{
    io::Write as _,
    sync::atomic::{AtomicBool, Ordering},
};

/// Whether the heap reached its cap; the process then ends with Node's exit code for it.
pub(super) static HEAP_LIMIT_REACHED: AtomicBool = AtomicBool::new(false);

/// The exit code and message of Node when its heap is out of memory.
pub(super) const HEAP_LIMIT_EXIT: u8 = 134;

/// V8 is about to run out of heap: stop the running code, and give V8 a little more room so that
/// the stack can unwind instead of aborting.
pub(super) unsafe extern "C" fn near_heap_limit(
    data: *mut std::ffi::c_void,
    current: usize,
    _initial: usize,
) -> usize {
    if !HEAP_LIMIT_REACHED.swap(true, Ordering::SeqCst) {
        let _ = writeln!(
            std::io::stderr(),
            "FATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory"
        );
        // SAFETY: `data` is the isolate's thread-safe handle, made before the callback was added
        // and kept alive for the whole run.
        if let Some(handle) = unsafe { data.cast::<v8::IsolateHandle>().as_ref() } {
            handle.terminate_execution();
        }
    }
    current + current / 4
}

fn heap_statistics<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let statistics = scope.get_heap_statistics();
    let object = v8::Object::new(scope);
    let fields = [
        ("total_heap_size", statistics.total_heap_size()),
        (
            "total_heap_size_executable",
            statistics.total_heap_size_executable(),
        ),
        ("total_physical_size", statistics.total_physical_size()),
        ("total_available_size", statistics.total_available_size()),
        ("used_heap_size", statistics.used_heap_size()),
        ("heap_size_limit", statistics.heap_size_limit()),
        ("malloced_memory", statistics.malloced_memory()),
        ("peak_malloced_memory", statistics.peak_malloced_memory()),
        (
            "number_of_native_contexts",
            statistics.number_of_native_contexts(),
        ),
        (
            "number_of_detached_contexts",
            statistics.number_of_detached_contexts(),
        ),
        (
            "total_global_handles_size",
            statistics.total_global_handles_size(),
        ),
        (
            "used_global_handles_size",
            statistics.used_global_handles_size(),
        ),
        ("external_memory", statistics.external_memory()),
    ];
    for (name, value) in fields {
        let value = v8::Number::new(scope, value as f64);
        set_value(scope, object, name, value.into());
    }
    rv.set(object.into());
}

/// The resource usage of this process: `[userMicros, systemMicros, maxRssBytes]`.
#[cfg(unix)]
fn usage() -> [f64; 3] {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: getrusage writes a whole `rusage` into the pointer it gets.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 {
            return [0.0; 3];
        }
        usage.assume_init()
    };
    let micros = |time: libc::timeval| time.tv_sec as f64 * 1e6 + time.tv_usec as f64;
    // macOS counts the peak in bytes, Linux in kibibytes.
    let rss_unit = if cfg!(target_os = "macos") {
        1.0
    } else {
        1024.0
    };
    [
        micros(usage.ru_utime),
        micros(usage.ru_stime),
        usage.ru_maxrss as f64 * rss_unit,
    ]
}

#[cfg(not(unix))]
fn usage() -> [f64; 3] {
    [0.0; 3]
}

fn resource_usage<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue<'s>,
) {
    let values = usage().map(|value| v8::Number::new(scope, value).into());
    rv.set(v8::Array::new_with_elements(scope, &values).into());
}

/// `setFlags(text)`: V8's command line flags, as `node:v8`'s `setFlagsFromString`.
fn set_flags<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _: v8::ReturnValue<'s>,
) {
    let flags = text(scope, args.get(0));
    v8::V8::set_flags_from_string(&flags);
}

pub(super) fn install(scope: &mut v8::PinScope<'_, '_>, object: v8::Local<'_, v8::Object>) {
    set_function(scope, object, "heapStatistics", heap_statistics);
    set_function(scope, object, "resourceUsage", resource_usage);
    set_function(scope, object, "setFlags", set_flags);
}

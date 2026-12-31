//! Synchronous rules for the browserless worker. No WASI, host imports or
//! application pointers. Node writes primitive facts to this instance's
//! buffers before calling a rule. Never retain views across a Wasm call.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

#[path = "../application_stack.rs"]
mod application_stack;
pub mod blob_urls;
mod canvas;
mod cleanup;
mod clock;
mod controls;
pub mod dedicated;
mod delivery;
pub mod document;
pub mod effects;
mod email_input;
pub mod error;
mod event_stream;
pub mod exchange;
pub mod font;
pub mod form_data;
pub mod geometry;
mod http;
mod idle;
pub mod image;
mod import_maps;
mod instants;
pub mod intersection;
pub mod measurement;
mod media;
#[path = "../memory.rs"]
mod memory;
pub mod messages;
pub mod moments;
mod month;
mod multipart;
pub mod network;
pub mod observers;
mod opacity;
#[path = "effects/track.rs"]
pub mod opacity_track;
pub mod options;
pub mod page;
pub mod params;
pub mod popover;
pub mod posting;
mod protocol;
pub mod range_input;
pub mod range_state;
pub mod readback;
pub mod rectangles;
pub mod reflection;
mod renewal;
pub mod resize;
mod resource;
pub mod script;
pub mod scroll;
pub mod settling;
mod storage;
pub mod sweep;
pub mod tasks;
pub mod user_timing;
#[path = "../utf16.rs"]
pub mod utf16;

use std::cell::RefCell;

#[unsafe(no_mangle)]
pub extern "C" fn dui_request_member(index: usize) -> bool {
    utf16::read(|units| blob_urls::request::valid(index, units))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_blob(op: u32, owner: u32, id: u32, value: f64, length: usize) -> u32 {
    BLOBS.with_borrow_mut(|store| {
        TEXT.with_borrow_mut(|text| {
            VALUES.with_borrow_mut(|slots| store.step([op, owner, id], value, length, text, slots))
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_message(state: u32, kind: u32) -> u32 {
    messages::step(state, kind)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker(phase: u32, event: u32, created: u32) -> u32 {
    dedicated::step(phase, event, created)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_rejection(
    signal: u32,
    alive: bool,
    queued: bool,
    notified: bool,
) -> u32 {
    dedicated::rejection(signal, alive, queued, notified)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_diagnostic_units(kept: u32) -> u32 {
    dedicated::diagnostic_units(kept)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_location(length: usize) -> bool {
    let Some(frame) = TEXT.with_borrow(|text| dedicated::location(text.get(..length)?)) else {
        return false;
    };
    VALUES.with_borrow_mut(|values| values[..frame.len()].copy_from_slice(&frame));
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_listener(
    capturing: bool,
    capture: bool,
    registered: bool,
    once: bool,
    passive: bool,
) -> u32 {
    dedicated::listener(capturing, capture, registered, once, passive)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_classify(field: u32, length: usize) -> u32 {
    TEXT.with_borrow(|text| dedicated::classify(field, text.get(..length)))
}

const HEADER: usize = 9;
const FRAME: usize = 4;
const NUMBERS: usize = HEADER + FRAME * opacity::MAX_FRAMES;
const BYTES: usize = 4096;
thread_local! {
    static BLOBS: RefCell<blob_urls::Store> = RefCell::new(blob_urls::Store::default());
    static VALUES: RefCell<[f64; NUMBERS]> = const { RefCell::new([0.; NUMBERS]) };
    static TEXT: RefCell<[u8; BYTES]> = const { RefCell::new([0; BYTES]) };
}

// The exported addresses point into fixed storage local to this thread. Only
// the trusted host binding has access to the module and its linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn dui_numbers() -> *mut f64 {
    VALUES.with_borrow_mut(|values| values.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_capacity() -> usize {
    NUMBERS
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_bytes() -> *mut u8 {
    TEXT.with_borrow_mut(|bytes| bytes.as_mut_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_text_capacity() -> usize {
    BYTES
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_parse(length: usize) -> f64 {
    TEXT.with_borrow(|bytes| {
        bytes
            .get(..length)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(opacity::parse)
            .unwrap_or(f64::NAN)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas(length: usize, count: usize, tags: u32) -> bool {
    TEXT.with_borrow(|bytes| {
        let Some(name) = bytes
            .get(..length)
            .and_then(|b| std::str::from_utf8(b).ok())
        else {
            return false;
        };
        // Five entries represent any arity greater than four.
        let mut args = [0u8; 5];
        args[..4].copy_from_slice(&tags.to_le_bytes());
        canvas::ignored(name, &args[..count.min(5)])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_media_range(length: usize, index: f64, end: bool) -> f64 {
    VALUES.with_borrow(|values| {
        values
            .get(..length)
            .and_then(|snapshot| media::endpoint(snapshot, index, end))
            .unwrap_or(f64::NAN)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_rest(count: usize, settled: f64, horizon: f64) -> f64 {
    VALUES.with_borrow(|numbers| {
        numbers
            .get(..count)
            .and_then(|changes| clock::rest(changes, settled, horizon))
            .unwrap_or(f64::NAN)
    })
}

// The input is a timing record followed by [offset, opacity, easing,
// composite] tuples. Negative infinity means no opacity declaration.
// Return -1 for no effect at this time and NaN for an unverified track.
fn sample(data: &[f64], time: f64) -> f64 {
    let Some((header, rest)) = data.split_at_checked(HEADER) else {
        return f64::NAN;
    };
    let (frames, extra) = rest.as_chunks::<FRAME>();
    if !extra.is_empty() || frames.len() > opacity::MAX_FRAMES {
        return f64::NAN;
    }
    if frames.iter().all(|frame| frame[1] == f64::NEG_INFINITY) {
        return -1.;
    }
    // Zero tags represent linear easing and replacement. Per-frame 'auto'
    // inherits replacement. A nonzero iterationStart requires further work.
    if header[6..] != [0., 0., 0.] {
        return f64::NAN;
    }
    let mut points = [[0.; 2]; opacity::MAX_FRAMES];
    for (point, &[offset, value, easing, composite]) in points.iter_mut().zip(frames) {
        if easing != 0. || !matches!(composite, 0. | 1.) {
            return f64::NAN;
        }
        *point = [offset, value];
    }
    let mut spec = [0.; 6];
    spec.copy_from_slice(&header[..6]);
    let points = &points[..frames.len()];
    if !opacity::valid(points, spec) || !time.is_finite() {
        return f64::NAN;
    }
    opacity::sample(points, spec, time).unwrap_or(-1.)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_opacity(length: usize, time: f64, previous: f64) -> f64 {
    VALUES.with_borrow(|numbers| {
        let Some(data) = numbers.get(..length) else {
            return f64::NAN;
        };
        // Later active replacements cover earlier effects. A future or
        // unrelated effect must not hide an earlier active one.
        let sample = sample(data, time);
        if sample == -1. { previous } else { sample }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_params(state: u32, fact: u32, length: u32) -> u32 {
    params::step(state, fact, length)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_mutation(length: usize, shadow: bool) -> bool {
    TEXT.with_borrow(|bytes| {
        bytes
            .get(..length)
            .is_some_and(|name| document::mutations::observe(name, shadow))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_counts(detached: u32) {
    let counts = document::mutations::values(detached);
    VALUES.with_borrow_mut(|values| values[..counts.len()].copy_from_slice(&counts));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_content(kind: u32, length: usize, has_text: bool) -> u32 {
    TEXT.with_borrow(|bytes| document::content(kind, bytes.get(..length), has_text))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_api_use(length: usize) -> bool {
    TEXT.with_borrow(|bytes| document::api_use::decide(bytes.get(..length)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_reflect(operation: u32, kind: u32, number: f64, length: usize) -> u32 {
    TEXT.with_borrow(|bytes| reflection::step(operation, kind, number, bytes.get(..length)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_mounted_flags(hidden: u32, inert: bool, aria_length: usize) -> u32 {
    TEXT.with_borrow(|bytes| reflection::mounted_flags(hidden, inert, bytes.get(..aria_length)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_bindings_keep_options_and_dom_records_distinct() {
        let codes: std::collections::BTreeMap<_, _> = messages::CODES.iter().copied().collect();
        assert_eq!(codes.len(), messages::CODES.len());
        let action = |state: &str, value: &str| dui_message(codes[state], codes[value]);
        assert_eq!(action("POST", "OBJECT"), codes["METHOD"]);
        assert_eq!(action("CLONE", "OBJECT"), codes["MEMBER"]);
        assert_eq!(action("VALIDATE", "DUPLICATE"), codes["DATA_ERROR"]);
        assert_eq!(action("SERIALIZE", "PLATFORM"), codes["DATA_ERROR"]);
        assert_eq!(action("SERIALIZE", "FILE"), codes["NAMED_BYTES"]);
    }

    #[test]
    fn generated_worker_codes_drive_the_exported_parameter_rule() {
        let codes: std::collections::BTreeMap<_, _> = params::CODES.iter().copied().collect();
        assert_eq!(codes.len(), params::CODES.len());
        let first = dui_params(codes["INPUT"], codes["OBJECT"], 0);
        assert_eq!(first, codes["METHOD"]);
        assert_eq!(dui_params(first, codes["ABSENT"], 0), codes["RECORD_KEYS"]);
        let entry = codes["INNER"] | codes["FINISH_ENTRY"];
        let next = dui_params(entry, codes["ABSENT"], 1);
        assert_eq!(next & codes["ACTION"], codes["NEXT"]);
        assert_eq!(next & codes["MALFORMED"], codes["MALFORMED"]);
    }

    #[test]
    fn generated_worker_codes_control_start_and_cancellation() {
        let codes: std::collections::BTreeMap<_, _> = dedicated::CODES.iter().copied().collect();
        assert_eq!(codes.len(), dedicated::CODES.len());
        let starting = dui_worker(codes["NEW"], codes["START"], 0);
        assert_eq!(starting & !codes["PHASE"], codes["FETCH"]);
        let stop = dui_worker(starting & codes["PHASE"], codes["TERMINATE"], 1);
        assert_eq!(stop & !codes["PHASE"], codes["DISCARD"]);
        let after = dui_worker(stop & codes["PHASE"], codes["ENTER"], 1);
        assert_eq!(after, codes["TERMINATED"]);
    }

    #[test]
    fn exported_reflection_uses_the_declared_length_and_generated_codes() {
        let codes: std::collections::BTreeMap<_, _> = reflection::CODES.iter().copied().collect();
        assert_eq!(codes.len(), reflection::CODES.len());
        let key = reflection::KEYWORD.as_bytes();
        TEXT.with_borrow_mut(|bytes| bytes[..key.len()].copy_from_slice(key));
        let write = |op, length| dui_reflect(op, codes["TEXT"], 0., length);
        assert_eq!(write(codes["READ_HIDDEN"], key.len()), codes["UNTIL_FOUND"]);
        assert_eq!(
            write(codes["WRITE_HIDDEN"], key.len() - 1),
            codes["PRESENT"]
        );
        assert_eq!(write(codes["WRITE_HIDDEN"], BYTES + 1), codes["PRESENT"]);
        assert_eq!(write(codes["WRITE_BOOLEAN"], 0), codes["ABSENT"]);
        assert_eq!(write(codes["READ_BOOLEAN"], 0), codes["PRESENT"]);
    }

    #[test]
    fn unknown_easing_never_supplies_a_sample() {
        let mut track = [
            100., 0., 1., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 1., 1., 0., 1.,
        ];
        assert_eq!(sample(&track, 50.), 0.5);
        assert_eq!(sample(&track, -1.), -1.);
        for index in [6, 7, 8, 11, 15] {
            track[index] = 1.;
            assert!(sample(&track, 50.).is_nan());
            track[index] = 0.;
        }
        assert!(sample(&track[..16], 50.).is_nan());
        assert!(sample(&track[..8], 50.).is_nan());
        track[10] = f64::NEG_INFINITY;
        assert!(sample(&track, 50.).is_nan());
        track[14] = f64::NEG_INFINITY;
        assert_eq!(sample(&track, 50.), -1.);
    }
}

//! The outside and inside ports of a dedicated worker become usable at
//! different times. Keep the policy here. Only the VM can hold the live
//! messages and callbacks that belong to those ports.
//! https://html.spec.whatwg.org/multipage/workers.html#run-a-worker

use super::protocol::protocol;

protocol! {
    NEW = 0, FETCHING = 1, EVALUATING = 2, READY = 3, CLOSED = 4,
    TERMINATED = 5, FAILED = 6, UNSUPPLIED = 7, PHASE = 7,

    START = 0, ENTER = 1, STARTED = 2, FROM_PAGE = 3, FROM_WORKER = 4,
    DELIVER_IN = 5, DELIVER_OUT = 6, CLOSE = 7, TERMINATE = 8,
    LOAD_FAILED = 9, ERROR = 10, UNAVAILABLE = 11, TIMER = 12,

    NOOP = 0, FETCH = 8, RUN = 16, BUFFER = 24, ENABLE = 32, ENQUEUE = 40,
    DISPATCH = 48, DISCARD = 56, REPORT_ERROR = 64, FAIL = 72, BLOCK = 80,
    INVALID = 88,

    CREDENTIALS = 0, TYPE = 1, SCHEME = 2, SPECIFIER = 3, SCRIPT_MIME = 4,
    REJECT = 0, ACCEPT = 1, CLASSIC = 2, MODULE = 3, SECURE = 4,
}

// Web IDL enum values are case sensitive. Unlike an attribute keyword,
// these are neither trimmed nor folded, even for a classic worker whose
// credentials option will be ignored after conversion.
pub fn classify(field: u32, text: Option<&[u8]>) -> u32 {
    let Some(bytes) = text else {
        return REJECT;
    };
    match (field, bytes) {
        (CREDENTIALS, b"omit" | b"same-origin" | b"include") => ACCEPT,
        (TYPE, b"module") => MODULE,
        (TYPE, b"classic") => CLASSIC,
        (SCHEME, b"https:") => SECURE,
        (SCHEME, b"http:") => ACCEPT,
        (SPECIFIER, spec) if url_like(spec) => ACCEPT,
        (SCRIPT_MIME, value) if javascript(value) => ACCEPT,
        _ => REJECT,
    }
}

fn url_like(request: &[u8]) -> bool {
    if request.starts_with(b"/") || request.starts_with(b"./") || request.starts_with(b"../") {
        return true;
    }
    let Some(colon) = request.iter().position(|&byte| byte == b':') else {
        return false;
    };
    colon > 0
        && request[0].is_ascii_alphabetic()
        && request[1..colon]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
}

// https://mimesniff.spec.whatwg.org/#javascript-mime-type
fn javascript(input: &[u8]) -> bool {
    const TYPES: &[&[u8]] = &[
        b"application/ecmascript",
        b"application/javascript",
        b"application/x-ecmascript",
        b"application/x-javascript",
        b"text/ecmascript",
        b"text/javascript",
        b"text/javascript1.0",
        b"text/javascript1.1",
        b"text/javascript1.2",
        b"text/javascript1.3",
        b"text/javascript1.4",
        b"text/javascript1.5",
        b"text/jscript",
        b"text/livescript",
        b"text/x-ecmascript",
        b"text/x-javascript",
    ];
    let Some(essence) = input.split(|&b| b == b';').next() else {
        return false;
    };
    TYPES
        .iter()
        .any(|expected| expected.eq_ignore_ascii_case(essence.trim_ascii()))
}

// The VM, script bytes, timer queue and callback budget belong to the same
// bounded job. Limit additional globals even before any script has started.
const MAX_WORKERS_PER_JOB: u32 = 32;

pub const STATUS: [&str; 8] = [
    "new",
    "fetching",
    "evaluating",
    "ready",
    "closed",
    "terminated",
    "failed",
    "unsupplied",
];

pub fn step(phase: u32, event: u32, created: u32) -> u32 {
    match (phase, event) {
        (NEW, START) if created < MAX_WORKERS_PER_JOB => FETCHING | FETCH,
        (NEW, START) | (FETCHING | EVALUATING | READY, UNAVAILABLE) => UNSUPPLIED | BLOCK,
        (FETCHING, ENTER) => EVALUATING | RUN,
        (EVALUATING, STARTED) => READY | ENABLE,
        (FETCHING | EVALUATING, FROM_PAGE) => phase | BUFFER,
        (READY, FROM_PAGE) | (EVALUATING | READY | CLOSED, FROM_WORKER) => phase | ENQUEUE,
        (READY, DELIVER_IN)
        | (EVALUATING | READY | CLOSED | FAILED, DELIVER_OUT)
        | (EVALUATING | READY, TIMER) => phase | DISPATCH,
        (EVALUATING | READY, CLOSE) => CLOSED | DISCARD,
        (FETCHING | EVALUATING | READY | CLOSED | FAILED | UNSUPPLIED, TERMINATE) => {
            TERMINATED | DISCARD
        }
        (FETCHING | EVALUATING, LOAD_FAILED) => FAILED | FAIL,
        (READY | EVALUATING | CLOSED, ERROR) => phase | REPORT_ERROR,
        // close() discards incoming tasks. An outgoing task sent to the
        // page before the current script returns can still be delivered.
        // terminate() also cancels the connection to that page.
        (TERMINATED | CLOSED | FAILED | UNSUPPLIED, ENTER..=TIMER) => phase | NOOP,
        _ => INVALID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_declared_options_and_url_like_imports_are_accepted() {
        for input in ["omit", "include", "same-origin"] {
            assert_eq!(classify(CREDENTIALS, Some(input.as_bytes())), ACCEPT);
        }
        for (input, kind) in [("classic", CLASSIC), ("module", MODULE)] {
            assert_eq!(classify(TYPE, Some(input.as_bytes())), kind);
        }
        for input in ["", "Classic", " classic", "module ", "null", "omit\0"] {
            for field in [TYPE, CREDENTIALS] {
                assert_eq!(classify(field, Some(input.as_bytes())), REJECT);
            }
        }
        for input in [
            "/a",
            "//host/path",
            "./a",
            "../b",
            "https://example.invalid/",
            "app+v1.2-x:entry",
        ] {
            assert_eq!(classify(SPECIFIER, Some(input.as_bytes())), ACCEPT);
        }
        for input in ["", ".", "..", "package/file", "a/B:c", ":x", "0x:query"] {
            assert_eq!(classify(SPECIFIER, Some(input.as_bytes())), REJECT);
        }
        for field in [SPECIFIER, SCHEME, TYPE, CREDENTIALS, SCRIPT_MIME] {
            assert_eq!(classify(field, None), REJECT);
        }
        assert_eq!(classify(SCHEME, Some(b"https:")), SECURE);
        assert_eq!(classify(SCHEME, Some(b"http:")), ACCEPT);
        assert_eq!(classify(SCHEME, Some(b"file:")), REJECT);
    }

    #[test]
    fn worker_scripts_require_a_javascript_mime_essence() {
        for input in [
            "TEXT/JAVASCRIPT",
            "application/x-javascript; charset=utf-8",
            " text/javascript1.5 ",
        ] {
            assert_eq!(classify(SCRIPT_MIME, Some(input.as_bytes())), ACCEPT);
        }
        for input in [
            "",
            "text/plain",
            "application/json",
            "text/javascript1.6",
            "text/jscriptx",
        ] {
            assert_eq!(classify(SCRIPT_MIME, Some(input.as_bytes())), REJECT);
        }
    }

    #[test]
    fn buffer_until_the_implicit_port_opens() {
        assert_eq!(step(NEW, START, 0), FETCHING | FETCH);
        assert_eq!(step(FETCHING, ENTER, 0), EVALUATING | RUN);
        for phase in [FETCHING, EVALUATING] {
            assert_eq!(step(phase, FROM_PAGE, 0), phase | BUFFER);
            assert_eq!(step(phase, LOAD_FAILED, 0), FAILED | FAIL);
            assert_eq!(step(phase, UNAVAILABLE, 0), UNSUPPLIED | BLOCK);
        }
        assert_eq!(step(EVALUATING, STARTED, 0), READY | ENABLE);
        assert_eq!(step(READY, FROM_PAGE, 0), READY | ENQUEUE);
        assert_eq!(step(READY, DELIVER_IN, 0), READY | DISPATCH);
        assert_eq!(step(READY, ERROR, 0), READY | REPORT_ERROR);
        assert_eq!(step(EVALUATING, TIMER, 0), EVALUATING | DISPATCH);
    }

    #[test]
    fn close_and_terminate_leave_different_queues_live() {
        assert_eq!(step(EVALUATING, CLOSE, 0), CLOSED | DISCARD);
        assert_eq!(step(CLOSED, STARTED, 0), CLOSED);
        assert_eq!(step(CLOSED, FROM_WORKER, 0), CLOSED | ENQUEUE);
        assert_eq!(step(CLOSED, DELIVER_OUT, 0), CLOSED | DISPATCH);
        for phase in [CLOSED, FAILED, TERMINATED, UNSUPPLIED] {
            for event in [ENTER, STARTED, FROM_PAGE, DELIVER_IN, CLOSE, TIMER] {
                assert_eq!(step(phase, event, 0), phase);
            }
        }
        for phase in [FETCHING, EVALUATING, READY, CLOSED] {
            assert_eq!(step(phase, TERMINATE, 0), TERMINATED | DISCARD);
        }
        assert_eq!(step(TERMINATED, TERMINATE, 0), TERMINATED);
        assert_eq!(step(TERMINATED, DELIVER_OUT, 0), TERMINATED);
    }

    #[test]
    fn no_implicit_success_when_the_scope_cannot_start() {
        assert_eq!(STATUS[READY as usize], "ready");
        assert_eq!(STATUS.len(), PHASE as usize + 1);
        assert_eq!(step(NEW, START, MAX_WORKERS_PER_JOB - 1), FETCHING | FETCH);
        assert_eq!(step(NEW, START, MAX_WORKERS_PER_JOB), UNSUPPLIED | BLOCK);
        assert_eq!(step(NEW, START, u32::MAX), UNSUPPLIED | BLOCK);
        assert_eq!(step(NEW, DELIVER_OUT, 0), INVALID);
        assert_eq!(step(UNSUPPLIED, DELIVER_IN, 0), UNSUPPLIED);
        assert_eq!(step(READY, STARTED, 0), INVALID);
        assert_eq!(step(u32::MAX, TIMER, 0), INVALID);
        assert_eq!(step(TERMINATED, u32::MAX, 0), INVALID);
    }
}

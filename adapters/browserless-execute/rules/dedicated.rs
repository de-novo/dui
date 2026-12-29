//! The outside and inside ports of a dedicated worker become usable at
//! different times. Keep the policy here. Only the VM can hold the live
//! messages and callbacks that belong to those ports.
//! https://html.spec.whatwg.org/multipage/workers.html#run-a-worker

use super::protocol::protocol;

protocol! {
    NEW = 0, FETCHING = 1, EVALUATING = 2, READY = 3, CLOSED = 4,
    TERMINATED = 5, FAILED = 6, UNSUPPLIED = 7, LINKED = 8, PHASE = 15,

    START = 0, ENTER = 1, STARTED = 2, FROM_PAGE = 3, FROM_WORKER = 4,
    DELIVER_IN = 5, DELIVER_OUT = 6, CLOSE = 7, TERMINATE = 8,
    LOAD_FAILED = 9, ERROR = 10, UNAVAILABLE = 11, TIMER = 12,
    EVALUATE_MODULE = 13, MODULE_ERROR = 14,

    NOOP = 0, FETCH = 16, RUN = 32, BUFFER = 48, ENABLE = 64, ENQUEUE = 80,
    DISPATCH = 96, DISCARD = 112, REPORT_ERROR = 128, FAIL = 144, BLOCK = 160,
    INVALID = 176,

    CREDENTIALS = 0, TYPE = 1, SCHEME = 2, SPECIFIER = 3, SCRIPT_MIME = 4,
    REJECT = 0, ACCEPT = 1, CLASSIC = 2, MODULE = 3, SECURE = 4,
    TRUST = 5, IMPORT_TYPE = 6, CONTEXT = 7,

    SCRIPT_ORIGIN = 1, SCRIPT_FILE = 2, SCRIPT_TYPE = 3, SCRIPT_READ = 4,
    SCRIPT_UNSUPPLIED = 5, SCRIPT_MISSING = 6, SCRIPT_WRONG_TYPE = 7,

    REASON_ERROR = 1, REASON_OBJECT = 2, REASON_BIGINT = 3, REASON_OTHER = 4,
    WORDS_MESSAGE = 0, WORDS_UNHANDLED = 1, WORDS_BIGINT = 2, WORDS_TEXT = 3,
    BIGINT_BITS = 256,

    SKIP = 0, INVOKE = 1, REMOVE = 2, PASSIVE = 4,

    REJECTED = 0, NOTIFY = 1, HANDLED = 2,
}

// HTML, "Notify about rejected promises". Rejections from one
// checkpoint share a task.
// A handler can arrive before delivery, during an earlier listener's
// microtasks or after notification. Only the last case queues a second event.
pub fn rejection(signal: u32, alive: bool, queued: bool, notified: bool) -> u32 {
    if !alive {
        return DISCARD;
    }
    match signal {
        REJECTED if queued => BUFFER,
        REJECTED => ENQUEUE,
        NOTIFY if !notified => DISPATCH,
        HANDLED if notified => ENQUEUE,
        _ => DISCARD,
    }
}

/// The operations of the global object by name: whether each is inherited
/// from `WorkerGlobalScope`, and its number of required arguments.
/// https://html.spec.whatwg.org/multipage/workers.html#the-workerglobalscope-common-interface
pub const OPERATIONS: &[(&str, bool, u32)] = &[
    ("importScripts", true, 0),
    ("fetch", true, 1),
    ("structuredClone", true, 1),
    ("queueMicrotask", true, 1),
    ("reportError", true, 1),
    ("setTimeout", true, 1),
    ("setInterval", true, 1),
    ("clearTimeout", true, 0),
    ("clearInterval", true, 0),
    ("postMessage", false, 1),
    ("close", false, 0),
    ("requestAnimationFrame", false, 1),
    ("cancelAnimationFrame", false, 1),
];

/// What the report says of a rejection without a text of its own.
pub const REASONS: &[(u32, &str)] = &[
    (WORDS_UNHANDLED, "Unhandled worker rejection"),
    (WORDS_BIGINT, "BigInt"),
];

/// Which words describe a rejection. Diagnostics must not run code of an
/// object, nor write out an integer of any length.
#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_words(kind: u32, own_message: bool, beyond: bool) -> u32 {
    match kind {
        REASON_ERROR if own_message => WORDS_MESSAGE,
        REASON_ERROR | REASON_OBJECT => WORDS_UNHANDLED,
        REASON_BIGINT if beyond => WORDS_BIGINT,
        _ => WORDS_TEXT,
    }
}

/// Why a script has no source: the reason in the network report, which an
/// unsupplied script has none of, and the message of the exception.
pub const SCRIPT_FAILURES: &[(u32, Option<&str>, &str)] = &[
    (SCRIPT_UNSUPPLIED, None, "unsupplied worker script"),
    (
        SCRIPT_MISSING,
        Some("worker-script-missing"),
        "No local worker script at ",
    ),
    (
        SCRIPT_WRONG_TYPE,
        Some("worker-script-type"),
        "Worker script requires a JavaScript MIME type.",
    ),
];

/// The next check of a worker script, or why it has no source. A live server
/// is never asked, so only a file of the build can follow the origin.
#[unsafe(no_mangle)]
pub extern "C" fn dui_worker_script(check: u32, passes: bool) -> u32 {
    match (check, passes) {
        (SCRIPT_ORIGIN, true) => SCRIPT_FILE,
        (SCRIPT_FILE, true) => SCRIPT_TYPE,
        (SCRIPT_TYPE, true) => SCRIPT_READ,
        (SCRIPT_FILE, false) => SCRIPT_MISSING,
        (SCRIPT_TYPE, false) => SCRIPT_WRONG_TYPE,
        _ => SCRIPT_UNSUPPLIED,
    }
}

// Keep the same bounded allowance for exceptions and rejected promises.
// The host slices VM strings in their native UTF-16 units before conversion.
pub fn diagnostic_units(kept: u32) -> u32 {
    if kept < 50 { 4096 } else { 0 }
}

// A VM trace also contains host frames. Only an exact URL in this worker's
// loaded resource list may supply the public filename, line and column.
// The host sends the URL list and the stack separated by one blank line.
pub fn location(input: &[u8]) -> Option<[f64; 3]> {
    let (urls, trace) = std::str::from_utf8(input).ok()?.split_once("\n\n")?;
    trace.lines().find_map(|line| {
        let frame = line.strip_prefix("    at ")?;
        let place = frame.strip_suffix(')').unwrap_or(frame);
        let (prefix, column) = place.rsplit_once(':')?;
        let (address, row) = prefix.rsplit_once(':')?;
        let row = coordinate(row)?;
        let column = coordinate(column)?;
        let index = urls.lines().position(|url| {
            !url.is_empty()
                && (address == url
                    || address.strip_prefix("async ") == Some(url)
                    || address
                        .strip_suffix(url)
                        .is_some_and(|prefix| prefix.ends_with(" (")))
        })?;
        Some([index as f64, f64::from(row), f64::from(column)])
    })
}

fn coordinate(text: &str) -> Option<u32> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok().filter(|&n| n != 0)
}

// Dedicated workers in this runtime can only load supplied, same-origin
// resources. Window and worker must agree on the origin's trustworthiness.
// The URL host supplies the normalized scheme and hostname, without a port.
fn trustworthy(input: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(input) else {
        return false;
    };
    let Some((scheme, host)) = text.split_once("//") else {
        return false;
    };
    match scheme {
        "https:" | "wss:" | "file:" => true,
        "http:" | "ws:" => {
            let domain = host.strip_suffix('.').unwrap_or(host);
            domain == "localhost"
                || domain.ends_with(".localhost")
                || host == "[::1]"
                || host
                    .parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|ip| ip.is_loopback())
        }
        _ => false,
    }
}

/// Whether a worker is a secure context. A script from a blob has the origin
/// of the page that made it. The input is the scheme and hostname of the
/// script, a line end and its origin.
fn secure_context(input: &[u8]) -> bool {
    let Some((script, origin)) = std::str::from_utf8(input)
        .ok()
        .and_then(|text| text.split_once('\n'))
    else {
        return false;
    };
    if !script.starts_with("blob:") {
        return trustworthy(script.as_bytes());
    }
    // A colon inside brackets belongs to an IPv6 address.
    let site = match origin.rsplit_once(':') {
        Some((site, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => site,
        _ => origin,
    };
    trustworthy(site.as_bytes())
}

// DOM §2.9. Each at-target phase takes its own listener snapshot. Removal
// and abortion during an earlier callback still affect that snapshot.
pub fn listener(
    capturing: bool,
    capture: bool,
    registered: bool,
    once: bool,
    passive: bool,
) -> u32 {
    if !registered || capture != capturing {
        return SKIP;
    }
    INVOKE | if once { REMOVE } else { 0 } | if passive { PASSIVE } else { 0 }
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
        (TRUST, input) if trustworthy(input) => SECURE,
        (CONTEXT, input) if secure_context(input) => SECURE,
        // The default JS type cannot be requested with a type attribute.
        // CSSStyleSheet is not exposed in this realm. Other valid module
        // formats need an explicit unavailable outcome until we load them.
        (IMPORT_TYPE, b"json" | b"text") => BLOCK,
        (SPECIFIER, spec) if url_like(spec) => ACCEPT,
        (SCRIPT_MIME, value) if super::script::javascript(value) => ACCEPT,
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

// The VM, script bytes, timer queue and callback budget belong to the same
// bounded job. Limit additional globals even before any script has started.
const MAX_WORKERS_PER_JOB: u32 = 32;

pub const STATUS: [&str; 9] = [
    "new",
    "fetching",
    "evaluating",
    "ready",
    "closed",
    "terminated",
    "failed",
    "unsupplied",
    "evaluating",
];

pub fn step(phase: u32, event: u32, created: u32) -> u32 {
    match (phase, event) {
        (NEW, START) if created < MAX_WORKERS_PER_JOB => FETCHING | FETCH,
        (NEW, START) | (FETCHING | EVALUATING | LINKED | READY, UNAVAILABLE) => UNSUPPLIED | BLOCK,
        (FETCHING, ENTER) => EVALUATING | RUN,
        (EVALUATING, STARTED) => READY | ENABLE,
        // HTML enables the ports once module evaluation begins. A module
        // can wait for its first message, but a graph that never linked
        // cannot accept one. An unfinished evaluation remains pending.
        (EVALUATING, EVALUATE_MODULE) => LINKED | ENABLE,
        (EVALUATING, MODULE_ERROR) => FAILED | FAIL,
        (LINKED, MODULE_ERROR) => LINKED | REPORT_ERROR,
        (LINKED, STARTED) => READY | NOOP,
        (FETCHING | EVALUATING, FROM_PAGE) => phase | BUFFER,
        (LINKED | READY, FROM_PAGE) | (EVALUATING | LINKED | READY | CLOSED, FROM_WORKER) => {
            phase | ENQUEUE
        }
        (LINKED | READY, DELIVER_IN)
        | (EVALUATING | LINKED | READY | CLOSED | FAILED, DELIVER_OUT)
        | (EVALUATING | LINKED | READY, TIMER) => phase | DISPATCH,
        (EVALUATING | LINKED | READY, CLOSE) => CLOSED | DISCARD,
        (FETCHING | EVALUATING | LINKED | READY | CLOSED | FAILED | UNSUPPLIED, TERMINATE) => {
            TERMINATED | DISCARD
        }
        (FETCHING | EVALUATING, LOAD_FAILED) => FAILED | FAIL,
        (READY | EVALUATING | LINKED | CLOSED, ERROR) => phase | REPORT_ERROR,
        // close() discards incoming tasks. An outgoing task sent to the
        // page before the current script returns can still be delivered.
        // terminate() also cancels the connection to that page.
        (TERMINATED | CLOSED | FAILED | UNSUPPLIED, ENTER..=MODULE_ERROR) => phase | NOOP,
        _ => INVALID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_frames_from_a_loaded_source_supply_a_location() {
        let urls = "https://site.test/entry.js?case=1\nhttps://site.test:8100/(lib)/a.js\n\n";
        let trace = "Error: bad\n    at file:///private/adapter:3:8\n    at f (https://site.test:8100/(lib)/a.js:2:17)\n    at https://site.test/entry.js?case=1:1:1";
        let at = |stack: &str| location(format!("{urls}{stack}").as_bytes());
        assert_eq!(at(trace), Some([1., 2., 17.]));
        assert_eq!(
            at("    at async https://site.test/entry.js?case=1:4:9"),
            Some([0., 4., 9.])
        );
        for invalid in [
            "https://site.test/entry.js?case=1:1:2",
            "    at https://site.test/entry.js:1:2",
            "    at https://other.test/https://site.test/entry.js?case=1:1:2",
            "    at https://site.test/entry.js?case=1:0:6",
            "    at https://site.test/entry.js?case=1:4:4294967296",
            "    at f (https://site.test/entry.js?case=1:4:-1)",
            "    at node:vm:20:10",
        ] {
            assert_eq!(at(invalid), None, "{invalid}");
        }
        assert_eq!(location(&[0xff]), None);
    }

    #[test]
    fn each_checkpoint_notifies_once_and_only_outstanding_promises_report_handling() {
        assert_eq!(rejection(REJECTED, true, false, false), ENQUEUE);
        assert_eq!(rejection(REJECTED, true, true, false), BUFFER);
        assert_eq!(rejection(NOTIFY, true, false, false), DISPATCH);
        assert_eq!(rejection(NOTIFY, true, false, true), DISCARD);
        assert_eq!(rejection(HANDLED, true, false, false), DISCARD);
        assert_eq!(rejection(HANDLED, true, false, true), ENQUEUE);
        for signal in [REJECTED, NOTIFY, HANDLED] {
            for notified in [false, true] {
                assert_eq!(rejection(signal, false, false, notified), DISCARD);
            }
        }
        assert_eq!(diagnostic_units(49), 4096);
        assert_eq!(diagnostic_units(50), 0);
        assert_eq!(diagnostic_units(u32::MAX), 0);
    }

    #[test]
    fn a_loopback_origin_is_trustworthy_even_without_tls() {
        for input in [
            "https://example.com",
            "wss://example.com",
            "file://",
            "http://localhost.",
            "http://dev.localhost",
            "http://127.0.0.1",
            "http://127.254.13.3",
            "ws://[::1]",
        ] {
            assert_eq!(classify(TRUST, Some(input.as_bytes())), SECURE, "{input}");
        }
        for input in [
            "http://localhost.test",
            "http://notlocalhost",
            "http://127.1.1.1.test",
            "http://128.0.0.1",
            "http://[::2]",
            "data://",
            "http://127.2.3.256",
        ] {
            assert_eq!(classify(TRUST, Some(input.as_bytes())), REJECT, "{input}");
        }
        assert_eq!(classify(TRUST, None), REJECT);
    }

    #[test]
    fn a_blob_worker_is_as_secure_as_the_origin_that_made_it() {
        for (input, secure) in [
            ("https://a.test\nhttps://a.test", true),
            ("http://a.test\nhttp://a.test", false),
            ("http://localhost\nhttp://localhost:8080", true),
            ("blob://\nhttps://a.test:8443", true),
            ("blob://\nhttp://localhost:3000", true),
            ("blob://\nhttp://127.0.0.1", true),
            ("blob://\nhttp://[::1]:80", true),
            ("blob://\nhttp://[::1]", true),
            ("blob://\nhttp://a.test:443", false),
            ("blob://\nnull", false),
            ("blob://\n", false),
            ("https://a.test", false),
        ] {
            let context = classify(CONTEXT, Some(input.as_bytes()));
            assert_eq!(context == SECURE, secure, "{input:?}");
        }
    }

    #[test]
    fn a_script_is_read_only_after_every_check() {
        let mut check = SCRIPT_ORIGIN;
        for failure in [SCRIPT_UNSUPPLIED, SCRIPT_MISSING, SCRIPT_WRONG_TYPE] {
            assert_eq!(dui_worker_script(check, false), failure);
            assert!(SCRIPT_FAILURES.iter().any(|(code, ..)| *code == failure));
            check = dui_worker_script(check, true);
        }
        assert_eq!(check, SCRIPT_READ);
        assert_eq!(dui_worker_script(0, true), SCRIPT_UNSUPPLIED);
    }

    #[test]
    fn a_rejection_is_described_without_running_its_code() {
        assert_eq!(dui_worker_words(REASON_ERROR, true, false), WORDS_MESSAGE);
        assert_eq!(
            dui_worker_words(REASON_ERROR, false, false),
            WORDS_UNHANDLED
        );
        assert_eq!(
            dui_worker_words(REASON_OBJECT, true, false),
            WORDS_UNHANDLED
        );
        assert_eq!(dui_worker_words(REASON_BIGINT, false, true), WORDS_BIGINT);
        assert_eq!(dui_worker_words(REASON_BIGINT, false, false), WORDS_TEXT);
        assert_eq!(dui_worker_words(REASON_OTHER, true, true), WORDS_TEXT);
        let named = |code| REASONS.iter().any(|(known, _)| *known == code);
        assert!(named(WORDS_UNHANDLED) && named(WORDS_BIGINT));
        assert!(!named(WORDS_MESSAGE) && !named(WORDS_TEXT));
    }

    #[test]
    fn the_global_object_owns_only_the_members_of_a_dedicated_worker() {
        let own: Vec<_> = OPERATIONS
            .iter()
            .filter(|entry| !entry.1)
            .map(|entry| entry.0)
            .collect();
        assert_eq!(
            own,
            [
                "postMessage",
                "close",
                "requestAnimationFrame",
                "cancelAnimationFrame"
            ]
        );
        assert!(OPERATIONS.iter().all(|(_, _, required)| *required <= 1));
    }

    #[test]
    fn only_registered_listeners_run_in_their_own_phase() {
        for capture in [true, false] {
            assert_eq!(listener(capture, !capture, true, true, true), SKIP);
            assert_eq!(listener(capture, capture, false, true, true), SKIP);
            assert_eq!(listener(capture, capture, true, false, false), INVOKE);
            assert_eq!(
                listener(capture, capture, true, true, true),
                INVOKE | REMOVE | PASSIVE
            );
        }
    }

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
        for kind in ["", "javascript", "javascript-or-wasm", "css", "bad"] {
            assert_eq!(classify(IMPORT_TYPE, Some(kind.as_bytes())), REJECT);
        }
        for kind in ["json", "text"] {
            assert_eq!(classify(IMPORT_TYPE, Some(kind.as_bytes())), BLOCK);
        }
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
    fn a_linking_failure_and_an_async_evaluation_have_different_ports() {
        assert_eq!(step(EVALUATING, MODULE_ERROR, 0), FAILED | FAIL);
        assert_eq!(step(FAILED, FROM_PAGE, 0), FAILED);
        assert_eq!(step(EVALUATING, EVALUATE_MODULE, 0), LINKED | ENABLE);
        for event in [FROM_PAGE, FROM_WORKER] {
            assert_eq!(step(LINKED, event, 0), LINKED | ENQUEUE);
        }
        for event in [DELIVER_IN, DELIVER_OUT, TIMER] {
            assert_eq!(step(LINKED, event, 0), LINKED | DISPATCH);
        }
        assert_eq!(step(LINKED, MODULE_ERROR, 0), LINKED | REPORT_ERROR);
        assert_eq!(step(LINKED, STARTED, 0), READY);
        assert_eq!(step(LINKED, TERMINATE, 0), TERMINATED | DISCARD);
        assert_eq!(step(TERMINATED, EVALUATE_MODULE, 0), TERMINATED);
        assert_eq!(step(LINKED, UNAVAILABLE, 0), UNSUPPLIED | BLOCK);
        assert_eq!(step(LINKED, CLOSE, 0), CLOSED | DISCARD);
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
        assert_eq!(STATUS.len(), LINKED as usize + 1);
        assert_eq!(STATUS[LINKED as usize], "evaluating");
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

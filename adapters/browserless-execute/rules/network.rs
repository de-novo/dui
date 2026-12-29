//! Decisions for page requests. The host keeps URLs, JSON values and responses.
//! A rejection is evidence, never permission to contact another origin.
pub const REASONS: &[&str] = &[
    "",
    "the request URL is not http(s)",
    "the request method is not GET",
    "the request carries a body",
    "the request sets author headers or its headers could not be read",
    "the request is same-origin to the executed document",
    "the request would carry credentials",
];
pub const GRAPHQL: &[&str] = &[
    "",
    "not-an-object",
    "query-missing",
    "query-not-a-string",
    "operationName-not-a-string",
    "variables-not-an-object",
    "extensions-not-an-object",
    "variables-not-json",
    "extensions-not-json",
    "duplicate-query-parameter",
    "duplicate-operationName-parameter",
    "duplicate-variables-parameter",
    "duplicate-extensions-parameter",
];

#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_reason(
    http: bool,
    get: bool,
    body: bool,
    headers: bool,
    same: bool,
    credentials: bool,
) -> usize {
    [!http, !get, body, headers, same, credentials]
        .iter()
        .position(|v| *v)
        .map_or(0, |i| i + 1)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_request_body_limit() -> usize {
    1_048_576
}

// The host reads JSON with ECMAScript semantics. Empty GET parameters are
// absent. Duplicate parameters take precedence over malformed values.
#[unsafe(no_mangle)]
pub extern "C" fn dui_query_error(
    object: bool,
    present: bool,
    query: bool,
    operation: bool,
    variables: i32,
    extensions: i32,
    duplicates: u32,
) -> usize {
    if duplicates != 0 {
        return 9 + duplicates.trailing_zeros() as usize;
    }
    if !object {
        1
    } else if !present {
        2
    } else if !query {
        3
    } else if !operation {
        4
    } else if variables < 0 {
        7
    } else if variables == 0 {
        5
    } else if extensions < 0 {
        8
    } else if extensions == 0 {
        6
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_declared_match(
    request: bool,
    valid: bool,
    method: bool,
    graphql: bool,
    query: bool,
    operation: bool,
) -> bool {
    !request || (valid && method && (!graphql || (query && operation)))
}

pub const ANSWERS: &[&str] = &[
    "missing", "waiting", "state", "failed", "unknown", "written",
];
#[unsafe(no_mangle)]
pub extern "C" fn dui_declared_answer(
    backend: bool,
    wait: bool,
    fail: bool,
    failed: bool,
    unknown: bool,
    written: bool,
) -> usize {
    if backend && wait {
        1
    } else if backend && fail {
        2
    } else if failed {
        3
    } else if unknown {
        4
    } else if written {
        5
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_stylesheet_known(known: bool, css: bool, quirks: bool, mode: bool) -> u32 {
    stylesheet_known(known, css, quirks, mode)
}

pub fn stylesheet_known(known: bool, css: bool, quirks: bool, mode: bool) -> u32 {
    if !known {
        0
    } else if css || quirks {
        1
    } else if !mode {
        2
    } else {
        3
    }
}

pub const LOCAL: &[&str] = &["missing", "mounted", "file", "served", "root", "dist"];
#[unsafe(no_mangle)]
pub extern "C" fn dui_local_source(
    blob: bool,
    mounted: bool,
    file: bool,
    same: bool,
    served: bool,
    exact: bool,
) -> usize {
    if blob {
        0
    } else if mounted {
        1
    } else if file {
        2
    } else if !same {
        0
    } else if served {
        3
    } else if exact {
        4
    } else {
        5
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_response_kind(cross: bool, no_cors: bool) -> u32 {
    if !cross {
        0
    } else if no_cors {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_needs_a_plain_public_get() {
        for mask in 0_u32..64 {
            let reason = dui_replay_reason(
                mask & 1 == 0,
                mask & 2 == 0,
                mask & 4 != 0,
                mask & 8 != 0,
                mask & 16 != 0,
                mask & 32 != 0,
            );
            assert_eq!(
                reason,
                if mask == 0 {
                    0
                } else {
                    1 + mask.trailing_zeros() as usize
                }
            );
            assert!(reason < REASONS.len());
        }
    }
    #[test]
    fn query_evidence_has_stable_precedence() {
        assert_eq!(
            GRAPHQL[dui_query_error(true, true, true, true, -1, 0, 6)],
            "duplicate-operationName-parameter"
        );
        assert_eq!(
            GRAPHQL[dui_query_error(true, true, true, true, 0, -1, 0)],
            "variables-not-an-object"
        );
        assert_eq!(dui_query_error(true, true, true, true, 1, 1, 0), 0);
        assert!(!dui_declared_match(true, true, true, true, true, false));
        assert!(dui_declared_match(false, false, false, false, false, false));
    }
    #[test]
    fn a_state_only_holds_back_declared_backend_answers() {
        assert_eq!(
            ANSWERS[dui_declared_answer(true, true, true, false, false, true)],
            "waiting"
        );
        assert_eq!(
            ANSWERS[dui_declared_answer(false, true, true, false, false, true)],
            "written"
        );
        assert_eq!(dui_response_kind(true, true), 2);
        assert_eq!(dui_stylesheet_known(false, false, true, true), 0);
        assert_eq!(dui_stylesheet_known(true, false, true, true), 1);
    }
    #[test]
    fn a_blob_or_other_origin_never_reaches_the_server() {
        assert_eq!(
            LOCAL[dui_local_source(true, true, false, true, true, false)],
            "missing"
        );
        assert_eq!(
            LOCAL[dui_local_source(false, false, false, false, true, false)],
            "missing"
        );
        assert_eq!(
            LOCAL[dui_local_source(false, false, false, true, true, false)],
            "served"
        );
    }
}

// HTML relList.supports observations from the reference capture in #1488.
// Link destinations that might contact a backend never reach a served build.
fn token(input: &[u16], name: &str) -> bool {
    input.len() == name.len()
        && input
            .iter()
            .zip(name.bytes())
            .all(|(&unit, byte)| u8::try_from(unit).is_ok_and(|b| b.eq_ignore_ascii_case(&byte)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_rel_supported(link: bool) -> bool {
    let tokens: &[&str] = if link {
        &[
            "alternate",
            "apple-touch-icon",
            "apple-touch-icon-precomposed",
            "canonical",
            "compression-dictionary",
            "dns-prefetch",
            "icon",
            "manifest",
            "modulepreload",
            "next",
            "preconnect",
            "prefetch",
            "preload",
            "prerender",
            "stylesheet",
        ]
    } else {
        &["noopener", "noreferrer", "opener"]
    };
    super::utf16::read(|units| tokens.iter().any(|name| token(units, name)))
}
pub const LINKS: &[&str] = &["", "modulepreload", "preload", "prefetch"];
#[unsafe(no_mangle)]
pub extern "C" fn dui_link_kind() -> usize {
    super::utf16::read(|units| {
        let mut selected = 0;
        for word in units
            .split(|n| matches!(*n, 9 | 10 | 12 | 13 | 32))
            .filter(|s| !s.is_empty())
        {
            if token(word, "stylesheet") {
                return 0;
            }
            if let Some(index) = LINKS.iter().position(|name| token(word, name))
                && (selected == 0 || index < selected)
            {
                selected = index;
            }
        }
        selected
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_served_destination() -> bool {
    super::utf16::read(|units| {
        ["script", "style", "image", "font", "worker", "json"]
            .iter()
            .any(|name| token(units, name))
    })
}

thread_local! { static INLINE_BYTES:std::cell::Cell<usize>=const {std::cell::Cell::new(0)}; }
#[unsafe(no_mangle)]
pub extern "C" fn dui_inline_request(get: bool, body: bool, integrity: bool, bytes: usize) -> u32 {
    if !get || body || integrity {
        return 1;
    }
    INLINE_BYTES.with(|used| {
        if bytes > dui_request_body_limit() || used.get() + bytes > 8_388_608 {
            return 2;
        }
        used.set(used.get() + bytes);
        0
    })
}

#[cfg(test)]
mod link_tests {
    use super::super::utf16::write;
    use super::*;
    #[test]
    fn stylesheet_owns_the_load_and_module_preload_wins_over_hints() {
        write("prefetch\tPRELOAD\u{c}modulepreload");
        assert_eq!(LINKS[dui_link_kind()], "modulepreload");
        write("preload\nStyleSheet");
        assert_eq!(dui_link_kind(), 0);
        write("prefetch\u{a0}modulepreload");
        assert_eq!(dui_link_kind(), 0);
        write("FeTcH");
        assert!(!dui_served_destination());
        write("FoNt");
        assert!(dui_served_destination());
        write("opener");
        assert!(dui_rel_supported(false));
        assert!(!dui_rel_supported(true));
    }
    #[test]
    fn only_admitted_inline_requests_spend_the_worker_budget() {
        let limit = dui_request_body_limit();
        assert_eq!(dui_inline_request(false, false, false, limit), 1);
        assert_eq!(dui_inline_request(true, false, false, limit + 1), 2);
        for _ in 0..8 {
            assert_eq!(dui_inline_request(true, false, false, limit), 0);
        }
        assert_eq!(dui_inline_request(true, false, false, 1), 2);
    }
}

// A running server only supplies assets and explicitly scoped updates. It
// never provides a general fallback for a page's unanswered fetch.
pub const FALLBACK: &[&str] = &["wait", "fail", "reject", "recording"];
#[unsafe(no_mangle)]
pub extern "C" fn dui_fetch_fallback(
    ineligible: bool,
    fail: bool,
    same_only: bool,
    cross: bool,
    served: bool,
) -> usize {
    if ineligible {
        usize::from(fail)
    } else if same_only && cross {
        2
    } else if served {
        0
    } else {
        3
    }
}

pub const ELEMENTS: &[(&str, &str, bool)] = &[
    ("no-cors", "include", false),
    ("cors", "same-origin", false),
    ("cors", "include", true),
];
#[unsafe(no_mangle)]
pub extern "C" fn dui_element_request(present: bool, credentials: bool) -> usize {
    if present {
        1 + usize::from(credentials)
    } else {
        0
    }
}

#[cfg(test)]
mod fallback_tests {
    use super::*;
    #[test]
    fn a_recording_only_answers_eligible_build_requests() {
        for served in [true, false] {
            assert_eq!(
                FALLBACK[dui_fetch_fallback(true, true, true, true, served)],
                "fail"
            );
            assert_eq!(
                FALLBACK[dui_fetch_fallback(true, false, true, true, served)],
                "wait"
            );
            assert_eq!(
                FALLBACK[dui_fetch_fallback(false, false, true, true, served)],
                "reject"
            );
            assert_eq!(
                FALLBACK[dui_fetch_fallback(false, false, false, true, served)],
                if served { "wait" } else { "recording" }
            );
        }
        assert!(!ELEMENTS[dui_element_request(false, false)].2);
        assert!(ELEMENTS[dui_element_request(true, true)].2);
    }
}

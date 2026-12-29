//! Decide which host operation comes next without resolving a URL, reading
//! a response or scheduling a callback. The page can observe those operations,
//! so a lower-priority source must never be probed speculatively.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Inline,
    Declared,
    ScheduleDeclared,
    Update,
    LocalFile,
    RejectBlob,
    Fail(&'static str),
    Wait(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    Written,
    Failure(&'static str),
    Held,
    Unknown,
    Missing,
}

pub fn scheme(absolute: &str) -> Route {
    if absolute.starts_with("blob:") {
        Route::RejectBlob
    } else if absolute.starts_with("data:") {
        Route::Inline
    } else {
        Route::Declared
    }
}

pub fn after_declaration(answer: Declared) -> Route {
    match answer {
        Declared::Written => Route::ScheduleDeclared,
        Declared::Failure(source) => Route::Fail(source),
        Declared::Held => Route::Wait("the state holds the written answer back"),
        Declared::Missing => Route::Update,
        Declared::Unknown => Route::LocalFile,
    }
}

/// The existing inline byte budget must be charged before inspecting state.
/// Inline outcomes always use the literal ledger URL "data:".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inline {
    Written,
    Failed,
    Unknown,
    Missing,
}

pub fn inline_source(budget: u32, exact: impl FnOnce() -> Inline) -> Route {
    match budget {
        0 => {}
        1 => return Route::Wait("unsupported inline request"),
        _ => return Route::Wait("inline request byte limit"),
    }
    match exact() {
        Inline::Written => Route::Declared,
        Inline::Failed => Route::Fail("declared inline resource failure"),
        Inline::Unknown => Route::Wait("declared inline resource unknown"),
        Inline::Missing => Route::Inline,
    }
}

pub fn decoded_inline(valid: bool) -> Route {
    if valid {
        Route::Inline
    } else {
        Route::Fail("invalid data URL")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording<'a> {
    Missing,
    Accepted,
    Opaque,
    Refused(&'a str),
    Unavailable(&'a str),
}

#[derive(Debug, PartialEq, Eq)]
pub enum RemoteAnswer<'a> {
    Respond {
        opaque: bool,
        final_url: Option<&'a str>,
    },
    Refuse {
        reason: &'a str,
        final_url: Option<&'a str>,
    },
    FailState(&'a str),
    Pending(&'a str),
}

/// A decision about a recording is separate from eligibility for replay.
/// An opaque ledger row retains the digest but omits the final URL.
pub fn remote<'a>(
    decision: Recording<'a>,
    final_url: Option<&'a str>,
    fail: bool,
) -> RemoteAnswer<'a> {
    match decision {
        Recording::Missing => RemoteAnswer::Pending("no recorded remote response"),
        Recording::Accepted => RemoteAnswer::Respond {
            opaque: false,
            final_url,
        },
        Recording::Opaque => RemoteAnswer::Respond {
            opaque: true,
            final_url: None,
        },
        Recording::Refused(reason) => RemoteAnswer::Refuse { reason, final_url },
        Recording::Unavailable(reason) if fail => RemoteAnswer::FailState(reason),
        Recording::Unavailable(reason) => RemoteAnswer::Pending(reason),
    }
}

/// The host reads the as attribute only after link-kind and href checks.
pub fn link_destination(module: bool, attribute: &str) -> String {
    if module {
        "script".into()
    } else {
        attribute.to_ascii_lowercase()
    }
}

pub fn link(
    served: bool,
    allowed: impl FnOnce() -> bool,
    is_file: impl FnOnce() -> bool,
    cross_origin: impl FnOnce() -> bool,
) -> Route {
    if (!served || allowed()) && is_file() {
        Route::LocalFile
    } else if cross_origin() {
        Route::Wait("no recorded remote response")
    } else {
        Route::Wait("no file in the served build answers this path")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unexpected<T>() -> T {
        panic!("unexpected host access")
    }

    #[test]
    fn special_urls_precede_declared_answers() {
        for (url, expected) in [
            ("blob:https://a.test/id", Route::RejectBlob),
            ("data:,abc", Route::Inline),
        ] {
            assert_eq!(scheme(url), expected);
        }
    }

    #[test]
    fn held_and_failed_answers_never_probe_a_server_or_build() {
        for (answer, expected) in [
            (Declared::Written, Route::ScheduleDeclared),
            (
                Declared::Held,
                Route::Wait("the state holds the written answer back"),
            ),
            (Declared::Failure("declared"), Route::Fail("declared")),
            (Declared::Failure("state"), Route::Fail("state")),
        ] {
            assert_eq!(after_declaration(answer), expected);
        }
    }

    #[test]
    fn an_unknown_answer_suppresses_only_the_update() {
        assert_eq!(after_declaration(Declared::Unknown), Route::LocalFile);
        assert_eq!(after_declaration(Declared::Missing), Route::Update);
        assert_eq!(scheme("https://a.test/"), Route::Declared);
    }

    #[test]
    fn inline_budget_and_explicit_answers_precede_decoding() {
        assert_eq!(
            inline_source(1, unexpected),
            Route::Wait("unsupported inline request")
        );
        assert_eq!(
            inline_source(2, unexpected),
            Route::Wait("inline request byte limit")
        );
        for (answer, expected) in [
            (Inline::Written, Route::Declared),
            (
                Inline::Failed,
                Route::Fail("declared inline resource failure"),
            ),
            (
                Inline::Unknown,
                Route::Wait("declared inline resource unknown"),
            ),
        ] {
            assert_eq!(inline_source(0, || answer), expected);
        }
        assert_eq!(decoded_inline(false), Route::Fail("invalid data URL"));
        assert_eq!(inline_source(0, || Inline::Missing), Route::Inline);
    }

    #[test]
    fn failed_state_does_not_override_recorded_outcomes() {
        let final_url = Some("https://a.test/final");
        for fail in [true, false] {
            assert_eq!(
                remote(Recording::Accepted, final_url, fail),
                RemoteAnswer::Respond {
                    opaque: false,
                    final_url
                }
            );
            assert_eq!(
                remote(Recording::Opaque, final_url, fail),
                RemoteAnswer::Respond {
                    opaque: true,
                    final_url: None
                }
            );
            assert_eq!(
                remote(Recording::Refused("cors"), final_url, fail),
                RemoteAnswer::Refuse {
                    reason: "cors",
                    final_url
                }
            );
            assert_eq!(
                remote(Recording::Missing, None, fail),
                RemoteAnswer::Pending("no recorded remote response")
            );
            assert_eq!(
                remote(Recording::Unavailable("missing bytes"), final_url, fail),
                if fail {
                    RemoteAnswer::FailState("missing bytes")
                } else {
                    RemoteAnswer::Pending("missing bytes")
                }
            );
        }
    }

    #[test]
    fn links_skip_unnecessary_attribute_and_file_reads() {
        assert_eq!(link_destination(true, "ignored"), "script");
        assert_eq!(link_destination(false, "İMAGE"), "İmage");
        assert_eq!(
            link(false, unexpected, || true, unexpected),
            Route::LocalFile
        );
        assert_eq!(
            link(true, || false, unexpected, || false),
            Route::Wait("no file in the served build answers this path")
        );
        assert_eq!(
            link(true, || true, || false, || true),
            Route::Wait("no recorded remote response")
        );
    }
}

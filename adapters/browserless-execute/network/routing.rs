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
    Remote,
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

pub fn fetch(
    absolute: &str,
    declared: impl FnOnce() -> Declared,
    update: impl FnOnce() -> bool,
    local: impl FnOnce() -> bool,
) -> Route {
    if absolute.starts_with("blob:") {
        return Route::RejectBlob;
    }
    if absolute.starts_with("data:") {
        return Route::Inline;
    }
    match declared() {
        Declared::Written => return Route::ScheduleDeclared,
        Declared::Failure(source) => return Route::Fail(source),
        Declared::Held => return Route::Wait("the state holds the written answer back"),
        Declared::Missing if update() => return Route::Update,
        Declared::Unknown | Declared::Missing => {}
    }
    if local() {
        Route::LocalFile
    } else {
        Route::Remote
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

pub fn inline(budget: u32, exact: impl FnOnce() -> Inline, valid: impl FnOnce() -> bool) -> Route {
    match budget {
        0 => {}
        1 => return Route::Wait("unsupported inline request"),
        _ => return Route::Wait("inline request byte limit"),
    }
    match exact() {
        Inline::Written => Route::Declared,
        Inline::Failed => Route::Fail("declared inline resource failure"),
        Inline::Unknown => Route::Wait("declared inline resource unknown"),
        Inline::Missing if valid() => Route::Inline,
        Inline::Missing => Route::Fail("invalid data URL"),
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
pub fn destination<'a>(
    kind: &str,
    href: Option<&str>,
    read_as: impl FnOnce() -> Option<&'a str>,
) -> Option<String> {
    if kind.is_empty() || href.is_none_or(str::is_empty) {
        return None;
    }
    Some(if kind == "modulepreload" {
        "script".into()
    } else {
        read_as().unwrap_or_default().to_ascii_lowercase()
    })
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
            assert_eq!(fetch(url, unexpected, unexpected, unexpected), expected);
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
            assert_eq!(
                fetch("https://a.test/", || answer, unexpected, unexpected),
                expected
            );
        }
    }

    #[test]
    fn an_unknown_answer_suppresses_only_the_update() {
        for (file, expected) in [(true, Route::LocalFile), (false, Route::Remote)] {
            assert_eq!(
                fetch("/a", || Declared::Unknown, unexpected, || file),
                expected
            );
            assert_eq!(
                fetch("/a", || Declared::Missing, || false, || file),
                expected
            );
        }
        assert_eq!(
            fetch("/a", || Declared::Missing, || true, unexpected),
            Route::Update
        );
    }

    #[test]
    fn inline_budget_and_explicit_answers_precede_decoding() {
        assert_eq!(
            inline(1, unexpected, unexpected),
            Route::Wait("unsupported inline request")
        );
        assert_eq!(
            inline(2, unexpected, unexpected),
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
            assert_eq!(inline(0, || answer, unexpected), expected);
        }
        assert_eq!(
            inline(0, || Inline::Missing, || false),
            Route::Fail("invalid data URL")
        );
        assert_eq!(inline(0, || Inline::Missing, || true), Route::Inline);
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
        assert_eq!(destination("", Some("x"), unexpected), None);
        assert_eq!(destination("preload", Some(""), unexpected), None);
        assert_eq!(
            destination("modulepreload", Some("x"), unexpected).as_deref(),
            Some("script")
        );
        assert_eq!(
            destination("prefetch", Some("x"), || Some("İMAGE")).as_deref(),
            Some("İmage")
        );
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

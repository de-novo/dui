//! Live update fetches. The host parses URLs using the document realm,
//! cancels redirect bodies before parsing Location, and records IO errors.
//! Paths here are URL pathnames, never decoded filesystem paths.

#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    pub signing_in: bool,
    pub taking_message: bool,
    pub has_server: bool,
    pub get: bool,
    pub has_body: bool,
}

impl Context {
    /// Run before parsing the target or consulting the document.
    pub fn eligible(self) -> bool {
        !self.signing_in && self.taking_message && self.has_server && self.get && !self.has_body
    }
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/')
        .map_or("", |(parent, _)| &path[..=parent.len()])
}

pub fn belongs<'a>(
    same_origin: bool,
    target: &str,
    document: &str,
    scripts: impl IntoIterator<Item = &'a str>,
) -> bool {
    same_origin
        && (target == document || {
            let parent = folder(target);
            scripts.into_iter().any(|script| folder(script) == parent)
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderUse {
    PageRequest,
    DecodedResponse,
}

impl HeaderUse {
    pub fn retain(self, name: &str) -> bool {
        match self {
            Self::PageRequest => !name.eq_ignore_ascii_case("cookie"),
            Self::DecodedResponse => {
                !name.eq_ignore_ascii_case("content-encoding")
                    && !name.eq_ignore_ascii_case("content-length")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    CancelAndResolveLocation,
    ReadWithoutEntity,
    ReadWithEntity,
}

pub fn action(status: u32, location: Option<&str>) -> Action {
    match status {
        301 | 302 | 303 | 307 | 308 if location.is_some_and(|s| !s.is_empty()) => {
            Action::CancelAndResolveLocation
        }
        204 | 205 | 304 => Action::ReadWithoutEntity,
        _ => Action::ReadWithEntity,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RedirectError {
    Invalid,
    TooMany,
}

impl RedirectError {
    pub fn message(&self, url: &str) -> String {
        match self {
            Self::Invalid => "Invalid update redirect".into(),
            Self::TooMany => format!("{url} redirects too often"),
        }
    }
}

/// A returned address goes back through the whole fetch decision, including
/// declared answers. It is never permission to issue a second server request.
pub fn redirect(
    next: &str,
    same_origin: bool,
    has_userinfo: bool,
    followed: usize,
) -> Result<&str, RedirectError> {
    if !same_origin || has_userinfo {
        return Err(RedirectError::Invalid);
    }
    if followed >= 5 {
        return Err(RedirectError::TooMany);
    }
    Ok(next.split_once('#').map_or(next, |(href, _)| href))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bodyless_get_inside_the_server_message_qualifies() {
        for bits in 0..32 {
            let context = Context {
                signing_in: bits & 1 != 0,
                taking_message: bits & 2 != 0,
                has_server: bits & 4 != 0,
                get: bits & 8 != 0,
                has_body: bits & 16 != 0,
            };
            assert_eq!(context.eligible(), bits == 14, "{bits}");
        }
    }

    #[test]
    fn exact_document_or_direct_script_sibling_only() {
        for (target, expected) in [
            ("/app", true),
            ("/app/", false),
            ("/app/x", false),
            ("/assets/x", true),
            ("/assets/", true),
            ("/assets/sub/x", false),
            ("/assets-v2/x", false),
            ("/assets%2Fx", false),
            ("/assets/x%2Fy", true),
            ("/ASSETS/x", false),
        ] {
            let scripts = ["/other/main.js", "/assets/entry.js"];
            assert_eq!(belongs(true, target, "/app", scripts), expected, "{target}");
            assert!(!belongs(false, target, "/app", scripts));
        }
        assert!(belongs(true, "/x", "/app", ["/entry.js"]));
        assert!(!belongs(true, "/x", "/app", std::iter::empty()));
    }

    #[test]
    fn header_filters_are_directional_and_case_insensitive() {
        let fields = [
            "Cookie",
            "X-Cookie",
            "Content-ENCODING",
            "content-length",
            "Content-Type",
            "Set-Cookie",
        ];
        let retained = |usage: HeaderUse| {
            fields
                .into_iter()
                .filter(|key| usage.retain(key))
                .collect::<Vec<_>>()
        };
        assert_eq!(retained(HeaderUse::PageRequest), fields[1..]);
        assert_eq!(
            retained(HeaderUse::DecodedResponse),
            ["Cookie", "X-Cookie", "Content-Type", "Set-Cookie"]
        );
    }

    #[test]
    fn location_is_used_only_for_redirects_with_a_value() {
        for status in 200..600 {
            for location in [None, Some(""), Some("/next")] {
                let result = action(status, location);
                assert_eq!(
                    result == Action::CancelAndResolveLocation,
                    [301, 302, 303, 307, 308].contains(&status) && location == Some("/next")
                );
                assert_eq!(
                    result == Action::ReadWithoutEntity,
                    [204, 205, 304].contains(&status)
                );
            }
        }
    }

    #[test]
    fn invalid_target_precedes_hop_limit_and_fragments_never_reach_replay() {
        let target = "https://local.test/assets/v?x=%23#ignored";
        for followed in 0..5 {
            assert_eq!(
                redirect(target, true, false, followed),
                Ok("https://local.test/assets/v?x=%23")
            );
        }
        for (same, userinfo) in [(false, false), (true, true), (false, true)] {
            assert_eq!(
                redirect(target, same, userinfo, 5)
                    .expect_err("invalid")
                    .message("source"),
                "Invalid update redirect"
            );
        }
        assert_eq!(
            redirect(target, true, false, 5)
                .expect_err("limit")
                .message("source"),
            "source redirects too often"
        );
    }
}

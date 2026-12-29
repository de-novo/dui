//! Destination-specific headers and presentation of stylesheet decisions.
//! The existing MIME and document rules continue to decide acceptance.

pub fn request_headers(destination: &str) -> [(&'static str, &str); 3] {
    let accept = match destination {
        "document" => "text/html,application/xhtml+xml",
        "style" => "text/css,*/*;q=0.1",
        "image" => "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
        _ => "*/*",
    };
    [
        ("accept", accept),
        ("sec-fetch-dest", destination),
        ("user-agent", "dui"),
    ]
}

pub fn stylesheet_owner(local_name: &str) -> bool {
    matches!(local_name, "link" | "style")
}

pub fn parsing_mode(mode: &str) -> Option<&str> {
    matches!(mode, "quirks" | "limited-quirks" | "no-quirks").then_some(mode)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sheet<'a> {
    pub outcome: &'static str,
    pub content_type: Option<&'a str>,
    pub reason: Option<String>,
}

/// Only ask the host for the document mode for a known non-CSS type.
/// The decision callback is network::dui_stylesheet_known at integration.
pub fn sheet<'a>(
    href: &str,
    basename: &str,
    content_type: Option<&'a str>,
    css: bool,
    read_mode: impl FnOnce() -> Option<&'a str>,
    decide: impl FnOnce(bool, bool, bool, bool) -> u32,
) -> Option<Sheet<'a>> {
    let mode = if content_type.is_some() && !css {
        read_mode().and_then(parsing_mode)
    } else {
        None
    };
    let code = decide(
        content_type.is_some(),
        css,
        mode == Some("quirks"),
        mode.is_some(),
    );
    let (outcome, reason) = match code {
        0 => (
            "unknown",
            Some(format!(
                "stylesheet {href} is served from {basename} without a known content type, so whether a browser applies it is unproven"
            )),
        ),
        1 => ("accepted", None),
        2 => (
            "unknown",
            Some(format!(
                "stylesheet {href} is served as {} and the document's compat mode is unknown, so whether a browser applies it is unproven",
                content_type?
            )),
        ),
        3 => (
            "refused",
            Some(format!(
                "stylesheet {href} is served as {}, not text/css; a {} document refuses it, so it contributes no rules and its link fires error",
                content_type?, mode?
            )),
        ),
        _ => return None,
    };
    Some(Sheet {
        outcome,
        content_type,
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_destinations_keep_their_own_accept_values() {
        for (destination, expected) in [
            ("document", "text/html,application/xhtml+xml"),
            ("style", "text/css,*/*;q=0.1"),
            ("image", "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5"),
            ("font", "*/*"),
            ("script", "*/*"),
            ("Style", "*/*"),
        ] {
            assert_eq!(
                request_headers(destination),
                [
                    ("accept", expected),
                    ("sec-fetch-dest", destination),
                    ("user-agent", "dui")
                ]
            );
        }
    }
    #[test]
    fn only_sheet_owners_and_recognized_modes_are_reported() {
        assert!(stylesheet_owner("style") && stylesheet_owner("link"));
        assert!(!stylesheet_owner("script"));
        for mode in ["quirks", "limited-quirks", "no-quirks"] {
            assert_eq!(parsing_mode(mode), Some(mode));
        }
        assert_eq!(parsing_mode("unknown"), None);
    }
    #[test]
    fn unknown_and_css_types_skip_document_access() {
        let skip = || panic!("unnecessary document access");
        let missing = sheet("/a", "a", None, false, skip, |known, css, quirks, mode| {
            assert!(!known && !css && !quirks && !mode);
            0
        })
        .expect("missing");
        assert_eq!(missing.content_type, None);
        assert_eq!(
            missing.reason.as_deref(),
            Some(
                "stylesheet /a is served from a without a known content type, so whether a browser applies it is unproven"
            )
        );
        let accepted = sheet(
            "/a",
            "a",
            Some("text/css; charset=utf-8"),
            true,
            skip,
            |known, css, _, mode| {
                assert!(known && css && !mode);
                1
            },
        )
        .expect("accepted");
        assert_eq!(accepted.outcome, "accepted");
        assert_eq!(accepted.reason, None);
    }
    #[test]
    fn unsupported_modes_stay_unknown_and_limited_quirks_is_not_quirks() {
        for (mode, code, outcome) in [
            ("unreported", 2, "unknown"),
            ("limited-quirks", 3, "refused"),
            ("no-quirks", 3, "refused"),
            ("quirks", 1, "accepted"),
        ] {
            let result = sheet(
                "/a",
                "a",
                Some("text/plain"),
                false,
                || Some(mode),
                |known, css, quirks, present| {
                    assert!(known && !css);
                    assert_eq!(quirks, mode == "quirks");
                    assert_eq!(present, mode != "unreported");
                    code
                },
            )
            .expect("decision");
            assert_eq!(result.outcome, outcome);
            assert_eq!(result.content_type, Some("text/plain"));
            if code == 3 {
                assert!(result.reason.expect("refusal").contains(mode));
            }
        }
    }
}

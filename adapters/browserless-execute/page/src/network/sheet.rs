//! Whether a document applies a style sheet with the type that it was served with.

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
pub fn sheet<'a>(
    href: &str,
    basename: &str,
    content_type: Option<&'a str>,
    css: bool,
    read_mode: impl FnOnce() -> Option<String>,
) -> Sheet<'a> {
    let sheet = |outcome, reason| Sheet {
        outcome,
        content_type,
        reason,
    };
    let Some(known) = content_type else {
        let reason = format!(
            "stylesheet {href} is served from {basename} without a known content type, so whether a browser applies it is unproven"
        );
        return sheet("unknown", Some(reason));
    };
    if css {
        return sheet("accepted", None);
    }
    match read_mode().as_deref().and_then(parsing_mode) {
        Some("quirks") => sheet("accepted", None),
        Some(mode) => {
            let reason = format!(
                "stylesheet {href} is served as {known}, not text/css; a {mode} document refuses it, so it contributes no rules and its link fires error"
            );
            sheet("refused", Some(reason))
        }
        None => {
            let reason = format!(
                "stylesheet {href} is served as {known} and the document's compat mode is unknown, so whether a browser applies it is unproven"
            );
            sheet("unknown", Some(reason))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let missing = sheet("/a", "a", None, false, skip);
        assert_eq!((missing.outcome, missing.content_type), ("unknown", None));
        assert_eq!(
            missing.reason.as_deref(),
            Some(
                "stylesheet /a is served from a without a known content type, so whether a browser applies it is unproven"
            )
        );
        let accepted = sheet("/a", "a", Some("text/css; charset=utf-8"), true, skip);
        assert_eq!((accepted.outcome, accepted.reason), ("accepted", None));
    }
    #[test]
    fn unsupported_modes_stay_unknown_and_limited_quirks_is_not_quirks() {
        for (mode, outcome) in [
            ("unreported", "unknown"),
            ("limited-quirks", "refused"),
            ("no-quirks", "refused"),
            ("quirks", "accepted"),
        ] {
            let read = || Some(mode.to_owned());
            let result = sheet("/a", "a", Some("text/plain"), false, read);
            assert_eq!(
                (result.outcome, result.content_type),
                (outcome, Some("text/plain"))
            );
            if outcome == "refused" {
                assert!(result.reason.expect("refusal").contains(mode));
            }
        }
    }
}

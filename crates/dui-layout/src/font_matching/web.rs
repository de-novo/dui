//! The family list seen by the web text system. The two callers already have
//! separate names: the browserless reader validates CSS, the viewer has replaced
//! page names with the aliases of the faces registered for this document.

/// The first choice for a generic family or an absent system font on the web.
pub const WEB_FALLBACK: &str = "Roboto";
pub const WEB_MONO: &str = "Roboto Mono";
pub const WEB_MONO_FILE: &str = "fonts/RobotoMono.ttf";

/// The first packaged family of a stack, after trying the page's own faces.
pub fn packaged_family(stack: &str) -> &'static str {
    web_families(stack.split(','))
        .find_map(|part| match part {
            WebFamily::Packaged(name) => Some(name),
            WebFamily::Named(name) if name.eq_ignore_ascii_case(WEB_MONO) => Some(WEB_MONO),
            WebFamily::Named(_) => None,
        })
        .unwrap_or(WEB_FALLBACK)
}

/// A generic uses the viewer's packaged face. A name may instead match a face
/// declared by the page. Keep quotes significant for names like "monospace".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebFamily<'a> {
    Named(&'a str),
    Packaged(&'static str),
}

impl<'a> WebFamily<'a> {
    pub fn name(self) -> &'a str {
        match self {
            Self::Named(name) => name,
            Self::Packaged(name) => name,
        }
    }
}

/// Names that Chrome on macOS passes over. Quoted names of page fonts are
/// resolved before this step in the viewer, and remain quoted on the server.
pub fn web_families<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> impl Iterator<Item = WebFamily<'a>> {
    names.into_iter().filter_map(|part| {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        let unquoted = part.trim_matches(['\'', '"']);
        if part != unquoted {
            return Some(WebFamily::Named(unquoted));
        }
        match part.to_ascii_lowercase().as_str() {
            "blinkmacsystemfont" if cfg!(target_os = "linux") => None,
            "ui-monospace" | "ui-sans-serif" | "ui-serif" | "ui-rounded" | "-apple-system"
            | "sf mono" | ".sf ns mono" | "math" | "emoji" | "fangsong" => None,
            "monospace" => Some(WebFamily::Packaged(WEB_MONO)),
            "system-ui" | "sans-serif" | "serif" | "cursive" | "fantasy" | "blinkmacsystemfont" => {
                Some(WebFamily::Packaged(WEB_FALLBACK))
            }
            _ => Some(WebFamily::Named(part)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_system_family_uses_the_first_generic_that_matches() {
        assert_eq!(
            packaged_family("ui-monospace, SFMono-Regular, Menlo, monospace"),
            WEB_MONO
        );
        assert_eq!(
            packaged_family("ui-monospace, system-ui, monospace"),
            WEB_FALLBACK
        );
        assert_eq!(packaged_family("'monospace', serif"), WEB_FALLBACK);
        assert_eq!(packaged_family("unknown, MoNoSpAcE"), WEB_MONO);
    }

    #[test]
    fn a_generic_that_does_not_match_yields_to_the_page_face() {
        // Chrome 161.0.8219.4, macOS. Inline-block "Wim 108 AVATAR" at 32 CSS px
        // with a downloaded variable Inter face named ProbeFont. The control
        // (ProbeFont alone) and these lists all measured 240.546875 px.
        for name in [
            "ui-sans-serif",
            "ui-serif",
            "ui-monospace",
            "ui-rounded",
            "-apple-system",
            "math",
            "fangsong",
            "emoji",
        ] {
            assert_eq!(
                web_families([name, "ProbeFont"]).next(),
                Some(WebFamily::Named("ProbeFont")),
                "{name}"
            );
        }
        // With the same trailing face, system-ui measured 241.140625 px,
        // monospace 268.84375, sans-serif 251.984375 and serif 243.953125.
        for name in ["system-ui", "monospace", "sans-serif", "serif"] {
            assert!(
                matches!(
                    web_families([name, "ProbeFont"]).next(),
                    Some(WebFamily::Packaged(_))
                ),
                "{name}"
            );
        }
        assert_eq!(
            web_families(["'monospace'"]).next(),
            Some(WebFamily::Named("monospace"))
        );
    }
}

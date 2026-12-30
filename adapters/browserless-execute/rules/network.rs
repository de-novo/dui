//! Decisions for page requests. The host keeps URLs, JSON values and responses.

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
}

// A running server only supplies assets and explicitly scoped updates. It
// never provides a general fallback for a page's unanswered fetch.

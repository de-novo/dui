//! When a page is opened afresh: one that left its document, and one whose
//! repair does not show in what it drew before.
use super::super::{protocol::protocol, utf16};
use super::among;

protocol! {
    REJECT = 0, SKIP = 1, SHOWS = 2,
    STAY = 0, AGAIN = 1, ELSEWHERE = 2,
}

const SILENT: &[&str] = &["script", "style", "template", "noscript", "link", "meta"];
const SHOWN: &[&str] = &[
    "img", "svg", "canvas", "video", "audio", "iframe", "object", "embed", "input", "button",
    "select", "textarea", "hr", "progress", "meter",
];

/// Whether an element of this name can be seen, whatever its styles are.
#[unsafe(no_mangle)]
pub extern "C" fn dui_opening_shows(shadow: bool) -> u32 {
    utf16::read(|name| {
        if among(name, SILENT) {
            REJECT
        } else if shadow || among(name, SHOWN) {
            SHOWS
        } else {
            SKIP
        }
    })
}

/// Whether a save repaired this error where the page does not show it. An
/// error that the page before had too was not helped by opening it again, so
/// then only a save that nothing is seen of can be such a repair.
#[unsafe(no_mangle)]
pub extern "C" fn dui_opening_repaired(replaced: bool, redrawn: bool, before: bool) -> bool {
    replaced && !(redrawn && before)
}

fn page(url: &[u16]) -> &[u16] {
    url.split(|u| *u == 35).next().unwrap_or_default()
}

/// The units are the address of the document and then the one asked for, of
/// which `address` + 1 units are enough.
#[unsafe(no_mangle)]
pub extern "C" fn dui_navigation(address: usize) -> u32 {
    utf16::read(|units| {
        let Some((current, next)) = units.split_at_checked(address) else {
            return STAY;
        };
        let web = ["http:", "https:"].iter().any(|scheme| {
            next.iter()
                .copied()
                .take(scheme.len())
                .eq(scheme.encode_utf16())
        });
        if !web || next.contains(&35) && page(next) == page(current) {
            STAY
        } else if next == current {
            AGAIN
        } else {
            ELSEWHERE
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fragment_stays_and_the_own_address_opens_again() {
        let go = |from: &str, to: &str| {
            utf16::write(&format!("{from}{to}"));
            dui_navigation(from.len())
        };
        let page = "http://127.0.0.1:1/a?b=1";
        assert_eq!(go(page, page), AGAIN);
        assert_eq!(go(page, &format!("{page}#")), STAY);
        assert_eq!(go(&format!("{page}#x"), &format!("{page}#y")), STAY);
        assert_eq!(go(&format!("{page}#x"), page), ELSEWHERE);
        assert_eq!(go(page, "http://127.0.0.1:1/a#b"), ELSEWHERE);
        assert_eq!(go(page, "https://a/"), ELSEWHERE);
        for other in ["mailto:a@b", "javascript:1", "data:text/html,x", "httpx:a"] {
            assert_eq!(go(page, other), STAY);
        }
    }

    #[test]
    fn a_page_is_empty_without_text_or_an_element_that_shows_itself() {
        let shows = |name: &str, shadow| {
            utf16::write(name);
            dui_opening_shows(shadow)
        };
        for name in SILENT {
            assert_eq!(shows(name, true), REJECT);
        }
        for name in SHOWN {
            assert_eq!(shows(name, false), SHOWS);
        }
        assert_eq!(shows("div", false), SKIP);
        assert_eq!(shows("x-app", true), SHOWS);
    }

    #[test]
    fn an_error_that_reopening_did_not_help_needs_an_unseen_save() {
        assert!(dui_opening_repaired(true, true, false));
        assert!(dui_opening_repaired(true, false, true));
        assert!(!dui_opening_repaired(true, true, true));
        assert!(!dui_opening_repaired(false, false, false));
    }
}

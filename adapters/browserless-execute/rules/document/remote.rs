//! Decisions about recorded resources. This module never initiates a fetch.
use super::super::utf16;
use super::{REMOTE_IMAGE, REMOTE_SCRIPT, REMOTE_SHEET};
use std::cell::RefCell;

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
}
fn mime(raw: &str) -> String {
    trim(raw.split_once(';').map_or(raw, |(s, _)| s)).to_lowercase()
}
fn refused(raw: &str) -> bool {
    !matches!(
        mime(raw).as_str(),
        "" | "text/css" | "application/x-unknown-content-type"
    )
}
fn allows(raw: &str, origin: &str, include: bool) -> bool {
    let header = trim(raw);
    !header.is_empty() && (header == origin || (!include && header == "*"))
}

#[derive(Default)]
struct Resource {
    initiator: String,
    href: String,
    mode: String,
    origin: String,
    allow: String,
    content_type: String,
    reason: String,
}
struct Decision(&'static str, String);
impl Resource {
    fn decide(
        &self,
        kind: u32,
        fetched: bool,
        include: bool,
        typed: bool,
        override_refusal: i32,
        body: bool,
    ) -> Decision {
        let Self {
            initiator,
            href,
            mode,
            origin,
            allow,
            content_type,
            reason,
        } = self;
        if !fetched {
            return Decision(
                "unavailable",
                format!("remote {initiator} {href} was not read: {reason}"),
            );
        }
        let label = if typed {
            content_type.as_str()
        } else {
            "no content type"
        };
        let accepted = Decision("accepted", String::new());
        if kind == REMOTE_SHEET {
            if mime(content_type) == "text/css" {
                return accepted;
            }
            if override_refusal == 1 || (override_refusal < 0 && refused(content_type)) {
                return Decision(
                    "refused",
                    format!(
                        "remote stylesheet {href} is served as {label}, not text/css; a browser refuses a cross-origin stylesheet that is not text/css, so it contributes no rules and its link fires error"
                    ),
                );
            }
            let description = if trim(label).is_empty() {
                "empty content type"
            } else {
                label
            };
            return Decision(
                "unknown",
                format!(
                    "remote stylesheet {href} content type is not proven ({description}); a browser may still apply it as CSS"
                ),
            );
        }
        if kind == REMOTE_SCRIPT {
            match mode.as_str() {
                "no-cors" => return Decision("opaque", String::new()),
                "same-origin" => {
                    return Decision(
                        "refused",
                        format!(
                            "{initiator} {href} is cross-origin while its request mode is same-origin; a browser stops the request with a network error"
                        ),
                    );
                }
                "cors" => {}
                _ => {
                    return Decision(
                        "unavailable",
                        format!(
                            "{initiator} {href} has unsupported request mode {mode}; no browser response can be proven"
                        ),
                    );
                }
            }
        }
        if mode == "cors" && !allows(allow, origin, include) {
            let effect = if kind == REMOTE_IMAGE {
                "fires error on the element"
            } else {
                "rejects the read"
            };
            return Decision(
                "refused",
                format!(
                    "{initiator} {href} failed the CORS check against {origin}; a browser {effect}"
                ),
            );
        }
        if kind == REMOTE_IMAGE {
            if !mime(content_type).starts_with("image/") {
                return Decision(
                    "refused",
                    format!(
                        "{initiator} {href} is served as {label}, not an image type; a browser fires error on the element"
                    ),
                );
            }
            if !body {
                return Decision(
                    "unavailable",
                    format!("remote {initiator} {href} has no recorded body bytes"),
                );
            }
        }
        accepted
    }
}
thread_local! {
    static INPUT: RefCell<Resource> = RefCell::default();
    static OUTPUT: RefCell<Vec<u16>> = const {RefCell::new(Vec::new())};
}
fn output(text: &str) -> usize {
    OUTPUT.with_borrow_mut(|out| {
        out.clear();
        out.extend(text.encode_utf16());
        out.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_result() -> *const u16 {
    OUTPUT.with_borrow(|o| o.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_mime() -> usize {
    utf16::read(|u| output(&mime(&String::from_utf16_lossy(u))))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_field(index: u32) {
    INPUT.with_borrow_mut(|r| {
        let field = match index {
            0 => &mut r.initiator,
            1 => &mut r.href,
            2 => &mut r.mode,
            3 => &mut r.origin,
            4 => &mut r.allow,
            5 => &mut r.content_type,
            6 => &mut r.reason,
            _ => return,
        };
        *field = utf16::read(String::from_utf16_lossy);
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_decide(
    kind: u32,
    fetched: bool,
    include: bool,
    typed: bool,
    refusal: i32,
    body: bool,
) -> usize {
    let Decision(outcome, reason) = INPUT
        .take()
        .decide(kind, fetched, include, typed, refusal, body);
    // Only the first separator delimits the fixed outcome. Reasons are arbitrary.
    output(&format!("{outcome}\0{reason}"))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_allows(include: bool) -> bool {
    let r = INPUT.take();
    allows(&r.allow, &r.origin, include)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_remote_type(image: bool) -> bool {
    utf16::read(|u| {
        let raw = String::from_utf16_lossy(u);
        if image {
            mime(&raw).starts_with("image/")
        } else {
            refused(&raw)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(mode: &str, content: &str) -> Resource {
        Resource {
            initiator: "fetch".into(),
            href: "https://cdn.example/test".into(),
            mode: mode.into(),
            origin: "https://app.example".into(),
            content_type: content.into(),
            reason: "offline: the remote resource cache has no copy".into(),
            ..Resource::default()
        }
    }

    #[test]
    fn origin_match_and_credentialed_wildcard() {
        let origin = "https://app.example";
        assert!(allows("*", origin, false));
        assert!(allows(origin, origin, true));
        assert!(allows("\u{feff} https://app.example ", origin, true));
        assert!(!allows("https://other.example", origin, false));
        assert!(!allows("", origin, false));
        assert!(!allows("*", origin, true));
    }
    #[test]
    fn script_cors_failure() {
        for initiator in ["fetch", "XMLHttpRequest"] {
            let mut resource = recorded("cors", "application/json");
            resource.initiator = initiator.into();
            let d = resource.decide(REMOTE_SCRIPT, true, false, true, -1, true);
            assert_eq!(d.0, "refused");
            assert!(d.1.contains("failed the CORS check"));
            resource.allow = resource.origin.clone();
            assert_eq!(
                resource.decide(REMOTE_SCRIPT, true, true, true, -1, true).0,
                "accepted"
            );
        }
    }
    #[test]
    fn opaque_script() {
        let d = recorded("no-cors", "").decide(REMOTE_SCRIPT, true, false, false, -1, true);
        assert_eq!(d.0, "opaque");
        assert!(d.1.is_empty());
    }
    #[test]
    fn same_origin_precedes_response() {
        let mut r = recorded("same-origin", "application/json");
        r.allow = "*".into();
        let d = r.decide(REMOTE_SCRIPT, true, false, true, -1, true);
        assert_eq!(d.0, "refused");
        assert!(d.1.contains("same-origin"));
    }
    #[test]
    fn image_body_and_type_are_required() {
        for t in ["image/png", "image/svg+xml; charset=utf-8"] {
            let r = recorded("no-cors", t);
            assert_eq!(
                r.decide(REMOTE_IMAGE, true, true, true, -1, true).0,
                "accepted"
            );
            assert_eq!(
                r.decide(REMOTE_IMAGE, true, true, true, -1, false).0,
                "unavailable"
            );
        }
        for t in ["text/plain", "text/html", ""] {
            let d =
                recorded("no-cors", t).decide(REMOTE_IMAGE, true, true, !t.is_empty(), -1, true);
            assert_eq!(d.0, "refused");
            assert!(d.1.contains("not an image type"));
        }
    }
    #[test]
    fn image_cors_precedes_type() {
        for t in ["image/png", "text/html"] {
            let d = recorded("cors", t).decide(REMOTE_IMAGE, true, false, true, -1, true);
            assert_eq!(d.0, "refused");
            assert!(d.1.contains("failed the CORS check"));
        }
    }
    #[test]
    fn unavailable_evidence_precedes_refusal() {
        for kind in [REMOTE_IMAGE, REMOTE_SHEET, REMOTE_SCRIPT] {
            let d = recorded("cors", "text/plain").decide(kind, false, false, true, -1, false);
            assert_eq!(d.0, "unavailable");
            assert!(d.1.contains("offline: the remote resource cache has no copy"));
        }
    }
    #[test]
    fn stylesheet_classification_preserves_uncertainty() {
        for t in ["text/css", "Text/CSS; charset=utf-8"] {
            assert!(!refused(t));
            assert_eq!(
                recorded("", t)
                    .decide(REMOTE_SHEET, true, false, true, 1, true)
                    .0,
                "accepted"
            );
        }
        for t in ["text/plain", "text/html; charset=utf-8", "image/png"] {
            assert!(refused(t));
            let r = recorded("", t);
            let d = r.decide(REMOTE_SHEET, true, false, true, -1, true);
            assert_eq!(d.0, "refused");
            assert!(d.1.contains("not text/css"));
            assert_eq!(
                r.decide(REMOTE_SHEET, true, false, true, 0, true).0,
                "unknown"
            );
        }
        for t in [
            "",
            "   ",
            "application/x-unknown-content-type",
            "application/x-unknown-content-type; charset=utf-8",
        ] {
            assert!(!refused(t));
            let d = recorded("", t).decide(REMOTE_SHEET, true, false, true, -1, true);
            assert_eq!(d.0, "unknown");
            assert!(d.1.contains("content type is not proven"));
            assert!(d.1.contains("a browser may still apply it as CSS"));
        }
    }
}

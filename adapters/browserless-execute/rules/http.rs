//! XHR observes Web IDL conversions and raises errors in the page's realm.
//! Classify the resulting UTF-16 without a byte limit or case folding non-ASCII.
use super::utf16;
mod served;
mod xhr;

fn token(name: &[u16]) -> bool {
    !name.is_empty()
        && name.iter().all(|&unit| {
            let Ok(c) = u8::try_from(unit) else {
                return false;
            };
            c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
        })
}
fn matches_ascii(name: &[u16], word: &str) -> bool {
    name.len() == word.len()
        && name
            .iter()
            .zip(word.bytes())
            .all(|(&c, w)| c < 128 && (c as u8).eq_ignore_ascii_case(&w))
}
/// 0 syntax error, 1 forbidden, 2 normalized, 3 preserve original method.
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_method() -> u32 {
    utf16::read(|name| {
        if !token(name) {
            0
        } else if ["connect", "trace", "track"]
            .iter()
            .any(|word| matches_ascii(name, word))
        {
            1
        } else if ["delete", "get", "head", "options", "post", "put"]
            .iter()
            .any(|word| matches_ascii(name, word))
        {
            2
        } else {
            3
        }
    })
}
const RESERVED: &[&str] = &[
    "accept-charset",
    "accept-encoding",
    "access-control-request-headers",
    "access-control-request-method",
    "access-control-request-private-network",
    "connection",
    "content-length",
    "cookie",
    "cookie2",
    "date",
    "dnt",
    "expect",
    "host",
    "keep-alive",
    "origin",
    "referer",
    "set-cookie",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "via",
];
fn field(name: &[u16], value: &[u16]) -> u32 {
    let trim = |&c: &u16| matches!(c, 9 | 10 | 13 | 32);
    if !token(name) {
        return 0;
    }
    if let Some(start) = value.iter().position(|u| !trim(u)) {
        let end = value.iter().rposition(|u| !trim(u)).unwrap_or(start);
        if value[start..=end].iter().any(|c| matches!(c, 0 | 10 | 13)) {
            return 0;
        }
    }
    if RESERVED.iter().any(|key| matches_ascii(name, key))
        || ["proxy-", "sec-"].iter().any(|prefix| {
            name.get(..prefix.len())
                .is_some_and(|part| matches_ascii(part, prefix))
        })
    {
        1
    } else {
        2
    }
}
/// Validate syntax before ignoring a browser-owned header.
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_header(split: usize) -> u32 {
    utf16::read(|input| {
        let Some((name, value)) = input.split_at_checked(split) else {
            return 0;
        };
        field(name, value)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_response_type() -> bool {
    utf16::read(|name| {
        ["", "arraybuffer", "blob", "document", "json", "text"]
            .iter()
            .any(|kind| name.iter().copied().eq(kind.encode_utf16()))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_xhr_bom(first: u32, second: u32, third: u32) -> usize {
    match (first, second, third) {
        (0xef, 0xbb, 0xbf) => 1,
        (0xfe, 0xff, _) => 2,
        (0xff, 0xfe, _) => 3,
        _ => 0,
    }
}
/// HEAD keeps the content type of a present entity but never exposes it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_http_entity(status: f64, defined: bool, head: bool) -> u32 {
    if !defined || matches!(status, 204. | 205. | 304.) {
        0
    } else if head {
        1
    } else {
        2
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn methods_and_response_types() {
        for (name, result) in [
            ("", 0),
            ("get", 2),
            ("tRaCe", 1),
            ("pAtCh", 3),
            ("GÉT", 0),
            ("a b", 0),
            ("!#$%&'*+-.^_`|~", 3),
        ] {
            utf16::write(name);
            assert_eq!(dui_xhr_method(), result);
        }
        utf16::write("JSON");
        assert!(!dui_xhr_response_type());
        utf16::write("json");
        assert!(dui_xhr_response_type());
    }
    #[test]
    fn invalid_values_precede_ignored_headers() {
        for (name, value, result) in [
            ("Cookie", "x\ny", 0),
            ("proxy-x", "\t abc\r\n", 1),
            ("SEC-Fetch", "", 1),
            ("X", "\0", 0),
            ("", "y", 0),
            ("X", "\r\nvalue\t", 2),
            ("x", " ", 2),
        ] {
            utf16::write(&format!("{name}{value}"));
            assert_eq!(dui_xhr_header(name.len()), result)
        }
    }
    #[test]
    fn bodiless_responses_and_marks() {
        for code in [204., 205., 304.] {
            assert_eq!(dui_http_entity(code, true, false), 0)
        }
        assert_eq!(dui_http_entity(200., true, true), 1);
        assert_eq!(dui_http_entity(404., true, false), 2);
        assert_eq!(dui_xhr_bom(0xef, 0xbb, 0xbf), 1);
        assert_eq!(dui_xhr_bom(0xef, 0xbb, 0), 0);
        assert_eq!(dui_xhr_bom(0xfe, 0xff, 0), 2);
        assert_eq!(dui_xhr_bom(0xff, 0xfe, 0), 3);
    }
}

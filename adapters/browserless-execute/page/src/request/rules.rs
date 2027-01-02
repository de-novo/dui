//! Decisions on plain values: what the page may call in which state, and what a method and a
//! header may be (Fetch §2.2.1 and §2.2.2). They classify UTF-16 without a limit of its length.
pub const UNSENT: u32 = 0;
pub const OPENED: u32 = 1;
pub const HEADERS_RECEIVED: u32 = 2;
pub const LOADING: u32 = 3;
pub const DONE: u32 = 4;

pub fn credentials_allowed(state: u32, sent: bool) -> bool {
    matches!(state, UNSENT | OPENED) && !sent
}
pub fn open_allowed(asynchronous: bool, timeout: u32, kind: Kind) -> bool {
    asynchronous || (timeout == 0 && kind == Kind::Unset)
}
pub fn unsent(state: u32, sent: bool) -> bool {
    state == OPENED && !sent
}
pub fn receiving(state: u32) -> bool {
    matches!(state, HEADERS_RECEIVED | LOADING)
}
pub fn abort_fires(state: u32, sent: bool) -> bool {
    (state == OPENED && sent) || receiving(state)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Unset,
    ArrayBuffer,
    Blob,
    Document,
    Json,
    Text,
}
impl Kind {
    const ALL: [Self; 6] = [
        Self::Unset,
        Self::ArrayBuffer,
        Self::Blob,
        Self::Document,
        Self::Json,
        Self::Text,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Unset => "",
            Self::ArrayBuffer => "arraybuffer",
            Self::Blob => "blob",
            Self::Document => "document",
            Self::Json => "json",
            Self::Text => "text",
        }
    }
    pub fn named(name: &[u16]) -> Option<Self> {
        let is = |kind: &Self| name.iter().copied().eq(kind.name().encode_utf16());
        Self::ALL.into_iter().find(is)
    }
    pub fn is_text(self) -> bool {
        matches!(self, Self::Unset | Self::Text)
    }
}

fn token(name: &[u16]) -> bool {
    !name.is_empty()
        && name.iter().all(|&unit| {
            u8::try_from(unit)
                .is_ok_and(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
        })
}
pub(super) fn matches_ascii(name: &[u16], word: &str) -> bool {
    name.len() == word.len()
        && name
            .iter()
            .zip(word.bytes())
            .all(|(&c, w)| c < 128 && (c as u8).eq_ignore_ascii_case(&w))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Method {
    Invalid,
    Forbidden,
    /// It is written in capitals.
    Common,
    Other,
}
pub fn method(name: &[u16]) -> Method {
    let among = |words: &[&str]| words.iter().any(|word| matches_ascii(name, word));
    if !token(name) {
        Method::Invalid
    } else if among(&["connect", "trace", "track"]) {
        Method::Forbidden
    } else if among(&["delete", "get", "head", "options", "post", "put"]) {
        Method::Common
    } else {
        Method::Other
    }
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
#[derive(Debug, PartialEq, Eq)]
pub enum Header {
    Invalid,
    Reserved,
    Author,
}
/// The syntax counts before a header of the browser is ignored.
pub fn header(name: &[u16], value: &[u16]) -> Header {
    let filled = |c: &u16| !matches!(c, 9 | 10 | 13 | 32);
    if !token(name) {
        return Header::Invalid;
    }
    if let Some(start) = value.iter().position(filled) {
        let end = value.iter().rposition(filled).unwrap_or(start);
        if value[start..=end].iter().any(|c| matches!(c, 0 | 10 | 13)) {
            return Header::Invalid;
        }
    }
    let begins = |prefix: &str| {
        name.get(..prefix.len())
            .is_some_and(|part| matches_ascii(part, prefix))
    };
    if RESERVED.iter().any(|key| matches_ascii(name, key)) || begins("proxy-") || begins("sec-") {
        Header::Reserved
    } else {
        Header::Author
    }
}

/// The encoding that a byte order mark names.
pub fn marked_encoding(first: [Option<u8>; 3]) -> Option<&'static str> {
    match first {
        [Some(0xef), Some(0xbb), Some(0xbf)] => Some("utf-8"),
        [Some(0xfe), Some(0xff), _] => Some("utf-16be"),
        [Some(0xff), Some(0xfe), _] => Some("utf-16le"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn states_and_what_they_allow() {
        for state in UNSENT..=DONE {
            let at = state as usize;
            for sent in [false, true] {
                let fires = [false, sent, true, true, false][at];
                assert_eq!(abort_fires(state, sent), fires);
                let open = [!sent, !sent, false, false, false][at];
                assert_eq!(credentials_allowed(state, sent), open);
                assert_eq!(unsent(state, sent), at == 1 && !sent);
            }
        }
    }
    #[test]
    fn synchronous_open_checks_both_options() {
        for timeout in [0, 1, u32::MAX] {
            for kind in Kind::ALL {
                assert!(open_allowed(true, timeout, kind));
                let allowed = timeout == 0 && kind == Kind::Unset;
                assert_eq!(open_allowed(false, timeout, kind), allowed);
            }
        }
    }
    #[test]
    fn methods_and_response_types() {
        for (name, result) in [
            ("", Method::Invalid),
            ("get", Method::Common),
            ("tRaCe", Method::Forbidden),
            ("pAtCh", Method::Other),
            ("GÉT", Method::Invalid),
            ("a b", Method::Invalid),
            ("!#$%&'*+-.^_`|~", Method::Other),
        ] {
            assert_eq!(method(&wide(name)), result);
        }
        assert_eq!(Kind::named(&wide("JSON")), None);
        assert_eq!(Kind::named(&wide("json")), Some(Kind::Json));
        assert_eq!(Kind::named(&[]), Some(Kind::Unset));
    }
    #[test]
    fn invalid_values_precede_ignored_headers() {
        for (name, value, result) in [
            ("Cookie", "x\ny", Header::Invalid),
            ("proxy-x", "\t abc\r\n", Header::Reserved),
            ("SEC-Fetch", "", Header::Reserved),
            ("X", "\0", Header::Invalid),
            ("", "y", Header::Invalid),
            ("X", "\r\nvalue\t", Header::Author),
            ("x", " ", Header::Author),
        ] {
            assert_eq!(header(&wide(name), &wide(value)), result);
        }
    }
    #[test]
    fn byte_order_marks() {
        let mark = |a, b, c| marked_encoding([Some(a), Some(b), c]);
        assert_eq!(mark(0xef, 0xbb, Some(0xbf)), Some("utf-8"));
        assert_eq!(mark(0xef, 0xbb, Some(0)), None);
        assert_eq!(mark(0xfe, 0xff, None), Some("utf-16be"));
        assert_eq!(mark(0xff, 0xfe, Some(0)), Some("utf-16le"));
    }
}

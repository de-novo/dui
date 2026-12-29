//! Request evidence uses the original string, but decodes a byte view like
//! TextDecoder. The host supplies only the visible range of each view.
use std::borrow::Cow;

#[derive(Debug, PartialEq)]
pub enum Input<'a> {
    Absent,
    String(&'a [u16]),
    Bytes(&'a [u8]),
    Unsupported,
}

#[derive(Debug, PartialEq)]
pub enum Evidence<'a> {
    Absent,
    Text(Cow<'a, [u16]>),
    Unsupported,
    OverLimit,
}

impl Evidence<'_> {
    pub fn status(&self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Text(_) => "text",
            Self::Unsupported => "unsupported-body",
            Self::OverLimit => "body-over-limit",
        }
    }
}

// Buffer.byteLength counts isolated surrogates as replacement characters,
// without changing what a later JSON.parse receives. Stop at the first excess.
fn fits(units: &[u16], mut remaining: usize) -> bool {
    units.len() <= remaining
        && char::decode_utf16(units.iter().copied()).all(|point| {
            let bytes = point.unwrap_or(char::REPLACEMENT_CHARACTER).len_utf8();
            let Some(rest) = remaining.checked_sub(bytes) else {
                return false;
            };
            remaining = rest;
            true
        })
}

pub fn evidence(input: Input<'_>, byte_limit: usize) -> Evidence<'_> {
    match input {
        Input::Absent => Evidence::Absent,
        Input::Unsupported => Evidence::Unsupported,
        Input::String(text) if fits(text, byte_limit) => Evidence::Text(Cow::Borrowed(text)),
        Input::Bytes(bytes) if bytes.len() <= byte_limit => {
            // The input budget includes the first BOM. Only that one is consumed.
            let data = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            let decoded = String::from_utf8_lossy(data);
            Evidence::Text(Cow::Owned(decoded.encode_utf16().collect()))
        }
        Input::String(_) | Input::Bytes(_) => Evidence::OverLimit,
    }
}

/// Extract a Request clone only for an unsupported inherited body. A caller
/// with an explicit null body has overridden the Request just as a string does.
pub fn fetch_evidence<'a>(
    input: Input<'a>,
    own_body: bool,
    byte_limit: usize,
    clone_text: impl FnOnce() -> Option<Vec<u16>>,
) -> Evidence<'a> {
    let initial = evidence(input, byte_limit);
    if own_body || initial != Evidence::Unsupported {
        return initial;
    }
    match clone_text() {
        None => Evidence::Unsupported,
        Some(text) if fits(&text, byte_limit) => Evidence::Text(Cow::Owned(text)),
        Some(_) => Evidence::OverLimit,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Headers {
    Undefined,
    Null,
    Empty,
    Present,
    Unreadable,
}

/// Header normalization can run user code. Never inspect the original
/// Request when the init dictionary supplies a replacement.
pub fn author_headers(init: Headers, inherited: impl FnOnce() -> Headers) -> bool {
    let source = if init == Headers::Undefined {
        inherited()
    } else {
        init
    };
    matches!(source, Headers::Present | Headers::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn budget_counts_utf8_without_normalizing_page_strings() {
        for (text, bytes) in [
            (units("a"), 1),
            (units("é"), 2),
            (units("漢"), 3),
            (units("🌱"), 4),
            (vec![0xd800], 3),
            (vec![0xdc00], 3),
            (vec![0xd800, 0xd800, 0xdc00], 7),
            (units("\u{feff}x"), 4),
        ] {
            assert_eq!(
                evidence(Input::String(&text), bytes),
                Evidence::Text(Cow::Borrowed(&text))
            );
            assert_eq!(
                evidence(Input::String(&text), bytes - 1).status(),
                "body-over-limit"
            );
        }
    }

    #[test]
    fn decoder_respects_view_boundaries_bom_and_partial_sequences() {
        let bytes = b"x\xef\xbb\xbf\xef\xbb\xbfA\xf0\x9fy";
        let view = &bytes[1..bytes.len() - 1];
        assert_eq!(
            evidence(Input::Bytes(view), view.len()),
            Evidence::Text(Cow::Owned(units("\u{feff}A�")))
        );
        assert_eq!(
            evidence(Input::Bytes(view), view.len() - 1),
            Evidence::OverLimit
        );
        assert_eq!(
            evidence(Input::Bytes(b"\xff\x80"), 2),
            Evidence::Text(Cow::Owned(units("��")))
        );
        assert_eq!(evidence(Input::Bytes(&[]), 0).status(), "text");
        assert_eq!(evidence(Input::Absent, 0).status(), "absent");
    }

    #[test]
    fn only_an_inherited_unsupported_body_can_be_retried() {
        for (input, own, status) in [
            (Input::Absent, false, "absent"),
            (Input::Absent, true, "absent"),
            (Input::Unsupported, true, "unsupported-body"),
            (Input::String(&[]), false, "text"),
            (Input::Bytes(b"ab"), false, "body-over-limit"),
        ] {
            assert_eq!(
                fetch_evidence(input, own, 1, || panic!("unexpected clone")).status(),
                status
            );
        }
        for (clone, status) in [
            (None, "unsupported-body"),
            (Some(units("a")), "text"),
            (Some(units("é")), "body-over-limit"),
        ] {
            assert_eq!(
                fetch_evidence(Input::Unsupported, false, 1, || clone).status(),
                status
            );
        }
    }

    #[test]
    fn replacement_headers_are_lazy_and_read_errors_preclude_replay() {
        for (source, expected) in [
            (Headers::Null, false),
            (Headers::Empty, false),
            (Headers::Present, true),
            (Headers::Unreadable, true),
        ] {
            assert_eq!(
                author_headers(source, || panic!("inherited getter")),
                expected
            );
            assert_eq!(author_headers(Headers::Undefined, || source), expected);
        }
        assert!(!author_headers(Headers::Undefined, || Headers::Undefined));
    }
}

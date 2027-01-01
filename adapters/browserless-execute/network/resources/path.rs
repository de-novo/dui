//! The file path that an address names below a root.
use std::borrow::Cow;

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Decode exactly once, like decodeURIComponent. A result is a candidate
/// for the host's normalization and root checks, never a filesystem grant.
pub fn relative_path(pathname: &str) -> Option<Cow<'_, str>> {
    if pathname.contains('\0') {
        return None;
    }
    let raw = pathname.trim_start_matches('/');
    if !raw.contains('%') {
        return Some(Cow::Borrowed(raw));
    }
    let mut input = raw.bytes();
    let mut output = Vec::with_capacity(raw.len());
    while let Some(byte) = input.next() {
        let byte = if byte == b'%' {
            hex(input.next()?)? * 16 + hex(input.next()?)?
        } else {
            byte
        };
        if byte == 0 {
            return None;
        }
        if byte != b'/' || !output.is_empty() {
            output.push(byte);
        }
    }
    String::from_utf8(output).ok().map(Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percent_decoding_preserves_url_path_semantics() {
        for (path, expected) in [
            ("/", ""),
            ("///a+b", "a+b"),
            ("/%2F//%2fabc/", "abc/"),
            ("/%25ff", "%ff"),
            ("/a%3Fb%23c", "a?b#c"),
            ("/%ED%95%9C/%e2%82%ac", "한/€"),
            ("/a%2Fb", "a/b"),
            ("/café/%20", "café/ "),
        ] {
            assert_eq!(relative_path(path).as_deref(), Some(expected), "{path}");
        }
        for bad in [
            "\0",
            "/%00",
            "/%",
            "/%1",
            "/%zz",
            "/%C0%80",
            "/%ED%A0%80",
            "/%F4%90%80%80",
            "/%c2",
        ] {
            assert_eq!(relative_path(bad), None, "{bad:?}");
        }
    }
}

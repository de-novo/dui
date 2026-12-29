//! Address comparisons use canonical URL hostnames. Only the literal
//! localhost name takes the pinned address of the document.
use std::{borrow::Cow, net::IpAddr};

fn address<'a>(hostname: &'a str, pin: Option<&'a str>) -> &'a str {
    if hostname == "localhost" {
        return pin.unwrap_or(hostname);
    }
    let host = hostname.strip_prefix('[').unwrap_or(hostname);
    host.strip_suffix(']').unwrap_or(host)
}

pub fn same_address(one: &str, other: &str, pin: Option<&str>) -> bool {
    address(one, pin) == address(other, pin)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lookup {
    pub address: IpAddr,
    pub family: u8,
    pub all: bool,
}

/// None leaves resolution with the host. The caller owns callback dispatch.
pub fn lookup(host: &str, pin: Option<IpAddr>, all: bool) -> Option<Lookup> {
    if host != "localhost" {
        return None;
    }
    let address = pin?;
    Some(Lookup {
        address,
        family: if address.is_ipv6() { 6 } else { 4 },
        all,
    })
}

pub fn without_fragment(href: &str) -> &str {
    href.split_once('#').map_or(href, |(url, _)| url)
}

pub fn recorded_key<'a>(protocol: &str, href: &'a str) -> Option<&'a str> {
    (protocol != "blob:").then(|| without_fragment(href))
}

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
    fn localhost_tracks_only_the_selected_address() {
        for (pin, other, family) in [("::1", "127.0.0.1", 6), ("127.0.0.1", "[::1]", 4)] {
            let ip = pin.parse().expect("loopback");
            assert!(same_address("localhost", pin, Some(pin)));
            assert!(!same_address("localhost", other, Some(pin)));
            for all in [false, true] {
                assert_eq!(
                    lookup("localhost", Some(ip), all),
                    Some(Lookup {
                        address: ip,
                        family,
                        all
                    })
                );
                assert_eq!(lookup(other, Some(ip), all), None);
            }
        }
        assert!(same_address("[::1]", "::1", None));
        assert!(!same_address("localhost", "::1", None));
        assert_eq!(lookup("localhost", None, true), None);
    }

    #[test]
    fn fragments_do_not_identify_recordings_and_blobs_never_replay() {
        assert_eq!(
            recorded_key("https:", "https://a.test/?v=%23#x#y"),
            Some("https://a.test/?v=%23")
        );
        assert_eq!(recorded_key("blob:", "blob:https://a.test/id"), None);
        assert_eq!(without_fragment("data:,abc#"), "data:,abc");
    }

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

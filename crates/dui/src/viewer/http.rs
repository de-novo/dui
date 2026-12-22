//! Reads HTTP requests and writes responses, compressed when the client accepts that.

use std::{collections::BTreeMap, io::Write, net::TcpStream};

pub(super) fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub(super) fn parse_query(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

pub(super) fn is_same_origin(headers: &BTreeMap<String, String>) -> bool {
    let Some(origin) = headers.get("origin") else {
        return true;
    };
    let Some(host) = headers.get("host") else {
        return false;
    };
    origin == &format!("http://{host}")
}

const GZIP_MIN_BYTES: usize = 512;

fn parse_q_value<'a>(params: impl Iterator<Item = &'a str>) -> Option<f64> {
    let mut weight = 1.0;
    for param in params {
        let Some((key, val)) = param.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("q") {
            let parsed = val.trim().parse::<f64>().ok()?;
            if !parsed.is_finite() || !(0.0..=1.0).contains(&parsed) {
                return None;
            }
            weight = parsed;
        }
    }
    Some(weight)
}

pub(super) fn accepts_gzip(headers: &BTreeMap<String, String>) -> bool {
    let Some(header) = headers.get("accept-encoding") else {
        return false;
    };
    let mut gzip_q: Option<f64> = None;
    let mut wildcard_q: Option<f64> = None;
    for item in header.split(',') {
        let mut parts = item.split(';');
        let Some(coding) = parts.next().map(str::trim).filter(|c| !c.is_empty()) else {
            continue;
        };
        let q = parse_q_value(parts).unwrap_or(0.0);
        if coding.eq_ignore_ascii_case("gzip") || coding.eq_ignore_ascii_case("x-gzip") {
            gzip_q = Some(gzip_q.map_or(q, |prev| prev.max(q)));
        } else if coding == "*" {
            wildcard_q = Some(wildcard_q.map_or(q, |prev| prev.max(q)));
        }
    }
    gzip_q.or(wildcard_q).is_some_and(|q| q > 0.0)
}

fn is_compressible_content_type(content_type: &str) -> bool {
    let media = content_type
        .split(';')
        .next()
        .map(str::trim)
        .unwrap_or_default();
    media.eq_ignore_ascii_case("application/json")
        || media.eq_ignore_ascii_case("text/html")
        || media.eq_ignore_ascii_case("application/javascript")
        || media.eq_ignore_ascii_case("text/javascript")
        || media.eq_ignore_ascii_case("text/css")
        || media.eq_ignore_ascii_case("application/wasm")
        || media.eq_ignore_ascii_case("image/svg+xml")
}

pub(super) fn gzip_compress(body: &[u8]) -> Option<Vec<u8>> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(body).ok()?;
    let compressed = encoder.finish().ok()?;
    (compressed.len() < body.len()).then_some(compressed)
}

pub(super) struct Responder<'a> {
    pub(super) stream: &'a mut TcpStream,
    pub(super) accept_gzip: bool,
}

impl<'a> Responder<'a> {
    pub(super) fn send(
        &mut self,
        status: u16,
        content_type: &str,
        cache_control: &str,
        body: &[u8],
    ) {
        self.send_with(status, content_type, cache_control, "", body);
    }

    pub(super) fn send_with(
        &mut self,
        status: u16,
        content_type: &str,
        cache_control: &str,
        extra_headers: &str,
        body: &[u8],
    ) {
        send_response_with(
            self.stream,
            self.accept_gzip,
            status,
            content_type,
            cache_control,
            extra_headers,
            body,
        );
    }

    pub(super) fn json(&mut self, status: u16, body: &impl serde::Serialize) {
        let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
        self.send(
            status,
            "application/json; charset=utf-8",
            "no-store",
            &bytes,
        );
    }
}

fn send_response_with(
    stream: &mut TcpStream,
    accept_gzip: bool,
    status: u16,
    content_type: &str,
    cache_control: &str,
    extra_headers: &str,
    body: &[u8],
) {
    let reason = match status {
        200 => "OK",
        307 => "Temporary Redirect",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let compressible = is_compressible_content_type(content_type) && body.len() >= GZIP_MIN_BYTES;
    let compressed = (compressible && accept_gzip)
        .then(|| gzip_compress(body))
        .flatten();
    let (encoding_headers, payload): (&str, &[u8]) = match compressed.as_deref() {
        Some(gz) => ("Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n", gz),
        None if compressible => ("Vary: Accept-Encoding\r\n", body),
        None => ("", body),
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\n{encoding_headers}{extra_headers}Connection: close\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(payload);
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::accepts_gzip;
    use std::collections::BTreeMap;

    #[test]
    fn accept_encoding_negotiation_handles_q_values_and_wildcards() {
        let check = |value: Option<&str>| {
            let mut headers = BTreeMap::new();
            if let Some(v) = value {
                headers.insert("accept-encoding".to_owned(), v.to_owned());
            }
            accepts_gzip(&headers)
        };
        assert!(!check(None));
        assert!(!check(Some("")));
        assert!(!check(Some("deflate, br")));
        assert!(check(Some("gzip")));
        assert!(check(Some("GZIP, deflate, br")));
        assert!(check(Some("x-gzip")));
        assert!(check(Some("br, gzip;q=0.5")));
        assert!(!check(Some("gzip;q=0")));
        assert!(!check(Some("gzip; q=0.000")));
        assert!(!check(Some("gzip;q=0, *;q=1")));
        assert!(check(Some("*")));
        assert!(check(Some("*;q=0.8")));
        assert!(!check(Some("*;q=0")));
        assert!(!check(Some("gzip;q=1.5")));
        assert!(!check(Some("gzip;q=abc")));
    }
}

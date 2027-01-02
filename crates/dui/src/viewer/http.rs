//! Reads HTTP requests and writes responses, compressed when the client accepts that.

use crate::Reply;
use serde_json::json;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    io::{BufRead, Read, Write},
    net::{SocketAddr, TcpStream},
};

fn percent_decode(raw: &str) -> String {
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

fn parse_query(raw: &str) -> BTreeMap<String, String> {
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

fn is_same_origin(headers: &BTreeMap<String, String>) -> bool {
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

/// One request, read completely.
pub(super) struct Request {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    /// A query value that is present and not empty.
    pub fn given(&self, name: &str) -> Option<&str> {
        self.query
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    pub fn require_same_origin(&self) -> Result<(), Response> {
        if is_same_origin(&self.headers) {
            Ok(())
        } else {
            Err(Response::error(403, "forbidden-origin"))
        }
    }

    /// Native clients send Host but no browser fetch metadata.
    pub fn require_local(&self, listener: Option<SocketAddr>) -> Result<(), Response> {
        let host = self.header("host").unwrap_or_default();
        let local = listener.is_some_and(|addr| {
            addr.ip().is_loopback()
                && (host == addr.to_string()
                    || host.eq_ignore_ascii_case(&format!("localhost:{}", addr.port())))
        });
        let cross_site = self
            .header("sec-fetch-site")
            .is_some_and(|site| site.eq_ignore_ascii_case("cross-site"));
        if !local || (cross_site && !self.allows_cross_site_get()) {
            return Err(Response::error(403, "forbidden-origin"));
        }
        Ok(())
    }

    fn allows_cross_site_get(&self) -> bool {
        if self.method != "GET" {
            return false;
        }
        match self.header("sec-fetch-dest") {
            Some("document") => {
                self.path == "/" && self.header("sec-fetch-mode") == Some("navigate")
            }
            // Sandboxed snapshots have an opaque origin even on this server.
            Some("image" | "font") => self.path.strip_prefix("/archive/").is_some_and(|member| {
                let (_, name) = super::run_list::split_run_key(member);
                crate::snapshot_assets::is_asset_name(name)
            }),
            _ => false,
        }
    }

    pub fn require_get(&self) -> Result<(), Response> {
        if self.method == "GET" {
            Ok(())
        } else {
            Err(Response::empty(405))
        }
    }
}

const MAX_BODY_BYTES: usize = 65536;

/// Reads the request line and headers. `None` when the client sent no complete request.
pub(super) fn read_request_head(reader: &mut impl BufRead) -> Option<Request> {
    let mut request_line = String::new();
    reader.read_line(&mut request_line).ok()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?;
    let (raw_path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    Some(Request {
        method,
        path: percent_decode(raw_path),
        query: parse_query(raw_query),
        headers: read_headers(reader)?,
        body: Vec::new(),
    })
}

fn read_headers(reader: &mut impl BufRead) -> Option<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            return Some(headers);
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        if name == "accept-encoding" {
            // Repeated fields form one list.
            headers
                .entry(name)
                .and_modify(|existing: &mut String| {
                    if !existing.is_empty() && !value.is_empty() {
                        existing.push_str(", ");
                    }
                    existing.push_str(value);
                })
                .or_insert_with(|| value.to_owned());
        } else {
            headers.insert(name, value.to_owned());
        }
    }
}

pub(super) fn read_body(
    reader: &mut impl Read,
    headers: &BTreeMap<String, String>,
) -> Result<Vec<u8>, Response> {
    let length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if length > MAX_BODY_BYTES {
        return Err(Response::error(413, "request-too-large"));
    }
    let mut body = vec![0u8; length];
    if length > 0 && reader.read_exact(&mut body).is_err() {
        return Err(Response::error(400, "incomplete-body"));
    }
    Ok(body)
}

/// Content under a name that never changes its bytes.
pub(super) const IMMUTABLE: &str = "public, max-age=31536000, immutable";
pub(super) const NO_STORE: &str = "no-store";
pub(super) const JSON: &str = "application/json; charset=utf-8";

pub(super) struct Response {
    status: u16,
    content_type: &'static str,
    cache_control: &'static str,
    extra_headers: String,
    body: Cow<'static, [u8]>,
}

impl Response {
    pub fn new(
        status: u16,
        content_type: &'static str,
        cache_control: &'static str,
        body: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        Self {
            status,
            content_type,
            cache_control,
            extra_headers: String::new(),
            body: body.into(),
        }
    }

    /// Adds complete header lines, each ending in CRLF.
    pub fn with_headers(mut self, lines: impl Into<String>) -> Self {
        self.extra_headers = lines.into();
        self
    }

    pub fn empty(status: u16) -> Self {
        Self::new(status, "text/plain", NO_STORE, &b""[..])
    }

    pub fn json(status: u16, body: &impl serde::Serialize) -> Self {
        let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
        Self::new(status, JSON, NO_STORE, bytes)
    }

    pub fn error(status: u16, reason: &str) -> Self {
        Self::json(status, &json!({"status": "error", "reason": reason}))
    }

    /// The server's shared state was left broken by a panic.
    pub fn state_unavailable() -> Self {
        Self::json(500, &json!({"status": "error"}))
    }

    /// A command's result: exit code 2 means the request was wrong.
    pub fn from_reply(reply: Reply) -> Self {
        match reply {
            Ok(body) => Self::json(200, &body),
            Err((code, body)) => Self::json(if code == 2 { 400 } else { 500 }, &body),
        }
    }

    pub fn write(&self, stream: &mut TcpStream, accept_gzip: bool) {
        let status = self.status;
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
        let compressible =
            is_compressible_content_type(self.content_type) && self.body.len() >= GZIP_MIN_BYTES;
        let compressed = (compressible && accept_gzip)
            .then(|| gzip_compress(&self.body))
            .flatten();
        let (encoding_headers, payload): (&str, &[u8]) = match compressed.as_deref() {
            Some(gz) => ("Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n", gz),
            None if compressible => ("Vary: Accept-Encoding\r\n", &self.body),
            None => ("", &self.body),
        };
        let header = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {}\r\n{encoding_headers}{}Connection: close\r\n\r\n",
            self.content_type,
            payload.len(),
            self.cache_control,
            self.extra_headers,
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(payload);
        let _ = stream.flush();
    }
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

//! Owns forwarding one page request to the live API.

use base64::{Engine, engine::general_purpose::STANDARD};
use dui_chromium::CdpWriter;
use serde_json::{Value, json};
use std::{io::Write, time::Duration};

/// How long the live API proxy waits for an upstream response.
const LIVE_PROXY_TIMEOUT: Duration = Duration::from_secs(10);

/// Request headers the proxy never forwards: hop-by-hop headers, the original Host, and
/// Accept-Encoding (the proxy returns bodies as received, so it asks for them uncompressed).
fn forwardable_request_header(name: &str) -> bool {
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "connection"
            | "keep-alive"
            | "content-length"
            | "transfer-encoding"
            | "accept-encoding"
            | "proxy-connection"
            | "upgrade"
    )
}

/// Status, headers and body of a live API response.
type LiveResponse = (u16, Vec<(String, String)>, Vec<u8>);

/// Send one request to the live API and return its status, headers and body. Runs on a
/// worker thread, so a slow endpoint never blocks the capture loop.
fn forward_live_http(
    target_url: &str,
    method: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> std::result::Result<LiveResponse, String> {
    let stripped = target_url
        .strip_prefix("http://")
        .ok_or("live API proxy currently requires an http:// loopback or local URL")?;
    let (authority, path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, "/"),
    };
    let addr = if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:80")
    };
    let timed_out = |e: &std::io::Error| {
        if matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ) {
            format!(
                "timed out after {} s waiting for {method} {target_url}",
                LIVE_PROXY_TIMEOUT.as_secs()
            )
        } else {
            format!("{method} {target_url}: {e}")
        }
    };
    let mut stream = std::net::TcpStream::connect(&addr).map_err(|e| timed_out(&e))?;
    stream
        .set_read_timeout(Some(LIVE_PROXY_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(LIVE_PROXY_TIMEOUT)))
        .map_err(|e| timed_out(&e))?;
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n");
    for (k, v) in headers {
        if forwardable_request_header(k) {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    if let Some(body) = body {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    let mut raw = Vec::new();
    stream
        .write_all(req.as_bytes())
        .and_then(|()| stream.write_all(body.unwrap_or_default()))
        .and_then(|()| stream.flush())
        .and_then(|()| std::io::Read::read_to_end(&mut stream, &mut raw).map(|_| ()))
        .map_err(|e| timed_out(&e))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| format!("{method} {target_url}: malformed HTTP response"))?;
    let header_text = String::from_utf8_lossy(&raw[..split]);
    let mut body = raw[split + 4..].to_vec();
    let mut lines = header_text.lines();
    let status_line = lines.next().unwrap_or("HTTP/1.1 502 Bad Gateway");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(502);
    let mut response_headers = Vec::new();
    let mut is_chunked = false;
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            let (name, val) = (name.trim(), val.trim());
            match name.to_ascii_lowercase().as_str() {
                "transfer-encoding" => is_chunked |= val.to_ascii_lowercase().contains("chunked"),
                "content-length" | "connection" | "keep-alive" => {}
                _ => response_headers.push((name.to_owned(), val.to_owned())),
            }
        }
    }
    if is_chunked {
        body = decode_chunked(&body);
    }
    Ok((status, response_headers, body))
}

/// A paused page request on its way to the live API.
pub(super) struct LiveRequest {
    session: Option<String>,
    request_id: Value,
    target_url: String,
    http_method: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
}

impl LiveRequest {
    pub(super) fn from_paused(
        session: Option<&str>,
        paused: &Value,
        target_url: String,
        headers: Vec<(String, String)>,
    ) -> Self {
        let request = &paused["request"];
        let body = request["postDataEntries"]
            .as_array()
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| STANDARD.decode(entry["bytes"].as_str()?).ok())
                    .flatten()
                    .collect()
            })
            .or_else(|| Some(request["postData"].as_str()?.as_bytes().to_vec()));
        Self {
            session: session.map(str::to_owned),
            request_id: paused["requestId"].clone(),
            target_url,
            http_method: request["method"].as_str().unwrap_or("GET").to_owned(),
            headers,
            body,
        }
    }

    /// Sends the request, answers the page with the outcome and returns the status or failure.
    pub(super) fn answer(self, cdp: &CdpWriter) -> std::result::Result<u16, String> {
        let outcome = forward_live_http(
            &self.target_url,
            &self.http_method,
            &self.headers,
            self.body.as_deref(),
        );
        let (command, reply) = match &outcome {
            Ok((status, headers, body)) => (
                "Fetch.fulfillRequest",
                json!({
                    "requestId": self.request_id,
                    "responseCode": status,
                    "responseHeaders": headers
                        .iter()
                        .map(|(name, value)| json!({"name": name, "value": value}))
                        .collect::<Vec<_>>(),
                    "body": STANDARD.encode(body),
                }),
            ),
            Err(reason) => (
                "Fetch.failRequest",
                json!({
                    "requestId": self.request_id,
                    "errorReason": if reason.starts_with("timed out") { "TimedOut" } else { "ConnectionFailed" },
                }),
            ),
        };
        let _ = cdp.send(self.session.as_deref(), command, reply);
        outcome.map(|(status, _, _)| status)
    }
}

/// A finished live proxy request: the visit it belongs to, its page URL, and its status or
/// failure.
pub(super) struct ProxyDone {
    pub(super) visit: u64,
    pub(super) url: String,
    pub(super) record_api_error: bool,
    pub(super) outcome: std::result::Result<u16, String>,
}

fn decode_chunked(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < input.len() {
        let Some(crlf) = input[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&input[pos..pos + crlf]);
        let hex_part = size_str.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(hex_part, 16) else {
            break;
        };
        pos += crlf + 2;
        if len == 0 || pos + len > input.len() {
            break;
        }
        out.extend_from_slice(&input[pos..pos + len]);
        pos += len;
        if input[pos..].starts_with(b"\r\n") {
            pos += 2;
        }
    }
    out
}

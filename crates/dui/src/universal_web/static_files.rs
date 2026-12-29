//! File lookup and response handling for loopback previews of a built directory.
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Component, Path, PathBuf},
    time::Duration,
};
fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs" | "cjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("wasm") => "application/wasm",
        Some("txt" | "csv") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex_str, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn resolve_static_file(
    root: &Path,
    raw_target: &str,
    spa_fallback: bool,
) -> Option<PathBuf> {
    let path_only = raw_target.split(['?', '#']).next().unwrap_or("/");
    let decoded = percent_decode(path_only);
    let trimmed = decoded.trim_start_matches('/');
    let rel = Path::new(trimmed);
    for comp in rel.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return None;
        }
    }
    let mut candidates = Vec::new();
    if trimmed.is_empty() {
        candidates.push(root.join("index.html"));
    } else {
        let direct = root.join(rel);
        candidates.push(direct.clone());
        candidates.push(direct.join("index.html"));
        if rel.extension().is_none() {
            candidates.push(root.join(format!("{trimmed}.html")));
        }
    }
    if spa_fallback {
        candidates.push(root.join("index.html"));
    }
    for candidate in candidates {
        if candidate.is_file()
            && let Ok(canonical) = candidate.canonicalize()
            && canonical.starts_with(root)
        {
            return Some(canonical);
        }
    }
    None
}

/// A request to a directory that the user names, with clean URLs.
pub(crate) fn directory_file(
    root: &Path,
    spa_fallback: bool,
    method: &str,
    target: &str,
) -> Result<PathBuf, &'static str> {
    if method != "GET" && method != "HEAD" {
        return Err("405 Method Not Allowed");
    }
    resolve_static_file(root, target, spa_fallback).ok_or("404 Not Found")
}

/// Answer one request. `find` maps the method, the target and whether the client accepts HTML to
/// a file, or to the status line that refuses the request.
pub(crate) fn serve_connection(
    mut stream: TcpStream,
    find: impl FnOnce(&str, &str, bool) -> Result<PathBuf, &'static str>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(clone) => clone,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.trim().is_empty() {
        return;
    }
    // The rest of the request is read too: closing with unread bytes resets the
    // connection, and the client can lose the response.
    let mut accepts_html = false;
    let mut length = 0;
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line.trim_end() != "" {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("accept") {
                accepts_html = value.contains("text/html");
            } else if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        line.clear();
    }
    let _ = std::io::copy(&mut reader.take(length), &mut std::io::sink());
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    match find(method, target, accepts_html) {
        Ok(file) => match fs::read(&file) {
            Ok(body) => {
                let ctype = content_type_for(&file);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                if method != "HEAD" {
                    let _ = stream.write_all(&body);
                }
            }
            Err(_) => {
                let _ = stream.write_all(
                    b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        },
        Err(status) => {
            let body = &status.as_bytes()[4..];
            let header = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            if method != "HEAD" {
                let _ = stream.write_all(body);
            }
        }
    }
}

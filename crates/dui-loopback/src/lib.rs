//! The HTTP client for servers on this computer. It asks nobody else: the address is always the
//! loopback one, and a redirect to another origin is an error.

use std::{
    io::{Error, ErrorKind, Read as _, Write as _},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    time::Duration,
};

const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
const REDIRECTS: usize = 5;
const ATTEMPTS: usize = 4;

type Headers = Vec<(String, String)>;

/// A successful answer.
pub struct Answer {
    /// The path that answered, after redirects.
    pub path: String,
    /// The type of the body without its parameters, in lowercase; empty when the server names none.
    pub kind: String,
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub enum Failure {
    /// The server answered, but not with a success.
    Refused(String),
    /// No server, or no HTTP.
    Unreachable(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(reason) | Self::Unreachable(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for Failure {}

/// What the server at `port` answers for `path`, loaded as `destination` (Fetch standard).
pub fn get(port: u16, path: &str, destination: &str) -> Result<Answer, Failure> {
    let mut path = path.to_owned();
    for _ in 0..REDIRECTS {
        let (status, headers, body) = request(port, &path, destination)
            .map_err(|error| Failure::Unreachable(error.to_string()))?;
        if (300..400).contains(&status)
            && let Some(location) = header(&headers, "location")
        {
            path = same_origin(port, location).ok_or_else(|| {
                Failure::Refused(format!("{path} redirects to another origin: {location}"))
            })?;
            continue;
        }
        return if (200..300).contains(&status) {
            let kind = header(&headers, "content-type").unwrap_or_default();
            let kind = kind.split(';').next().unwrap_or_default();
            let kind = kind.trim().to_ascii_lowercase();
            Ok(Answer { path, kind, body })
        } else {
            Err(Failure::Refused(format!("{path} answered {status}")))
        };
    }
    Err(Failure::Refused(format!(
        "{path} redirects more than five times"
    )))
}

fn same_origin(port: u16, location: &str) -> Option<String> {
    let path = ["127.0.0.1", "localhost"]
        .iter()
        .find_map(|host| location.strip_prefix(&format!("http://{host}:{port}")))
        .unwrap_or(location);
    path.starts_with('/').then(|| path.to_owned())
}

fn header<'h>(headers: &'h [(String, String)], name: &str) -> Option<&'h str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// One request, tried again when the server resets the connection.
fn request(port: u16, path: &str, destination: &str) -> std::io::Result<(u16, Headers, Vec<u8>)> {
    let mut attempt = 1;
    loop {
        match request_once(port, path, destination) {
            Err(error)
                if attempt < ATTEMPTS
                    && matches!(
                        error.kind(),
                        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                    ) =>
            {
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// Servers that listen on `localhost` may have only one of its two addresses.
fn connect(port: u16) -> std::io::Result<TcpStream> {
    TcpStream::connect(
        &[
            SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
        ][..],
    )
}

fn accept(destination: &str) -> &'static str {
    match destination {
        "document" => "text/html,application/xhtml+xml",
        "style" => "text/css,*/*;q=0.1",
        "image" => "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
        _ => "*/*",
    }
}

fn request_once(
    port: u16,
    path: &str,
    destination: &str,
) -> std::io::Result<(u16, Headers, Vec<u8>)> {
    let mut stream = connect(port)?;
    stream.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    // In one piece: a write for each part of the text would be a packet for each.
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nAccept: {}\r\nSec-Fetch-Dest: {destination}\r\nAccept-Encoding: identity\r\nUser-Agent: dui\r\nConnection: close\r\n\r\n",
        accept(destination)
    );
    stream.write_all(request.as_bytes())?;
    // Read until the response is complete, not until the server closes: a server may keep the
    // connection open despite `Connection: close`.
    let mut raw = Vec::new();
    let mut buffer = [0u8; 16 * 1024];
    let mut head: Option<Head> = None;
    while !head.as_ref().is_some_and(|head| head.is_complete(&raw)) {
        let length = stream.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        raw.extend_from_slice(&buffer[..length]);
        if head.is_none() {
            head = Head::read(&raw)?;
        }
    }
    head.ok_or_else(|| invalid("incomplete HTTP response"))?
        .body(&raw)
}

fn invalid(reason: &str) -> Error {
    Error::new(ErrorKind::InvalidData, reason)
}

struct Head {
    status: u16,
    headers: Headers,
    /// Where the body starts.
    start: usize,
}

impl Head {
    /// The status and the headers, once all of them have arrived.
    fn read(raw: &[u8]) -> std::io::Result<Option<Self>> {
        let Some(split) = raw.windows(4).position(|window| window == b"\r\n\r\n") else {
            return Ok(None);
        };
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse().ok())
            .ok_or_else(|| invalid("invalid HTTP status line"))?;
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
            .collect();
        Ok(Some(Self {
            status,
            headers,
            start: split + 4,
        }))
    }

    fn is_chunked(&self) -> bool {
        header(&self.headers, "transfer-encoding")
            .is_some_and(|value| value.eq_ignore_ascii_case("chunked"))
    }

    fn length(&self) -> Option<usize> {
        header(&self.headers, "content-length").and_then(|value| value.parse().ok())
    }

    fn is_complete(&self, raw: &[u8]) -> bool {
        let body = &raw[self.start..];
        if self.is_chunked() {
            body.ends_with(b"0\r\n\r\n")
        } else if let Some(length) = self.length() {
            body.len() >= length
        } else {
            (100..200).contains(&self.status) || matches!(self.status, 204 | 304)
        }
    }

    fn body(self, raw: &[u8]) -> std::io::Result<(u16, Headers, Vec<u8>)> {
        let mut body = raw[self.start..].to_vec();
        if self.is_chunked() {
            body = dechunk(&body)?;
        } else if let Some(length) = self.length() {
            body.truncate(length);
        }
        Ok((self.status, self.headers, body))
    }
}

fn dechunk(mut body: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line = body
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| invalid("invalid chunk"))?;
        let size = String::from_utf8_lossy(&body[..line]);
        let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| invalid("invalid chunk size"))?;
        body = &body[line + 2..];
        if size == 0 {
            return Ok(out);
        }
        out.extend_from_slice(body.get(..size).ok_or_else(|| invalid("truncated chunk"))?);
        body = body.get(size + 2..).unwrap_or_default();
    }
}

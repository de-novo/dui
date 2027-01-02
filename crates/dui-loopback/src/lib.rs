//! The HTTP client for servers on this computer. It asks nobody else: the address is always the
//! loopback one, and a redirect to another origin is an error.

#![deny(clippy::wildcard_enum_match_arm)]

#[cfg(all(test, unix))]
mod held_port;
mod server;

pub use server::Server;
use std::{
    io::{Error, ErrorKind, Read as _, Write as _},
    net::TcpStream,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
/// How often an idle document read notices the viewer has moved on.
const CANCELLATION_CHECK: Duration = Duration::from_millis(100);
const REDIRECTS: usize = 5;
const ATTEMPTS: usize = 4;

type Headers = Vec<(String, String)>;

/// A successful answer, or the page of [`get_page`].
pub struct Answer {
    pub status: u16,
    /// The path that answered, after redirects.
    pub path: String,
    /// The type of the body without its parameters, in lowercase; empty when the server names none.
    pub kind: String,
    /// The `Date` header as the server wrote it.
    pub date: Option<String>,
    pub body: Vec<u8>,
}

impl Answer {
    fn refusal(&self) -> Failure {
        Failure::Refused(format!("{} answered {}", self.path, self.status))
    }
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

/// What `server` answers for `path`, loaded as `destination` (Fetch standard).
pub fn get(server: Server, path: &str, destination: &str) -> Result<Answer, Failure> {
    get_with_limits(server, path, destination, None)
}

/// Optional absolute limits shared by the requests in a bounded operation.
/// A slow stream, reconnect or redirect must not restart the deadline.
#[derive(Clone, Copy)]
pub struct Limits {
    pub deadline: Instant,
    /// Maximum response size on the wire, including the HTTP headers.
    pub max_bytes: usize,
}

fn remaining(deadline: Instant) -> std::io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| Error::new(ErrorKind::TimedOut, "local server deadline reached"))
}

/// Read one local resource under the caller's time and space constraints.
pub fn get_with_limits(
    server: Server,
    path: &str,
    destination: &str,
    limits: Option<Limits>,
) -> Result<Answer, Failure> {
    get_with_cancellation(server, path, destination, limits, None)
}

/// As `get_with_limits`, but abandon the connection if this load is superseded.
/// A short wait for cancellation never restarts a request or its deadline.
pub fn get_with_cancellation(
    server: Server,
    path: &str,
    destination: &str,
    limits: Option<Limits>,
    cancel: Option<&AtomicBool>,
) -> Result<Answer, Failure> {
    answer(server, path, destination, limits, cancel).and_then(|answer| {
        if (200..300).contains(&answer.status) {
            Ok(answer)
        } else {
            Err(answer.refusal())
        }
    })
}

/// The page that a browser shows for `path`: also the one that says that the server has no such
/// page, status 404 with HTML.
pub fn get_page(
    server: Server,
    path: &str,
    cancel: Option<&AtomicBool>,
) -> Result<Answer, Failure> {
    let answer = answer(server, path, "document", None, cancel)?;
    let is_page = match answer.status {
        200..300 => true,
        404 => answer.kind == "text/html" && !answer.body.trim_ascii().is_empty(),
        _ => false,
    };
    if is_page {
        Ok(answer)
    } else {
        Err(answer.refusal())
    }
}

/// The last answer after redirects, whatever its status.
fn answer(
    server: Server,
    path: &str,
    destination: &str,
    limits: Option<Limits>,
    cancel: Option<&AtomicBool>,
) -> Result<Answer, Failure> {
    let mut path = path.to_owned();
    for _ in 0..REDIRECTS {
        let (status, headers, body) = request(server, &path, destination, limits, cancel)
            .map_err(|error| Failure::Unreachable(error.to_string()))?;
        if (300..400).contains(&status)
            && let Some(location) = header(&headers, "location")
        {
            path = server.path_of(location).ok_or_else(|| {
                Failure::Refused(format!("{path} redirects to another origin: {location}"))
            })?;
            continue;
        }
        let kind = header(&headers, "content-type").unwrap_or_default();
        let kind = kind.split(';').next().unwrap_or_default();
        let kind = kind.trim().to_ascii_lowercase();
        return Ok(Answer {
            status,
            path,
            kind,
            date: header(&headers, "date").map(str::to_owned),
            body,
        });
    }
    Err(Failure::Refused(format!(
        "{path} redirects more than five times"
    )))
}

fn header<'h>(headers: &'h [(String, String)], name: &str) -> Option<&'h str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// One request, tried again when the server resets the connection.
fn request(
    server: Server,
    path: &str,
    destination: &str,
    limits: Option<Limits>,
    cancel: Option<&AtomicBool>,
) -> std::io::Result<(u16, Headers, Vec<u8>)> {
    let mut attempt = 1;
    loop {
        check_cancelled(cancel)?;
        match request_once(server, path, destination, limits, cancel) {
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

fn accept(destination: &str) -> &'static str {
    match destination {
        "document" => "text/html,application/xhtml+xml",
        "style" => "text/css,*/*;q=0.1",
        "image" => "image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
        _ => "*/*",
    }
}

fn request_once(
    server: Server,
    path: &str,
    destination: &str,
    limits: Option<Limits>,
    cancel: Option<&AtomicBool>,
) -> std::io::Result<(u16, Headers, Vec<u8>)> {
    let mut stream = server.connect(limits.map(|l| l.deadline))?;
    check_cancelled(cancel)?;
    if let Some(limits) = limits {
        stream.set_write_timeout(Some(remaining(limits.deadline)?))?;
    } else if cancel.is_none() {
        stream.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    }
    // In one piece: a write for each part of the text would be a packet for each.
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {server}\r\nAccept: {}\r\nSec-Fetch-Dest: {destination}\r\nAccept-Encoding: identity\r\nUser-Agent: dui\r\nConnection: close\r\n\r\n",
        accept(destination)
    );
    stream.write_all(request.as_bytes())?;
    // Read until the response is complete, not until the server closes: a server may keep the
    // connection open despite `Connection: close`.
    let mut raw = Vec::new();
    let mut buffer = [0u8; 16 * 1024];
    let mut head: Option<Head> = None;
    while !head.as_ref().is_some_and(|head| head.is_complete(&raw)) {
        let length = read_response(&mut stream, &mut buffer, limits, cancel)?;
        if length == 0 {
            if limits.is_some()
                && head
                    .as_ref()
                    .is_some_and(|h| h.is_chunked() || h.length().is_some())
            {
                return Err(invalid("incomplete bounded response"));
            }
            break;
        }
        if limits.is_some_and(|l| raw.len().saturating_add(length) > l.max_bytes) {
            return Err(invalid("local server response exceeds byte limit"));
        }
        raw.extend_from_slice(&buffer[..length]);
        if head.is_none() {
            head = Head::read(&raw)?;
        }
    }
    head.ok_or_else(|| invalid("incomplete HTTP response"))?
        .body(&raw)
}

fn check_cancelled(cancel: Option<&AtomicBool>) -> std::io::Result<()> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(Error::new(
            ErrorKind::Interrupted,
            "local server request cancelled",
        ));
    }
    Ok(())
}

fn read_response(
    stream: &mut TcpStream,
    buffer: &mut [u8],
    limits: Option<Limits>,
    cancel: Option<&AtomicBool>,
) -> std::io::Result<usize> {
    if cancel.is_none() {
        if let Some(limits) = limits {
            stream.set_read_timeout(Some(remaining(limits.deadline)?.min(ANSWER_TIMEOUT)))?;
        }
        return stream.read(buffer);
    }
    // Only progress starts a fresh idle timeout. Short socket timeouts on
    // Unix and Windows have different error kinds. Keep all partial bytes.
    let idle = Instant::now() + ANSWER_TIMEOUT;
    let deadline = limits.map_or(idle, |l| idle.min(l.deadline));
    loop {
        check_cancelled(cancel)?;
        stream.set_read_timeout(Some(remaining(deadline)?.min(CANCELLATION_CHECK)))?;
        let result = stream.read(buffer);
        check_cancelled(cancel)?;
        match result {
            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                    && Instant::now() < deadline => {}
            result => return result,
        }
    }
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

#[cfg(test)]
mod limits_tests {
    use super::*;
    use std::{net::TcpListener, thread};

    fn read(response: &[u8], max_bytes: usize) -> Result<Answer, Failure> {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
        let server = Server::own(listener.local_addr().expect("address").port());
        thread::scope(|scope| {
            scope.spawn(|| {
                let (mut stream, _) = listener.accept().expect("read connection");
                let mut bytes = [0; 1024];
                let _ = stream.read(&mut bytes).expect("read request");
                stream.write_all(response).expect("write response");
            });
            get_with_limits(
                server,
                "/",
                "document",
                Some(Limits {
                    deadline: Instant::now() + Duration::from_secs(4),
                    max_bytes,
                }),
            )
        })
    }

    #[test]
    fn only_a_page_can_say_that_the_server_does_not_have_it() {
        let ask = |status: &str, kind: &str, body: &str, is_page: bool| {
            let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
            let server = Server::own(listener.local_addr().expect("address").port());
            let length = body.len();
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\r\n{body}"
            );
            thread::scope(|scope| {
                scope.spawn(|| {
                    let (mut stream, _) = listener.accept().expect("connection");
                    let mut bytes = [0; 1024];
                    let _ = stream.read(&mut bytes).expect("request");
                    stream.write_all(reply.as_bytes()).expect("reply");
                });
                let answer = if is_page {
                    get_page(server, "/a", None)
                } else {
                    get(server, "/a", "script")
                };
                answer.map(|it| it.status).map_err(|it| it.to_string())
            })
        };
        let html = "text/html; charset=utf-8";
        assert_eq!(ask("200 OK", html, "<p>here", true), Ok(200));
        assert_eq!(ask("404 Not Found", html, "<p>gone", true), Ok(404));
        let gone = Err("/a answered 404".to_owned());
        assert_eq!(ask("404 Not Found", html, "<p>gone", false), gone);
        assert_eq!(ask("404 Not Found", html, " \n", true), gone);
        assert_eq!(ask("404 Not Found", "application/json", "{}", true), gone);
        let broken = Err("/a answered 500".to_owned());
        assert_eq!(ask("500 Broken", html, "<p>broken", true), broken);
    }

    #[test]
    fn only_complete_answers_within_the_byte_limit_are_evidence() {
        let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\npage";
        assert_eq!(read(reply, reply.len()).expect("answer").body, b"page");
        assert!(read(reply, reply.len() - 1).is_err());
        assert!(read(&reply[..reply.len() - 1], reply.len()).is_err());
    }

    #[test]
    fn bytes_do_not_extend_the_read_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
        let server = Server::own(listener.local_addr().expect("address").port());
        let finished = std::sync::atomic::AtomicBool::new(false);
        thread::scope(|scope| {
            scope.spawn(|| {
                let (mut stream, _) = listener.accept().expect("read connection");
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n");
                for _ in 0..100 {
                    if finished.load(std::sync::atomic::Ordering::Acquire)
                        || stream.write_all(b"x").is_err()
                    {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            });
            let result = get_with_limits(
                server,
                "/",
                "document",
                Some(Limits {
                    deadline: Instant::now() + Duration::from_millis(120),
                    max_bytes: 1024,
                }),
            );
            finished.store(true, std::sync::atomic::Ordering::Release);
            assert!(matches!(result, Err(Failure::Unreachable(_))));
        });
    }

    #[test]
    fn cancellation_releases_a_partial_document_before_the_server_finishes() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
        let server = Server::own(listener.local_addr().expect("address").port());
        let cancel = AtomicBool::new(false);
        let (send, receive) = std::sync::mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                let answer = get_with_cancellation(server, "/", "document", None, Some(&cancel));
                let _ = send.send(answer);
            });
            let (mut stream, _) = listener.accept().expect("document connection");
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).expect("request") > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\npa")
                .expect("partial response");
            // The server keeps the connection open until the client gives up.
            cancel.store(true, Ordering::Release);
            let answer = receive
                .recv_timeout(Duration::from_secs(2))
                .expect("cancelled read");
            assert!(
                matches!(answer, Err(Failure::Unreachable(reason)) if reason.contains("cancelled"))
            );
            drop(stream);
        });
    }

    #[test]
    fn an_active_load_keeps_the_same_response_across_idle_checks() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
        let server = Server::own(listener.local_addr().expect("address").port());
        let cancel = AtomicBool::new(false);
        thread::scope(|scope| {
            scope.spawn(|| {
                let (mut stream, _) = listener.accept().expect("document connection");
                let mut request = [0; 1024];
                assert!(stream.read(&mut request).expect("request") > 0);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\npa")
                    .expect("partial response");
                thread::sleep(CANCELLATION_CHECK * 3);
                stream.write_all(b"ge").expect("rest of response");
            });
            let answer = get_with_cancellation(server, "/", "document", None, Some(&cancel))
                .expect("the original response");
            assert_eq!(answer.body, b"page");
        });
    }
}

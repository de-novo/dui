//! Exact-file hosting for the exported viewer. No live routes or SPA fallback.
use super::{Result, Url};
use std::{
    fs::File,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

struct State {
    roots: [PathBuf; 2],
    failures: Mutex<Vec<String>>,
    stopped: AtomicBool,
}

pub(super) struct StaticHost {
    url: Url,
    state: Arc<State>,
    workers: Vec<JoinHandle<()>>,
}

impl StaticHost {
    pub(super) fn start(overlay: &Path, dist: &Path) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let mut host = Self {
            url: Url::parse(&format!("http://{}/index.html", listener.local_addr()?))?,
            state: Arc::new(State {
                roots: [overlay.canonicalize()?, dist.canonicalize()?],
                failures: Mutex::default(),
                stopped: AtomicBool::new(false),
            }),
            workers: Vec::new(),
        };
        // Leave room for speculative browser connections alongside the Wasm transfer.
        for _ in 0..6 {
            let socket = listener.try_clone()?;
            let state = Arc::clone(&host.state);
            host.workers
                .push(thread::Builder::new().spawn(move || state.run(socket))?);
        }
        Ok(host)
    }

    pub(super) fn url(&self) -> &Url {
        &self.url
    }

    pub(super) fn check(&self) -> Result<()> {
        if self.workers.iter().any(JoinHandle::is_finished) {
            return Err("static viewer worker stopped unexpectedly".into());
        }
        let failures = self
            .state
            .failures
            .lock()
            .map_err(|_| "static viewer log poisoned")?;
        if !failures.is_empty() {
            return Err(format!("static viewer requests failed: {}", failures.join(", ")).into());
        }
        Ok(())
    }
}

impl Drop for StaticHost {
    fn drop(&mut self) {
        self.state.stopped.store(true, Ordering::Release);
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

impl State {
    fn record(&self, failure: String) {
        self.failures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(failure);
    }

    fn run(&self, listener: TcpListener) {
        while !self.stopped.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Err(error) = self.serve(stream) {
                        self.record(error.to_string());
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(error) => {
                    self.record(error.to_string());
                    break;
                }
            }
        }
    }

    fn serve(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_millis(250)))?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let mut reader = (&stream).take(64 * 1024);
        let mut chunk = [0; 4096];
        let mut head = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if self.stopped.load(Ordering::Acquire) {
                return Ok(());
            }
            match reader.read(&mut chunk) {
                Ok(0) if head.is_empty() => return Ok(()),
                Ok(0) => break,
                Ok(n) => {
                    let start = head.len().saturating_sub(3);
                    head.extend_from_slice(&chunk[..n]);
                    if let Some(end) = head[start..].windows(4).position(|w| w == b"\r\n\r\n") {
                        head.truncate(start + end + 4);
                        break;
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    if head.is_empty() {
                        return Ok(());
                    }
                }
                Err(e) => return Err(e),
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        let line = String::from_utf8_lossy(head.split(|b| *b == b'\n').next().unwrap_or_default());
        let mut words = line.split_ascii_whitespace();
        let method = words.next().unwrap_or_default();
        let target = words.next().unwrap_or_default();
        let path = decode(target);
        let status = if !head.ends_with(b"\r\n\r\n") || path.is_none() || words.next().is_none() {
            "400 Bad Request"
        } else if path
            .as_deref()
            .is_some_and(|p| p == "api" || p.starts_with("api/"))
        {
            "404 Not Found (unexpected API request)"
        } else if !matches!(method, "GET" | "HEAD") {
            "405 Method Not Allowed"
        } else if let Some(relative) = path.as_deref()
            && let Some(file) = self.roots.iter().find_map(|root| {
                let file = root.join(relative).canonicalize().ok()?;
                (file.starts_with(root) && file.is_file()).then_some(file)
            })
        {
            return self
                .send(&mut stream, &file, method == "HEAD")
                .map_err(|e| io::Error::new(e.kind(), format!("{target}: {e}")));
        } else {
            "404 Not Found"
        };
        self.record(format!("{method} {target} {status}"));
        write!(
            stream,
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        )
    }

    fn send(&self, stream: &mut TcpStream, path: &Path, head: bool) -> io::Result<()> {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {}\r\nContent-Length: {size}\r\n\r\n",
            mime(path)
        )?;
        if !head {
            let mut buffer = [0; 16384];
            while !self.stopped.load(Ordering::Acquire) {
                let count = file.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                let mut pending = &buffer[..count];
                while !pending.is_empty() && !self.stopped.load(Ordering::Acquire) {
                    let sent = stream.write(pending)?;
                    if sent == 0 {
                        return Err(io::ErrorKind::WriteZero.into());
                    }
                    pending = &pending[sent..];
                }
            }
        }
        Ok(())
    }
}

// Decode once, retaining literal '+' and splitting the query before decoding.
fn decode(target: &str) -> Option<String> {
    let raw = target.strip_prefix('/')?.split('?').next()?;
    let mut bytes = raw.bytes();
    let mut decoded = Vec::with_capacity(raw.len());
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            byte
        });
    }
    let path = String::from_utf8(decoded).ok()?;
    (!path.contains(['\\', '\0'])
        && Path::new(&path)
            .components()
            .all(|c| matches!(c, Component::Normal(_))))
    .then_some(path)
}

fn mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html",
        "js" | "mjs" => "text/javascript",
        "wasm" => "application/wasm",
        "json" | "map" => "application/json",
        "css" => "text/css",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_loopback::{Server, get};
    use std::fs;

    #[test]
    fn serves_exact_files_and_keeps_all_failures() -> Result<()> {
        let overlay = tempfile::tempdir()?;
        let dist = tempfile::tempdir()?;
        fs::create_dir(overlay.path().join("archive"))?;
        fs::write(overlay.path().join("archive/한 +%2F.json"), "[]")?;
        fs::write(dist.path().join("index.html"), "viewer")?;
        fs::write(dist.path().join("app.wasm"), [0, 255])?;
        fs::write(overlay.path().join("index.html"), "overlay")?;
        let host = StaticHost::start(overlay.path(), dist.path())?;
        assert_eq!(host.url().path(), "/index.html");
        let server = Server::own(host.url().port().ok_or("missing port")?);
        assert_eq!(get(server, "/index.html", "document")?.body, b"overlay");
        let wasm = get(server, "/app.wasm", "empty")?;
        assert_eq!(wasm.kind, "application/wasm");
        assert_eq!(wasm.body, [0, 255]);
        let archive = get(server, "/archive/%ED%95%9C%20+%252F.json?v=2", "empty")?;
        assert_eq!(archive.kind, "application/json");
        assert_eq!(archive.body, b"[]");
        host.check()?;
        for target in ["/index", "/api/comments?run=a"] {
            assert!(get(server, target, "empty").is_err());
        }
        let failure = host
            .check()
            .expect_err("both requests must fail")
            .to_string();
        assert!(
            failure.contains("/index 404")
                && failure.contains("/api/comments?run=a")
                && failure.contains("unexpected API")
        );
        Ok(())
    }

    #[test]
    fn rejects_invalid_paths() {
        for target in [
            "/%2e%2e/private",
            "/a%2f..%2fb",
            "/%5cfile",
            "/%FF",
            "/%0",
            "/%00",
        ] {
            assert_eq!(decode(target), None);
        }
    }
}

use super::held_port::HeldPort;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Connections {
    requests: Vec<(String, String)>,
    events: Vec<TcpStream>,
    sockets: Vec<TcpStream>,
    waiting: Vec<TcpStream>,
}
pub(super) struct Server {
    pub port: u16,
    state: Arc<Mutex<Connections>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        if thread::panicking() {
            self.stop.store(true, Ordering::Release);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        } else {
            self.stop();
        }
    }
}
impl Server {
    /// A server at a port of its own.
    pub fn new(host: &str, html: &str, name: &'static str) -> Self {
        let listener = TcpListener::bind((host, 0)).expect("local HTTP fixture");
        Self::on(listener, html, name)
    }
    /// A server at a port that the test holds, so that another one can come there later.
    pub fn at(port: &HeldPort, host: &str, html: &str, name: &'static str) -> Self {
        let listener = port.listen(host.parse().expect("address"));
        Self::on(listener, html, name)
    }
    fn on(listener: TcpListener, html: &str, name: &'static str) -> Self {
        let port = listener.local_addr().expect("address").port();
        listener.set_nonblocking(true).expect("nonblocking accept");
        let state = Arc::new(Mutex::new(Connections::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let shared = state.clone();
        let done = stop.clone();
        let html = html.to_owned();
        let worker = thread::spawn(move || {
            while !done.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).expect("blocking request");
                        stream
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .expect("bounded read");
                        let mut request = String::new();
                        let mut reader = BufReader::new(&stream);
                        while reader.read_line(&mut request).unwrap_or_default() > 0
                            && !request.ends_with("\r\n\r\n")
                        {}
                        // Reconnection probes open a socket without requesting a file.
                        if let Some(path) = request.split_ascii_whitespace().nth(1) {
                            shared.lock().expect("connections").respond(
                                &mut stream,
                                path,
                                &request,
                                &html,
                                name,
                            );
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(e) => panic!("accept: {e}"),
                }
            }
        });
        Self {
            port,
            state,
            stop,
            worker: Some(worker),
        }
    }
    pub fn origin(&self, name: &str) -> String {
        format!("http://{name}:{}", self.port)
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.join().expect("HTTP fixture");
        }
        let mut state = self.state.lock().expect("connections");
        state.events.clear();
        state.sockets.clear();
        state.waiting.clear();
    }
    pub fn requests(&self) -> Vec<(String, String)> {
        self.state.lock().expect("connections").requests.clone()
    }
    pub fn send(&self, data: &str) {
        let mut state = self.state.lock().expect("connections");
        assert!(!state.events.is_empty());
        for stream in &mut state.events {
            write!(stream, "data: {data}\n\n").expect("send event");
        }
    }
    pub fn disconnect(&self) {
        let mut state = self.state.lock().expect("connections");
        assert!(!state.sockets.is_empty());
        state.sockets.clear();
    }
}
fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    request
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
}
// Use the same system digest provider as the CLI's WebSocket fixture.
fn openssl(args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut proc = Command::new("openssl")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("openssl");
    proc.stdin
        .take()
        .expect("digest input")
        .write_all(input)
        .expect("write input");
    let output = proc.wait_with_output().expect("digest");
    assert!(output.status.success());
    output.stdout
}
impl Connections {
    fn respond(
        &mut self,
        stream: &mut TcpStream,
        path: &str,
        request: &str,
        html: &str,
        name: &str,
    ) {
        self.requests
            .push((path.into(), header(request, "host").expect("host").into()));
        if let Some(key) = header(request, "sec-websocket-key") {
            if path == "/other" {
                stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\n\r\n")
                    .expect("refusal");
                return;
            }
            let hash = openssl(
                &["dgst", "-sha1", "-binary"],
                format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
            );
            let accept = String::from_utf8(openssl(&["base64", "-A"], &hash)).expect("accept");
            write!(stream,"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").expect("upgrade");
            self.sockets.push(stream.try_clone().expect("socket"));
            return;
        }
        let (mime, body) = match path {
            "/events" => {
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: open\n\n").expect("events");
                if !name.is_empty() {
                    write!(stream, "data: {name}\n\n").expect("server name");
                }
                self.events.push(stream.try_clone().expect("events"));
                return;
            }
            // Greets a page at once and has its last word for it 2.5 s later.
            "/events?later" => {
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: greeting\n\n").expect("events");
                let mut out = stream.try_clone().expect("events");
                thread::spawn(move || {
                    for word in ["soon", "soon", "soon", "soon", "later"] {
                        thread::sleep(Duration::from_millis(500));
                        // The page may be gone by then.
                        if write!(out, "data: {word}\n\n").is_err() {
                            return;
                        }
                    }
                });
                return;
            }
            "/?stall" | "/waiting.js" => {
                self.waiting.push(stream.try_clone().expect("wait"));
                return;
            }
            "/stalled.js" | "/slow.js" => {
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nConnection: close\r\n\r\n// start").expect("start");
                let mut out = stream.try_clone().expect("resource");
                if path == "/slow.js" {
                    thread::spawn(move || {
                        let start = Instant::now();
                        for _ in 0..6 {
                            thread::sleep(Duration::from_secs(5));
                            if out.write_all(b".").is_err() {
                                return;
                            }
                        }
                        thread::sleep(Duration::from_secs(32).saturating_sub(start.elapsed()));
                        let _ = out.shutdown(Shutdown::Both);
                    });
                } else {
                    self.waiting.push(out);
                }
                return;
            }
            "/main.js" => (
                "text/javascript",
                "import '/slow.js'; import '/stalled.js';".to_owned(),
            ),
            "/part.js" => ("text/javascript", format!("show('{name}')")),
            "/" => ("text/html", html.to_owned()),
            _ => {
                stream
                    .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\nmissing")
                    .expect("missing");
                return;
            }
        };
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).expect("response");
    }
}

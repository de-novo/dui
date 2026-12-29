use super::{File, socket};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Default)]
struct State {
    files: BTreeMap<String, (String, String)>,
    requests: Vec<(String, Vec<String>)>,
    streams: Vec<TcpStream>,
    sockets: Vec<TcpStream>,
    held: BTreeMap<String, TcpStream>,
}

pub(super) struct Server {
    pub address: SocketAddr,
    state: Arc<Mutex<State>>,
    said: Receiver<String>,
    task: Option<JoinHandle<()>>,
}

impl Server {
    pub fn new(page: &str, files: &[File<'_>]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback");
        let address = listener.local_addr().expect("address");
        let state = Arc::new(Mutex::new(State::default()));
        let (says, said) = mpsc::channel();
        let mut server = Self {
            address,
            state: state.clone(),
            said,
            task: None,
        };
        server.set("/", "text/html", page);
        for &(path, mime, body) in files {
            server.set(path, mime, body);
        }
        server.task = Some(thread::spawn(move || {
            for incoming in listener.incoming() {
                let mut socket = incoming.expect("connection");
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("request deadline");
                socket
                    .set_write_timeout(Some(Duration::from_secs(5)))
                    .expect("response deadline");
                let mut lines = BufReader::new(&socket).lines();
                let Some(Ok(line)) = lines.next() else { break };
                let url = line.split_whitespace().nth(1).expect("request target");
                let headers: Vec<String> = lines
                    .map_while(Result::ok)
                    .take_while(|line| !line.is_empty())
                    .collect();
                if let Some(key) = headers.iter().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("sec-websocket-key")
                        .then(|| value.trim())
                }) {
                    let accept = socket::accept(key);
                    write!(socket,"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").expect("upgrade");
                    listen(socket.try_clone().expect("socket"), says.clone());
                    state.lock().expect("sockets").sockets.push(socket);
                    continue;
                }
                let reply = {
                    let mut data = state.lock().expect("request");
                    data.requests.push((url.to_owned(), headers));
                    if url == "/events" {
                        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: open\n\n").expect("stream");
                        data.streams.push(socket);
                        continue;
                    }
                    data.files.get(url).cloned()
                };
                let (status, mime, body) = match reply {
                    Some((mime, _)) if mime == "held" => {
                        let mut data = state.lock().expect("held");
                        data.held.insert(url.to_owned(), socket);
                        continue;
                    }
                    Some((mime, body)) if mime == "redirect" => {
                        write!(socket,"HTTP/1.1 302 Found\r\nLocation: {body}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").expect("redirect");
                        continue;
                    }
                    Some((mime, _)) if mime == "no-content" => {
                        write!(
                            socket,
                            "HTTP/1.1 204 No Content\r\nX-Kept: yes\r\nConnection: close\r\n\r\n"
                        )
                        .expect("empty response");
                        continue;
                    }
                    Some((mime, body)) => (200, mime, body),
                    None => (404, "text/plain".into(), "missing".into()),
                };
                write!(socket,"HTTP/1.1 {status} Reply\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n{body}",body.len()).expect("response");
            }
        }));
        server
    }
    pub fn set(&self, path: &str, mime: &str, body: &str) {
        self.state
            .lock()
            .expect("files")
            .files
            .insert(path.into(), (mime.into(), body.into()));
    }
    pub fn asked(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("requests")
            .requests
            .iter()
            .map(|r| r.0.clone())
            .collect()
    }
    pub fn last_headers(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("requests")
            .requests
            .last()
            .expect("request")
            .1
            .clone()
    }
    /// Answers the request for a file of the type `held` with an empty script.
    pub fn release(&self, path: &str) {
        let mut socket = loop {
            let held = self.state.lock().expect("held").held.remove(path);
            match held {
                Some(socket) => break socket,
                None => thread::yield_now(),
            }
        };
        write!(socket,"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/javascript\r\nContent-Length: 0\r\n\r\n").expect("release");
    }
    /// The next text that the page sends over its two-way connection.
    pub fn said(&self) -> String {
        let limit = Duration::from_secs(30);
        self.said.recv_timeout(limit).expect("word of the page")
    }
    /// Sends the page a text over its two-way connection.
    pub fn answer(&self, text: &str) {
        let mut state = self.state.lock().expect("sockets");
        let socket = state.sockets.last_mut().expect("two-way connection");
        socket.write_all(&socket::frame(text)).expect("answer");
    }
    pub fn send(&self, data: &str) {
        let mut state = self.state.lock().expect("stream");
        assert!(!state.streams.is_empty());
        for stream in &mut state.streams {
            write!(stream, "data: {data}\n\n").expect("save");
        }
    }
}

/// Passes on what the page says, until it closes the connection.
fn listen(mut socket: TcpStream, says: Sender<String>) {
    socket.set_read_timeout(None).expect("no read deadline");
    thread::spawn(move || {
        while let Some(text) = socket::read(&mut socket) {
            if says.send(text).is_err() {
                break;
            }
        }
    });
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(TcpStream::connect(self.address));
        if let Some(task) = self.task.take() {
            let result = task.join();
            if !thread::panicking() {
                result.expect("fixture server");
            }
        }
    }
}

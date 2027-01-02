use super::File;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Default)]
struct State {
    files: BTreeMap<String, (String, String)>,
    requests: Vec<(String, Vec<String>)>,
    streams: Vec<TcpStream>,
    greeting: String,
    /// The lines that each answer has besides those that it needs.
    head: String,
}

pub(super) struct Server {
    pub address: SocketAddr,
    state: Arc<Mutex<State>>,
    task: Option<JoinHandle<()>>,
}

impl Server {
    pub fn new(page: &str, files: &[File<'_>]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback");
        let address = listener.local_addr().expect("address");
        let state = Arc::new(Mutex::new(State::default()));
        let mut server = Self {
            address,
            state: state.clone(),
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
                let headers = lines
                    .map_while(Result::ok)
                    .take_while(|line| !line.is_empty())
                    .collect();
                let (reply, head) = {
                    let mut data = state.lock().expect("request");
                    data.requests.push((url.to_owned(), headers));
                    if url == "/events" {
                        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: open\n\n{}", data.greeting).expect("stream");
                        data.streams.push(socket);
                        continue;
                    }
                    (data.files.get(url).cloned(), data.head.clone())
                };
                let (status, mime, body) = match reply {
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
                    Some((mime, body)) if mime == "missing-page" => (404, "text/html".into(), body),
                    Some((mime, body)) => (200, mime, body),
                    None => (404, "text/plain".into(), "missing".into()),
                };
                write!(socket,"HTTP/1.1 {status} Reply\r\nConnection: close\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n{head}\r\n{body}",body.len()).expect("response");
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
    /// Has the next answers name `date`, when there is one.
    pub fn date(&self, date: Option<&str>) {
        let head = date.map(|date| format!("Date: {date}\r\n"));
        self.state.lock().expect("head").head = head.unwrap_or_default();
    }
    /// What each page hears as soon as it listens.
    pub fn greet(&self, words: &[&str]) {
        self.state.lock().expect("greeting").greeting = words
            .iter()
            .map(|word| format!("data: {word}\n\n"))
            .collect();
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
    pub fn send(&self, data: &str) {
        let mut state = self.state.lock().expect("stream");
        state
            .streams
            .retain_mut(|stream| is_open(stream) && write!(stream, "data: {data}\n\n").is_ok());
        assert!(!state.streams.is_empty(), "no page listens");
    }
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

/// A page that is gone has closed its stream. One that listens sends nothing.
fn is_open(stream: &TcpStream) -> bool {
    stream.set_nonblocking(true).expect("stream");
    let answer = stream.peek(&mut [0]);
    stream.set_nonblocking(false).expect("stream");
    answer.is_err_and(|error| error.kind() == ErrorKind::WouldBlock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const PATIENCE: Duration = Duration::from_secs(10);

    /// Listens as a page does, and waits until the server knows it.
    fn listen(server: &Server) -> BufReader<TcpStream> {
        let mut socket = TcpStream::connect(server.address).expect("server");
        write!(socket, "GET /events HTTP/1.1\r\n\r\n").expect("request");
        let mut stream = BufReader::new(socket);
        next(&mut stream, ": open");
        while server.state.lock().expect("streams").streams.is_empty() {
            thread::yield_now();
        }
        stream
    }
    /// Closes the only stream, and waits until the server can see that. Another test may be starting
    /// a process, and until its program runs, the child holds a copy of the socket.
    fn leave(server: &Server, stream: BufReader<TcpStream>) {
        drop(stream);
        let since = Instant::now();
        while is_open(&server.state.lock().expect("streams").streams[0]) {
            assert!(since.elapsed() < PATIENCE, "a closed stream stays open");
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn next(stream: &mut BufReader<TcpStream>, wanted: &str) {
        let found = stream
            .lines()
            .map_while(Result::ok)
            .any(|line| line == wanted);
        assert!(found, "no {wanted}");
    }

    #[test]
    fn a_closed_stream_leaves_the_list() {
        let server = Server::new("", &[]);
        leave(&server, listen(&server));
        let mut open = listen(&server);
        server.send("1");
        next(&mut open, "data: 1");
        assert_eq!(server.state.lock().expect("streams").streams.len(), 1);
    }
    #[test]
    #[should_panic(expected = "no page listens")]
    fn a_word_that_no_page_hears_fails() {
        let server = Server::new("", &[]);
        leave(&server, listen(&server));
        server.send("1");
    }
}

//! Read the actual follow messages before the renderer coalesces updates.
//! A save may keep a DOM node, replace it at the same XPath or remove it.
use crate::client::{worker_command, worker_directory};
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Child, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const PATH: &str = "/html[1]/body[1]/main[1]";
const PAGE: &str = r#"<!doctype html><main></main><script type="module" src="/main.js"></script>"#;
const LIMIT: Duration = Duration::from_secs(10);

/// Serve the original three inputs in order. Only the event stream outlives
/// its request, so the test can wait for a result before sending another save.
fn serve(listener: TcpListener, script: &str) -> TcpStream {
    listener
        .set_nonblocking(true)
        .expect("nonblocking listener");
    let start = Instant::now();
    let mut files = [("/", "html", PAGE), ("/main.js", "javascript", script)].into_iter();
    loop {
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == ErrorKind::WouldBlock && start.elapsed() < LIMIT => {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => panic!("expected a request from the worker: {e}"),
        };
        stream.set_nonblocking(false).expect("blocking request");
        stream
            .set_read_timeout(Some(LIMIT))
            .expect("request timeout");
        let mut lines = BufReader::new(&stream)
            .lines()
            .map(|s| s.expect("HTTP line"));
        let request = lines.next().expect("request");
        assert!(lines.any(|line| line.is_empty()), "incomplete request");
        if let Some((path, mime, contents)) = files.next() {
            assert_eq!(request.split_whitespace().nth(1), Some(path));
            write!(stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/{mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{contents}",
                contents.len(),
            ).expect("served input");
        } else {
            assert!(request.starts_with("GET /events HTTP/"), "{request}");
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: open\n\n"
            )
            .expect("event stream");
            return stream;
        }
    }
}

struct Worker(Child);
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn follow(draw: &str, saves: usize, width: u32, height: u32) -> Vec<Value> {
    let root = tempfile::tempdir().expect("served files");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("entry point");
    let script = format!(
        r#"const main = document.querySelector('main');
           const draw = (main, number) => {{ {draw} }};
           draw(main, 0);
           new EventSource('/events').onmessage = ({{ data }}) => draw(main, Number(data));"#
    );
    let mut boxes = json!({});
    for suffix in ["", "/p[1]", "/p[2]"] {
        boxes[format!("{PATH}{suffix}")] = json!({"x":0,"y":0,"width":100,"height":20});
    }
    let measurements = root.path().join("measurements.json");
    fs::write(
        &measurements,
        json!({"round":1,"boxes":boxes,"lookups":[]}).to_string(),
    )
    .expect("measurements");
    let listener = TcpListener::bind("127.0.0.1:0").expect("test server");
    let job = BrowserlessExecutionJob {
        served: true,
        artifact_root: root.path().into(),
        html,
        width,
        height,
        base_url: format!("http://{}/", listener.local_addr().expect("server address")),
        measurement_feedback: Some(measurements),
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    };
    let directory = worker_directory(&job).expect("bundled worker");
    let mut worker = Worker(
        worker_command(Path::new("node"), &job, directory.path())
            .arg("--follow")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("follow page"),
    );
    let output = worker.0.stdout.take().expect("worker messages");
    let (send, receive) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(fact) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if matches!(
                fact["follow"].as_str(),
                None | Some("queued" | "heard" | "listens")
            ) {
                continue;
            }
            if send.send(fact).is_err() {
                return;
            }
        }
    });
    let mut events = serve(listener, &script);
    let next = |message: &str| {
        let fact = receive.recv_timeout(LIMIT).expect("settled step");
        assert_eq!(fact["follow"], message, "{fact}");
        fact
    };
    let reads = |message| {
        let fact = next(message);
        let file = Path::new(fact["result"].as_str().expect("report file"));
        assert_eq!(file.parent(), Some(directory.path()));
        let report: Value = serde_json::from_slice(&fs::read(file).expect("report")).expect("JSON");
        let reads = &report["measurementReads"];
        for (key, count) in [("reads", "count"), ("lookups", "lookupCount")] {
            assert_eq!(
                reads[count],
                reads[key].as_array().expect("records").len(),
                "{report}"
            );
        }
        reads.clone()
    };
    let mut results = vec![reads("opened")];
    next("unchanged");
    for save in 1..=saves {
        write!(events, "data: {save}\n\n").expect("save");
        results.push(reads("changed"));
    }
    drop(worker);
    reader.join().expect("reader");
    results
}

#[test]
fn replacing_the_same_children_after_each_save_keeps_only_the_last_reads() {
    let draw = "main.innerHTML = '<p></p><p></p>';
        main.title = number + ' ' + [...main.children].map((one) => one.offsetWidth).join();";
    let rows = follow(draw, 5, 1440, 920);
    assert_eq!(rows[0]["count"], 2);
    for row in &rows[1..] {
        assert_eq!(row["count"], 4);
        assert_eq!(row["lookupCount"], 4);
    }
}

#[test]
fn repeating_a_measurement_of_the_same_node_does_not_grow_the_history() {
    let draw =
        "main.title = number + ' ' + main.offsetWidth + ' ' + main.getBoundingClientRect().height;";
    let rows = follow(draw, 5, 390, 844);
    assert_eq!(rows[0]["count"], 2);
    for row in &rows[1..] {
        assert_eq!(row["count"], rows[1]["count"]);
        assert_eq!(row["lookupCount"], rows[1]["lookupCount"]);
    }
}

#[test]
fn a_saved_read_lasts_exactly_as_long_as_its_element() {
    let draw = "if (number === 1) main.innerHTML = '<p></p>';
        if (number === 3) main.innerHTML = '';
        main.title = number + ' ' + (number === 1 ? main.firstChild.offsetHeight : 0);";
    let rows = follow(draw, 4, 1440, 920);
    let question = json!([["offsetHeight", format!("{PATH}/p[1]")]]);
    for (index, row) in rows.iter().enumerate() {
        let actual = row["reads"]
            .as_array()
            .expect("questions")
            .iter()
            .map(|read| json!([read["api"], read["xpath"]]))
            .collect::<Vec<_>>();
        assert_eq!(
            Value::Array(actual),
            if matches!(index, 1 | 2) {
                question.clone()
            } else {
                json!([])
            }
        );
    }
    assert_eq!(rows[4]["reads"], rows[0]["reads"]);
    assert_eq!(rows[4]["lookups"], rows[0]["lookups"]);
}

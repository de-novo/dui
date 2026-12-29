//! Delivery through the served document path in the bundled worker.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = r#"<!doctype html><pre></pre><script>
    const failure = (run) => { try { run(); return 'none'; } catch (error) { return error.name; } };
    const heard = [];
    const [sender, first, second, other, closed] = ['a', 'a', 'a', 'b', 'a'].map((name) => new BroadcastChannel(name));
    const hear = (name) => (event) => heard.push([name, event.data, event.origin === location.origin]);
    sender.onmessage = hear('sender');
    second.onmessage = hear('second');
    first.addEventListener('message', hear('first'));
    other.onmessage = hear('other');
    closed.onmessage = hear('closed');
    const message = { value: 1 };
    sender.postMessage(message);
    message.value = 2;
    closed.close();
    heard.push('after the call');
    const uncloned = [sender, other].map((channel) => failure(() => channel.postMessage(() => {})));
    const late = new BroadcastChannel('a');
    late.onmessage = hear('late');
    setTimeout(() => {
      document.querySelector('pre').textContent = JSON.stringify([
        heard, uncloned, sender.name, failure(() => closed.postMessage(1)), failure(() => new BroadcastChannel()),
        String(sender), late.onmessageerror, sender instanceof EventTarget,
      ]);
    }, 20);
  </script>"#;

fn serve_page(listener: TcpListener) {
    let start = Instant::now();
    listener
        .set_nonblocking(true)
        .expect("nonblocking listener");
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error)
                if error.kind() == ErrorKind::WouldBlock
                    && start.elapsed() < Duration::from_secs(10) =>
            {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("expected worker request: {error}"),
        }
    };
    stream.set_nonblocking(false).expect("blocking request");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("request timeout");
    let mut lines = BufReader::new(&stream)
        .lines()
        .map(|line| line.expect("request line"));
    assert!(lines.next().expect("request").starts_with("GET / HTTP/"));
    assert!(lines.any(|line| line.is_empty()), "incomplete request");
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}", PAGE.len()).expect("response");
}

#[test]
fn delivery_uses_open_channels_of_the_same_name_in_creation_order() {
    let root = tempfile::tempdir().expect("served document");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("empty shell");
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("loopback");
    let address = listener.local_addr().expect("origin");
    let server = thread::spawn(move || serve_page(listener));
    let result = crate::BrowserlessRenderer::new().execute_browserless(&BrowserlessExecutionJob {
        html,
        artifact_root: root.path().to_owned(),
        base_url: format!("http://{address}/"),
        state: json!({}),
        served: true,
        ..BrowserlessExecutionJob::default()
    });
    server.join().expect("serve broadcast page");
    let report = result.expect("worker response").output;
    let text = report["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre>"))
        .and_then(|(_, tail)| tail.split_once("</pre>"))
        .unwrap_or_else(|| panic!("{report}"))
        .0;
    let observed: Value = serde_json::from_str(text).expect("channel results");
    assert_eq!(
        observed,
        json!([
            ["after the call", ["first", {"value":1}, true], ["second", {"value":1}, true]],
            ["DataCloneError", "DataCloneError"], "a", "InvalidStateError", "TypeError",
            "[object BroadcastChannel]", null, true,
        ])
    );
    assert!(
        !report["missingBrowserApis"]
            .as_array()
            .is_some_and(|missing| missing.iter().any(|api| api == "BroadcastChannel"))
    );
}

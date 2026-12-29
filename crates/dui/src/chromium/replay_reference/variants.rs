//! Independent, opt-in reference. A temporary loopback origin serves the
//! compiled client and controlled HTTP outcomes without using worker mocks.
use super::{Browser, Client, Reference, Result, Value, client, executable, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
enum Case {
    Ready,
    Waiting,
    Empty,
    Outage,
    Denied,
    Failed,
    Guest,
    Consent,
    Editor,
    Catalog,
}
const CASES: [Case; 9] = [
    Case::Ready,
    Case::Waiting,
    Case::Empty,
    Case::Outage,
    Case::Denied,
    Case::Failed,
    Case::Guest,
    Case::Consent,
    Case::Editor,
];

pub(super) struct Origin {
    pub(super) port: u16,
    done: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Origin {
    fn new(client: &Client, case: Case) -> Result<Self> {
        let html = client.html.replace(
            "</body>",
            r#"<script type="module" src="./variants.js"></script></body>"#,
        );
        Self::serve(html, client.script.clone(), String::new(), case)
    }

    pub(super) fn catalog(root: &std::path::Path) -> Result<Self> {
        Self::serve(
            std::fs::read_to_string(root.join("index.html"))?,
            std::fs::read_to_string(root.join("client.js"))?,
            std::fs::read_to_string(root.join("catalog.built.css"))?,
            Case::Catalog,
        )
    }

    fn serve(html: String, script: String, css: String, case: Case) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let done = Arc::new(AtomicBool::new(false));
        let stop = done.clone();
        let worker = thread::spawn(move || {
            let mut waiting = vec![];
            for mut stream in listener.incoming().flatten() {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut lines = BufReader::new(&stream).lines();
                let Some(Ok(request)) = lines.next() else {
                    continue;
                };
                while lines
                    .next()
                    .is_some_and(|line| line.is_ok_and(|l| !l.is_empty()))
                {}
                let path = request.split_whitespace().nth(1).unwrap_or("");
                let cookie = if path == "/seed" && !matches!(case, Case::Consent | Case::Catalog) {
                    "Set-Cookie: terms=sample; Path=/\r\n"
                } else {
                    ""
                };
                let (status, mime, body) = match path {
                    "/seed" => (
                        "200 OK",
                        "text/html",
                        r#"<output id="result">Seed</output>"#,
                    ),
                    "/" => ("200 OK", "text/html", html.as_str()),
                    "/client.js" if matches!(case, Case::Catalog) => {
                        ("200 OK", "text/javascript", script.as_str())
                    }
                    "/catalog.built.css" if matches!(case, Case::Catalog) => {
                        ("200 OK", "text/css", css.as_str())
                    }
                    "/variants.js" if !matches!(case, Case::Catalog) => {
                        ("200 OK", "text/javascript", script.as_str())
                    }
                    "/retry" if matches!(case, Case::Catalog) => {
                        ("200 OK", "application/json", r#"["Recovered"]"#)
                    }
                    "/items" if matches!(case, Case::Waiting) => {
                        waiting.push(stream);
                        continue;
                    }
                    "/items" if matches!(case, Case::Failed) => continue,
                    "/items" if matches!(case, Case::Outage | Case::Catalog) => {
                        ("503 Unavailable", "application/json", "[]")
                    }
                    "/items" if matches!(case, Case::Denied) => {
                        ("403 Forbidden", "application/json", "[]")
                    }
                    "/items" if matches!(case, Case::Empty) => ("200 OK", "application/json", "[]"),
                    "/items" | "/retry" => ("200 OK", "application/json", r#"["item"]"#),
                    _ => ("404 Not Found", "text/plain", ""),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{cookie}Cache-Control: no-store\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Ok(Self {
            port,
            done,
            worker: Some(worker),
        })
    }
}
impl Drop for Origin {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        drop(TcpStream::connect(("127.0.0.1", self.port)));
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn wait_for(page: &mut Reference<'_>, text: &Value) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if page.text("result").is_ok_and(|s| s == *text) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(15));
    }
    Err(format!("the browser did not reach {text}").into())
}

fn inspect(page: &mut Reference<'_>, expected: &Value) -> Result<Value> {
    wait_for(page, &expected[0])?;
    let doc = page.call("DOM.getDocument", json!({}))?;
    let buttons = page.call(
        "DOM.querySelectorAll",
        json!({"nodeId":doc["root"]["nodeId"],"selector":"button:enabled"}),
    )?;
    let nodes = buttons["nodeIds"].as_array().ok_or("no controls")?;
    let action = match nodes.as_slice() {
        [] => Value::Null,
        [node] => {
            let attrs = page.call("DOM.getAttributes", json!({"nodeId":node}))?;
            attrs["attributes"]
                .as_array()
                .ok_or("no attributes")?
                .as_chunks::<2>()
                .0
                .iter()
                .find(|[k, _]| k == "id")
                .ok_or("no id")?[1]
                .clone()
        }
        _ => return Err("unexpected additional actions".into()),
    };
    let found = json!([page.text("result")?, action]);
    assert_eq!(found, *expected);
    Ok(found)
}

#[test]
#[ignore = "requires opt-in browser verification of controlled input samples"]
fn native_variants() -> Result<()> {
    let client = client("variants")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/variants-expected.json"
    ))?;
    for (i, case) in CASES.into_iter().enumerate() {
        let server = Origin::new(&client, case)?;
        let origin = format!("http://127.0.0.1:{}", server.port);
        let profile = tempfile::tempdir()?;
        let mut browser = Browser::local(&executable(), profile.path(), server.port)?;
        for (width, height) in [(390, 844), (1440, 920)] {
            let mut page = Reference::attach(&mut browser, width, height)?;
            page.call("Page.navigate", json!({"url":format!("{origin}/seed")}))?;
            wait_for(&mut page, &json!("Seed"))?;
            page.call("DOMStorage.enable", json!({}))?;
            for (local, key, value) in [
                (
                    true,
                    "scope",
                    if matches!(case, Case::Editor) {
                        "write"
                    } else {
                        "read"
                    },
                ),
                (false, "reader", "sample-reader-marker"),
            ] {
                if !local && matches!(case, Case::Guest) {
                    continue;
                }
                page.call("DOMStorage.setDOMStorageItem",json!({"storageId":{"securityOrigin":origin,"isLocalStorage":local},"key":key,"value":value}))?;
            }
            page.call("Page.navigate", json!({"url":format!("{origin}/")}))?;
            wait_for(&mut page, &json!("Catalog"))?;
            page.click("#load", 0)?;
            let observed = inspect(&mut page, &expected["cases"][i])?;
            eprintln!("{width}x{height} {case:?} {observed}");
            if matches!(case, Case::Outage) {
                page.click("#retry", 0)?;
                let found = inspect(&mut page, &expected["recovery"])?;
                eprintln!("{width}x{height} Retry {found}");
            }
        }
    }
    Ok(())
}

//! Independent application event log. Gate the later HTTP answer on the
//! visible first result, independent of browser or machine speed.
use super::{Browser, Client, Reference, Result, Value, client, executable, json};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

struct Server {
    port: u16,
    release: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

fn answer(mut stream: TcpStream, mime: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

// RFC 6455 §4.2.2 and §5.2. Only the two short, fixed text messages
// from the test origin can be sent. No application transport is involved.
fn websocket(mut stream: TcpStream, key: &str, reopened: bool) -> Result<()> {
    let mut hash = Command::new("openssl")
        .args(["dgst", "-sha1", "-binary"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    write!(
        hash.stdin.take().ok_or("no digest input")?,
        "{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
    )?;
    let digest = hash.wait_with_output()?;
    if !digest.status.success() || digest.stdout.len() != 20 {
        return Err("no handshake digest".into());
    }
    let accept = STANDARD.encode(digest.stdout);
    write!(
        stream,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    )?;
    let text = if reopened {
        "retry-sample-marker"
    } else {
        "socket-sample-marker"
    };
    stream.write_all(&[0x81, text.len() as u8])?;
    stream.write_all(text.as_bytes())?;
    // Wait for the peer's close before dropping the TCP endpoint.
    if !reopened {
        stream.write_all(&[0x88, 2, 3, 232])?;
    }
    let mut peer = [0u8; 128];
    let _ = stream.read(&mut peer)?;
    if reopened {
        stream.write_all(&[0x88, 2, 3, 232])?;
    }
    Ok(())
}

impl Server {
    fn start(client: &Client, first: &str) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let html = client.html.replace(
            "</body>",
            r#"<script type="module" src="./schedule.js"></script></body>"#,
        );
        let script = client.script.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let ready = release.clone();
        let first = format!("/{first}");
        let worker = thread::spawn(move || {
            let mut later = None;
            let mut started = false;
            let mut connected = false;
            let mut old = vec![];
            while !done.load(Ordering::Acquire) {
                if ready.load(Ordering::Acquire)
                    && let Some(stream) = later.take()
                {
                    let _ = answer(stream, "application/json", "[]");
                }
                let Ok((stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(700)));
                let mut lines = BufReader::new(&stream).lines();
                let Some(Ok(request)) = lines.next() else {
                    continue;
                };
                let mut key = String::new();
                for line in lines
                    .map_while(std::result::Result::ok)
                    .take_while(|s| !s.is_empty())
                {
                    if let Some((k, v)) = line.split_once(':')
                        && k.eq_ignore_ascii_case("Sec-WebSocket-Key")
                    {
                        key = v.trim().to_owned();
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap_or("");
                let (mime, body) = match path {
                    "/" => ("text/html", html.as_str()),
                    "/schedule.js" => ("text/javascript", script.as_str()),
                    "/old" | "/waiting" => {
                        old.push(stream);
                        continue;
                    }
                    "/retry" | "/ready" => ("application/json", "[]"),
                    "/left" | "/right" if path == first => ("application/json", "[]"),
                    "/left" | "/right" => {
                        later = Some(stream);
                        continue;
                    }
                    "/feed" => {
                        let data = if started {
                            "data: recovery-sample-marker\n\n"
                        } else {
                            "retry: 40\ndata: feed-sample-marker\n\n"
                        };
                        started = true;
                        ("text/event-stream", data)
                    }
                    "/updates" if !key.is_empty() => {
                        if let Err(error) = websocket(stream, &key, connected) {
                            eprintln!("test origin failed to deliver a message: {error}");
                        }
                        connected = true;
                        continue;
                    }
                    _ => ("text/plain", ""),
                };
                let _ = answer(stream, mime, body);
            }
        });
        Ok(Self {
            port,
            release,
            stop,
            worker: Some(worker),
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[path = "../../../../../fixtures/state-replay/focus_timers.rs"]
mod focus_timers;

#[test]
#[ignore = "requires opt-in Chromium verification of blur and timer cancellation"]
fn native_focus_timers() -> Result<()> {
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::local(&executable(), profile.path(), 0)?;
    eprintln!("Chromium reference {}", browser.version()?["product"]);
    for (width, height) in [(390, 844), (1440, 920)] {
        for synchronous in [false, true] {
            let client = Client {
                html: r#"<!doctype html><body><output id="result"></output></body>"#.into(),
                script: format!(
                    "const mark = name => document.getElementById('result').textContent += name + ';';\n{}",
                    focus_timers::input(synchronous)
                ),
            };
            let mut page = Reference::open(&mut browser, &client, width, height)?;
            wait(&mut page, "blur;reaction;last;", "")?;
            eprintln!(
                "{width}x{height} sync={synchronous} {}",
                page.text("result")?
            );
        }
        let client = Client {
            html: "<!doctype html><body></body>".into(),
            script: focus_timers::LATE_FOCUS.into(),
        };
        let mut page = Reference::open(&mut browser, &client, width, height)?;
        wait(&mut page, "blurred;yes", "")?;
        eprintln!("{width}x{height} late blur {}", page.text("result")?);
        let client = Client {
            html: "<!doctype html><body></body>".into(),
            script: focus_timers::repeat(2),
        };
        let page = Reference::open(&mut browser, &client, width, height)?;
        let stop = Instant::now() + Duration::from_secs(8);
        loop {
            let blurs = page
                .browser
                .evaluate(&page.session, "document.body.dataset.blurs")?;
            if blurs == "2" {
                eprintln!("{width}x{height} blurs={blurs}");
                break;
            }
            if Instant::now() >= stop {
                return Err(format!("expected a second blur, got {blurs}").into());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires opt-in Chromium verification with an unanswered loopback request"]
fn native_blur_abort() -> Result<()> {
    for immediate in [false, true] {
        let client = Client {
            html: "<!doctype html><body></body>".into(),
            script: focus_timers::abort_on_blur(immediate),
        };
        let server = Server::start(&client, "ready")?;
        let profile = tempfile::tempdir()?;
        let mut browser = Browser::local(&executable(), profile.path(), server.port)?;
        for (width, height) in [(390, 844), (1440, 920)] {
            let mut page = Reference::attach(&mut browser, width, height)?;
            page.call(
                "Page.navigate",
                json!({"url":format!("http://127.0.0.1:{}/",server.port)}),
            )?;
            wait(&mut page, "lost-focus", "")?;
            eprintln!(
                "{width}x{height} immediate={immediate} rejection {}",
                page.text("result")?
            );
        }
    }
    Ok(())
}

fn wait(page: &mut Reference<'_>, expected: &str, control: &str) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        if page.text("result").is_ok_and(|s| s == expected)
            && (control.is_empty() || page.node(control).is_ok())
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Err(format!(
        "expected {expected} and {control}, got {:?}",
        page.text("result")?
    )
    .into())
}

#[test]
#[ignore = "requires opt-in Chromium, OpenSSL and loopback HTTP, EventSource and WebSocket"]
fn native_schedule() -> Result<()> {
    let client = client("schedule")?;
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/schedule-expected.json"
    ))?;
    for (width, height) in [(390, 844), (1440, 920)] {
        for i in 0..2 {
            let prefix = expected["prefix"].as_str().ok_or("missing prefix")?;
            let order = expected["orders"][i].as_str().ok_or("missing order")?;
            let (first, _) = order.split_once(' ').ok_or("missing side")?;
            let server = Server::start(&client, first)?;
            let profile = tempfile::tempdir()?;
            let mut browser = Browser::local(&executable(), profile.path(), server.port)?;
            let mut page = Reference::attach(&mut browser, width, height)?;
            page.call(
                "Page.navigate",
                json!({"url":format!("http://127.0.0.1:{}/",server.port)}),
            )?;
            wait(&mut page, "", "#start")?;
            page.click("#start", 0)?;
            wait(&mut page, &format!("{prefix} {first}"), "")?;
            server.release.store(true, Ordering::Release);
            let next = expected["next"][i].as_str().ok_or("missing button")?;
            wait(&mut page, &format!("{prefix} {order}"), &format!("#{next}"))?;
            page.click("#listen", 0)?;
            let suffix = expected["suffix"].as_str().ok_or("missing events")?;
            wait(&mut page, &format!("{prefix} {order} {suffix}"), "#done")?;
            eprintln!("{width}x{height} {next} {}", page.text("result")?);
        }
    }
    Ok(())
}

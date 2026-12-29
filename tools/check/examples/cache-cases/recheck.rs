//! Count actual visits and distinguish absent, repaired and unchanged targets.
use super::{Case, Path, Result, Value, array, fs, json, string};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Default)]
struct Page {
    fixed: bool,
    visits: Vec<String>,
}
struct Server {
    address: std::net::SocketAddr,
    page: Arc<Mutex<Page>>,
    worker: Option<thread::JoinHandle<std::io::Result<()>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}
impl Server {
    fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let page = Arc::new(Mutex::new(Page::default()));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let state = page.clone();
        let done = stop.clone();
        let worker = thread::spawn(move || {
            thread::scope(|scope| {
                for client in listener.incoming() {
                    if done.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    }
                    let stream = client?;
                    let state = state.clone();
                    // Chrome may preconnect without sending a request.
                    scope.spawn(move || {
                        let _ = serve(stream, &state);
                    });
                }
                Ok(())
            })
        });
        Ok(Self {
            address,
            page,
            worker: Some(worker),
            stop,
        })
    }
    fn visits(&self) -> Vec<String> {
        std::mem::take(&mut self.page.lock().expect("fixture lock").visits)
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        let _ = TcpStream::connect(self.address);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn serve(mut stream: TcpStream, state: &Mutex<Page>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut lines = BufReader::new(&stream).lines();
    let Some(line) = lines.next() else {
        return Ok(());
    };
    let line = line?;
    let Some(resource) = line.split_whitespace().nth(1) else {
        return Ok(());
    };
    let mut korean = false;
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("accept-language")
        {
            korean = value.trim() == "ko";
        }
    }
    let (route, query) = resource.split_once('?').unwrap_or((resource, ""));
    if route == "/visited" {
        if let Some((_, cell)) =
            url::form_urlencoded::parse(query.as_bytes()).find(|(k, _)| k == "cell")
        {
            state
                .lock()
                .expect("fixture lock")
                .visits
                .push(cell.into_owned());
        }
        return stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
    }
    let hide = korean && route == "/details" && !state.lock().expect("fixture lock").fixed;
    let css = if hide {
        "@media(max-width: 500px){h1{display:none}}"
    } else {
        ""
    };
    let body = format!(
        r#"<!doctype html><meta charset="utf-8"><title>Recheck fixture</title>
    <style>{css}</style>
    <h1>Ready</h1><a href="/details">Details</a>
    <script>new Image().src = "/visited?cell=" + encodeURIComponent(
      [location.pathname, innerWidth, navigator.language].join(" "));</script>"#
    );
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}
fn archives(path: &Path) -> Result<Vec<std::ffi::OsString>> {
    let mut names = fs::read_dir(path)?
        .map(|f| f.map(|e| e.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}
pub(super) fn check(c: &Case) -> Result {
    let server = Server::start()?;
    let project = c.dir.path().join("site");
    fs::create_dir(&project)?;
    let file = project.join("dui.json");
    let manifest = json!({"host":"url","url":format!("http://{}",server.address),"widths":[375,1280],"locales":["en","ko"],"routeSelector":"a[href]","readySelector":"h1"});
    fs::write(&file, manifest.to_string())?;
    let run = |args: &[&str], code| c.run(&project, args, code, &[], None);
    let original = run(&["run"], 0)?;
    let cells = array(&original["cells"]);
    assert_eq!(cells.len(), 8);
    let output = string(&original["output"]);
    let report = Path::new(output).join("report.json");
    let before = fs::read(&report)?;
    let failed: Vec<_> = cells
        .iter()
        .filter(|c| c["observation"]["screenEvidence"]["screenStatus"] == "unverified")
        .collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["status"], "verified");
    assert_eq!(failed[0]["locale"], "ko");
    assert_eq!(failed[0]["width"], 375);
    server.visits();
    let remaining = run(&["recheck", output], 5)?;
    assert_eq!(server.visits(), ["/details 375 ko"]);
    for (field, n) in [("selected", 1), ("skipped", 7), ("remaining", 1)] {
        assert_eq!(remaining["recheck"][field], n);
    }
    assert_eq!(remaining["cells"][0]["state"], failed[0]["state"]);
    assert_eq!(
        remaining["cells"][0]["observation"]["screenEvidence"]["selectorVisible"],
        false
    );
    assert_ne!(remaining["output"], output);
    let mut changed = manifest.clone();
    changed["path"] = json!("/other-entry");
    fs::write(&file, changed.to_string())?;
    let missing = run(&["recheck", string(&remaining["output"])], 5)?;
    assert_eq!(missing["recheck"]["remaining"], 1);
    assert_eq!(missing["cells"][0]["reason"], "target-not-produced");
    assert_eq!(missing["coverage"]["planned"], 1);
    for key in ["captured", "capturedRenderable", "verified", "attempted"] {
        assert_eq!(missing["coverage"][key], 0);
    }
    assert!(server.visits().is_empty());
    fs::write(&file, manifest.to_string())?;
    server.page.lock().expect("fixture lock").fixed = true;
    let rpc=c.run(&project,&["mcp"],0,&[],Some(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"recheck","arguments":{"run":missing["output"],"project":project}}})))?;
    assert_eq!(rpc["result"]["isError"], false, "{rpc}");
    let resolved: Value = serde_json::from_str(string(&rpc["result"]["content"][0]["text"]))?;
    assert_eq!(resolved["recheck"]["resolved"], 1);
    assert_eq!(resolved["recheck"]["remaining"], 0);
    let result = &resolved["recheck"]["results"][0];
    assert_eq!(result["previousStatus"], "unverified");
    assert_eq!(result["screenStatus"], "verified");
    assert_eq!(array(&resolved["cells"]).len(), 1);
    assert_eq!(server.visits(), ["/details 375 ko"]);
    assert_eq!(fs::read(report)?, before);
    let output = string(&resolved["output"]);
    let runs = Path::new(output).parent().ok_or("missing runs directory")?;
    let list = archives(runs)?;
    let noop = run(
        &[
            "recheck",
            output,
            super::path(&c.dir.path().join("nonexistent-project")),
        ],
        0,
    )?;
    assert_eq!(noop["recheck"]["selected"], 0);
    assert_eq!(noop["recheck"]["skipped"], 1);
    assert!(noop.get("output").is_none());
    assert_eq!(archives(runs)?, list);
    assert!(server.visits().is_empty());
    println!(
        "8 captured; exactly 1 browser visit per retry; 7 skipped; 1 resolved; no-op created no run."
    );
    Ok(())
}

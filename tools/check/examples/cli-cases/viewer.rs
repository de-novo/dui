//! Start the viewer server and read its local API.
use super::{Child, Command, Duration, Result, Stdio, Value, stop, thread};
use std::{
    io::{BufRead, BufReader},
    sync::mpsc,
    time::Instant,
};

pub(super) struct Running(pub Child);
impl Drop for Running {
    fn drop(&mut self) {
        if let Err(error) = stop(&mut self.0) {
            eprintln!("cannot stop a test program: {error}");
        }
    }
}

/// Start a viewer and read the lines that it prints.
pub(super) fn lines(command: &mut Command) -> Result<(Running, mpsc::Receiver<String>)> {
    let mut viewer = Running(
        command
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let pipe = viewer.0.stdout.take().ok_or("viewer stdout")?;
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(pipe)
            .lines()
            .map_while(std::result::Result::ok)
        {
            if send.send(line).is_err() {
                return;
            }
        }
    });
    Ok((viewer, receive))
}

/// Start a viewer and wait for the address that it prints.
pub(super) fn start(command: &mut Command, limit: Duration) -> Result<(Running, String)> {
    let (viewer, receive) = lines(command)?;
    let pattern = regex::Regex::new(r"http://127\.0\.0\.1:\d+")?;
    let deadline = Instant::now() + limit;
    let mut printed = String::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let line = receive
            .recv_timeout(left)
            .map_err(|error| format!("{command:?} printed no address: {error}\n{printed}"))?;
        if let Some(found) = pattern.find(&line) {
            return Ok((viewer, found.as_str().to_owned()));
        }
        printed.push_str(&line);
    }
}

fn call(url: &str) -> Result<ureq::http::Response<ureq::Body>> {
    Ok(ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .call()?)
}
pub(super) fn get(url: &str) -> Result<String> {
    let mut response = call(url)?;
    ensure!(response.status() == 200, "{url}: {}", response.status());
    Ok(response.body_mut().read_to_string()?)
}
/// Send JSON to the local API and read the JSON of an accepted request.
pub(super) fn post(url: &str, body: &Value) -> Result<Value> {
    let mut response = ureq::post(url)
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .header("content-type", "application/json")
        .send(body.to_string())?;
    Ok(serde_json::from_str(
        &response.body_mut().read_to_string()?,
    )?)
}
fn typed(url: &str) -> Result<(String, ureq::http::Response<ureq::Body>)> {
    let response = call(url)?;
    ensure!(response.status() == 200, "{url}: {}", response.status());
    let kind = response.headers().get("content-type").ok_or("no type")?;
    Ok((kind.to_str()?.to_owned(), response))
}
/// The type of a served file, whose bytes stay unread.
pub(super) fn kind(url: &str) -> Result<String> {
    Ok(typed(url)?.0)
}
/// The type and the bytes of a served file.
pub(super) fn file(url: &str) -> Result<(String, Vec<u8>)> {
    let (kind, mut response) = typed(url)?;
    Ok((kind, response.body_mut().read_to_vec()?))
}
/// The model API also describes a refused request as JSON.
pub(super) fn read(url: &str) -> Result<Value> {
    let text = call(url)?
        .body_mut()
        .with_config()
        .limit(256 * 1024 * 1024)
        .read_to_string()?;
    Ok(serde_json::from_str(&text).map_err(|error| format!("{url}: {error}: {text}"))?)
}
pub(super) fn query(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

/// `dui open` serves the GPUI WebAssembly bundle when one is configured or embedded, and an
/// HTML page with a root element otherwise.
pub(super) fn shell(url: &str) -> Result<&'static str> {
    let (kind, html) = file(url)?;
    ensure!(kind.starts_with("text/html"), "{url}: {kind}");
    let html = String::from_utf8(html)?;
    let has = |names: &[&str]| names.iter().any(|name| html.contains(name));
    let root = has(&["<div id=\"root\"></div>", "<div id='root'></div>"]);
    let gpui = has(&["dui-render-gpui-web", "id=\"tools\"", "id='tools'"]);
    match (gpui, root) {
        (true, false) => Ok("gpui"),
        (false, true) => Ok("canvas"),
        _ => Err(format!("{url}: expected one viewer (GPUI {gpui}, root element {root})").into()),
    }
}

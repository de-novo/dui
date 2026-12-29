//! One page of an isolated headless Chrome, driven over its debugging pipe.
//! Chrome only starts for an explicit capture or verification command.
use crate::Result;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// A blocked main thread cannot answer an evaluation or finish a navigation.
const ANSWER: Duration = Duration::from_secs(15);
const START: Duration = Duration::from_secs(30);

pub(crate) fn find() -> Result<PathBuf> {
    env::var_os("DUI_CHROMIUM")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain(
            [
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "/usr/bin/google-chrome",
                "/usr/bin/chromium",
                "/usr/bin/chromium-browser",
            ]
            .map(PathBuf::from),
        )
        .find(|path| path.exists())
        .ok_or_else(|| "Chrome/Chromium binary not found; set DUI_CHROMIUM".into())
}

pub struct Event {
    pub method: String,
    pub params: Value,
}

/// Answers the page's events while a command waits, for example its requests.
pub(crate) type Handler<'a> = Box<dyn FnMut(&Event) -> Result<Option<(&'static str, Value)>> + 'a>;

pub struct Page<'a> {
    chrome: Child,
    input: Option<ChildStdin>,
    messages: Receiver<Value>,
    session: Option<String>,
    next: u64,
    handler: Handler<'a>,
    errors: fs::File,
    // Removed after Chrome has stopped writing to it.
    profile: Option<TempDir>,
}

impl<'a> Page<'a> {
    pub(crate) fn open(options: &[&str], handler: Handler<'a>) -> Result<Self> {
        Self::launch(options, handler, false)
    }

    pub(crate) fn launch(options: &[&str], handler: Handler<'a>, gpu: bool) -> Result<Self> {
        let born = Instant::now();
        let profile = tempfile::Builder::new()
            .prefix("dui-viewer-verify-")
            .tempdir()?;
        let mut errors = tempfile::tempfile()?;
        // Chrome reads descriptor 3 and writes descriptor 4. `exec` keeps the process ID.
        let mut chrome = Command::new("sh")
            .args(["-c", r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#])
            .arg(find()?)
            .args((!gpu).then_some("--disable-gpu"))
            .args([
                "--headless",
                "--no-sandbox",
                "--no-first-run",
                "--use-mock-keychain",
                "--password-store=basic",
                "--no-startup-window",
                "--disable-dev-shm-usage",
                "--remote-debugging-pipe",
            ])
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(errors.try_clone()?)
            .spawn()?;
        let input = chrome.stdin.take();
        let output = chrome.stdout.take().ok_or("Missing Chrome output")?;
        let (sender, messages) = channel();
        thread::spawn(move || {
            for message in BufReader::new(output).split(0) {
                let Ok(message) = message else { return };
                if let Ok(value) = serde_json::from_slice(&message)
                    && sender.send(value).is_err()
                {
                    return;
                }
            }
        });
        errors.flush()?;
        let mut page = Self {
            chrome,
            input,
            messages,
            session: None,
            next: 1,
            handler,
            errors,
            profile: Some(profile),
        };
        let target = page.request("Target.createTarget", json!({"url":"about:blank"}), START)?;
        let attached = page.call(
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
        )?;
        page.session = Some(
            attached["sessionId"]
                .as_str()
                .ok_or("Chrome did not attach to the page")?
                .to_owned(),
        );
        page.call("Page.enable", json!({}))?;
        eprintln!("probe: page ready after {:?}", born.elapsed());
        Ok(page)
    }

    fn send(&mut self, method: &str, params: &Value) -> Result<u64> {
        let id = self.next;
        self.next += 1;
        let mut message = json!({"id":id,"method":method,"params":params});
        if let Some(session) = &self.session {
            message["sessionId"] = session.as_str().into();
        }
        let mut bytes = serde_json::to_vec(&message)?;
        bytes.push(0);
        self.input
            .as_mut()
            .ok_or("Chrome is closed")?
            .write_all(&bytes)?;
        Ok(id)
    }

    /// Takes the next message, or `None` once the deadline passed.
    fn receive(&mut self, deadline: Instant) -> Result<Option<Value>> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.messages.recv_timeout(left) {
            Ok(message) => Ok(Some(message)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => {
                let mut log = String::new();
                self.errors.seek(SeekFrom::Start(0))?;
                let _ = (&self.errors).take(4096).read_to_string(&mut log);
                Err(format!("Chrome exited\n{}", log.trim()).into())
            }
        }
    }

    fn handle(&mut self, message: &mut Value) -> Result {
        if let Some(method) = message["method"].as_str() {
            let event = Event {
                method: method.to_owned(),
                params: message["params"].take(),
            };
            // Chrome cancels a request on its own, so a refused reply is not a failure.
            if let Some((method, params)) = (self.handler)(&event)? {
                self.send(method, &params)?;
            }
        }
        Ok(())
    }

    fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let deadline = Instant::now() + timeout;
        let id = self.send(method, &params)?;
        while let Some(mut message) = self.receive(deadline)? {
            if message["id"] != id {
                self.handle(&mut message)?;
                continue;
            }
            if let Some(error) = message.get("error") {
                let reason = error["message"].as_str().unwrap_or(method);
                return Err(format!("{method}: {reason}").into());
            }
            return Ok(message["result"].take());
        }
        Err(format!("Chrome request timed out: {method}").into())
    }

    pub(crate) fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.request(method, params, ANSWER)
    }

    /// Answers the page's events for a while.
    pub(crate) fn wait(&mut self, time: Duration) -> Result {
        let deadline = Instant::now() + time;
        while let Some(mut message) = self.receive(deadline)? {
            self.handle(&mut message)?;
        }
        Ok(())
    }

    pub(crate) fn evaluate(&mut self, expression: &str) -> Result<Value> {
        let mut reply = self.call(
            "Runtime.evaluate",
            json!({"expression":expression,"awaitPromise":true,"returnByValue":true}),
        )?;
        if let Some(exception) = reply.get("exceptionDetails") {
            return Err(exception.to_string().into());
        }
        Ok(reply["result"]["value"].take())
    }

    pub fn screenshot(&mut self) -> Result<Vec<u8>> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let reply = self.call(
            "Page.captureScreenshot",
            json!({"format":"png","captureBeyondViewport":false}),
        )?;
        Ok(STANDARD.decode(reply["data"].as_str().ok_or("Missing screenshot")?)?)
    }
}

impl Drop for Page<'_> {
    fn drop(&mut self) {
        let closing = Instant::now();
        // Chrome exits when its pipe closes. Its helpers can still write the profile briefly.
        self.input = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && matches!(self.chrome.try_wait(), Ok(None)) {
            thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "probe: exited by itself {:?} after {:?}",
            self.chrome.try_wait(),
            closing.elapsed()
        );
        let _ = self.chrome.kill();
        let _ = self.chrome.wait();
        for _ in 0..20 {
            let removed = self
                .profile
                .as_ref()
                .is_none_or(|profile| fs::remove_dir_all(profile.path()).is_ok());
            if removed {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        self.profile = None;
        eprintln!("probe: closed after {:?}", closing.elapsed());
    }
}

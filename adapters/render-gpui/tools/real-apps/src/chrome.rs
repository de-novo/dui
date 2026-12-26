//! A headless Chrome that is driven over a pipe, one tab at a time.

use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

const ANSWER_TIME: Duration = Duration::from_secs(40);

pub struct Chrome {
    child: Child,
    input: ChildStdin,
    messages: Receiver<Value>,
    next: u64,
    profile: PathBuf,
    /// What the page did since [`Chrome::take_events`] was last called.
    events: Vec<Value>,
}

impl Drop for Chrome {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

impl Chrome {
    pub fn start(program: &str, options: &[&str]) -> Result<Self, String> {
        let profile = std::env::temp_dir().join(format!("real-apps-{}", std::process::id()));
        // Chrome reads commands from descriptor 3 and answers on 4; the shell puts the pipes there.
        let mut child = Command::new("/bin/sh")
            .args([
                "-c",
                r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null 2>&1"#,
                program,
            ])
            .args([
                "--headless",
                "--remote-debugging-pipe",
                "--no-first-run",
                "--no-startup-window",
                "--use-mock-keychain",
                "--password-store=basic",
                "--disable-extensions",
                "--disable-background-networking",
                "--disable-sync",
                "--hide-scrollbars",
                "--force-device-scale-factor=1",
                "--lang=en-US",
            ])
            .args(options)
            .arg(format!("--user-data-dir={}", profile.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{program}: {error}"))?;
        let input = child.stdin.take().ok_or("no pipe to Chrome")?;
        let output = child.stdout.take().ok_or("no pipe from Chrome")?;
        let (send, messages) = channel();
        thread::spawn(move || {
            for frame in BufReader::new(output).split(0) {
                let message = frame
                    .ok()
                    .and_then(|bytes| serde_json::from_slice(&bytes).ok());
                let Some(message) = message else { break };
                if send.send(message).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            messages,
            next: 0,
            profile,
            events: Vec::new(),
        })
    }

    pub fn call(
        &mut self,
        tab: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(tab) = tab {
            message["sessionId"] = json!(tab);
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        self.input
            .write_all(&bytes)
            .and_then(|()| self.input.flush())
            .map_err(|error| format!("{method}: {error}"))?;
        let end = Instant::now() + ANSWER_TIME;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let mut message = self
                .messages
                .recv_timeout(left)
                .map_err(|error| format!("{method}: {error}"))?;
            if message["id"].as_u64() != Some(id) {
                self.events.push(message);
                continue;
            }
            if let Some(error) = message.get("error") {
                return Err(format!("{method}: {error}"));
            }
            return Ok(message["result"].take());
        }
    }

    pub fn take_events(&mut self) -> Vec<Value> {
        while let Ok(message) = self.messages.try_recv() {
            self.events.push(message);
        }
        std::mem::take(&mut self.events)
    }

    /// The value of an expression, awaited when it is a promise.
    pub fn evaluate(&mut self, tab: &str, expression: &str) -> Result<Value, String> {
        let params =
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true });
        let mut answer = self.call(Some(tab), "Runtime.evaluate", params)?;
        if let Some(thrown) = answer.get("exceptionDetails") {
            return Err(format!(
                "the page threw: {}",
                thrown["exception"]["description"]
            ));
        }
        Ok(answer["result"]["value"].take())
    }
}

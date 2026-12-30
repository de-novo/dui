//! A headless Chrome for the development checks, one command at a time.

use crate::{
    cdp::{CdpWriter, read_cdp_message},
    process::BrowserProcess,
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Child,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};

const ANSWER_TIME: Duration = Duration::from_secs(40);

const ARGS: [&str; 11] = [
    "--headless",
    "--remote-debugging-pipe",
    "--no-first-run",
    "--no-startup-window",
    "--use-mock-keychain",
    "--password-store=basic",
    "--disable-extensions",
    "--disable-background-networking",
    "--disable-sync",
    "--force-device-scale-factor=1",
    "--lang=en-US",
];

pub struct Chrome {
    child: Child,
    writer: CdpWriter,
    messages: Receiver<Result<Value, String>>,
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
        static STARTED: AtomicU64 = AtomicU64::new(0);
        let count = STARTED.fetch_add(1, Ordering::Relaxed);
        let profile =
            std::env::temp_dir().join(format!("dui-chrome-{}-{count}", std::process::id()));
        let args = [&ARGS, options].concat();
        // The channel below keeps the time, so the pipe itself may wait for ever.
        let BrowserProcess {
            child,
            stream,
            mut reader,
        } = BrowserProcess::spawn(Path::new(program), "dui-chrome", &args, &profile, None)
            .map_err(|error| format!("{program}: {error}"))?;
        let (send, messages) = channel();
        thread::spawn(move || {
            let mut pending = Vec::new();
            loop {
                let message = read_cdp_message("a command", ANSWER_TIME, &mut reader, &mut pending);
                let ended = message.is_err();
                if send.send(message).is_err() || ended {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            writer: CdpWriter::new(stream),
            messages,
            profile,
            events: Vec::new(),
        })
    }

    /// Opens an empty tab and returns the session that commands it.
    pub fn open_tab(&mut self) -> Result<String, String> {
        let target = self.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
        let attached = self.call(
            None,
            "Target.attachToTarget",
            json!({"targetId": target["targetId"], "flatten": true}),
        )?;
        let session = attached["sessionId"].as_str();
        Ok(session.ok_or("Chrome gave no session")?.to_owned())
    }

    pub fn call(
        &mut self,
        tab: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        let id = self.writer.send(tab, method, params)?;
        let end = Instant::now() + ANSWER_TIME;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let mut message = match self.messages.recv_timeout(left) {
                Ok(message) => message.map_err(|error| format!("{method}: {error}"))?,
                Err(RecvTimeoutError::Timeout) => {
                    let seconds = ANSWER_TIME.as_secs();
                    return Err(format!(
                        "Chromium did not answer {method} within {seconds} s"
                    ));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("Chromium disconnected during {method}"));
                }
            };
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
        self.events.extend(self.messages.try_iter().flatten());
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

#[cfg(test)]
mod tests {
    use super::Chrome;
    use serde_json::json;
    use std::{fs, os::unix::fs::PermissionsExt};

    /// A program that says `says` on the pipe of the answers once it has read a command, and
    /// then ends.
    fn chrome(says: &str) -> (tempfile::TempDir, Chrome) {
        let dir = tempfile::tempdir().expect("directory");
        let program = dir.path().join("browser");
        let script = format!("#!/bin/sh\nhead -c 1 <&3 >/dev/null\nprintf '{says}' >&4\n");
        fs::write(&program, script).expect("program");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("mode");
        let chrome = Chrome::start(program.to_str().expect("path"), &[]).expect("start");
        (dir, chrome)
    }

    #[test]
    fn an_answer_is_matched_by_its_number_and_events_are_kept() {
        let (_dir, mut chrome) = chrome(
            r#"{"method":"Page.first"}\0{"id":1,"result":{"ok":true}}\0{"method":"Page.second"}\0"#,
        );
        let answer = chrome.call(None, "Page.enable", json!({}));
        assert_eq!(answer, Ok(json!({"ok": true})));
        let error = chrome
            .call(None, "Page.next", json!({}))
            .expect_err("ended");
        assert!(error.contains("Page.next"), "{error}");
        // The last event may still be on its way when the browser has already ended.
        let mut events = Vec::new();
        for _ in 0..500 {
            events.extend(chrome.take_events());
            if events.len() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let methods: Vec<_> = events.iter().map(|event| &event["method"]).collect();
        assert_eq!(methods, ["Page.first", "Page.second"]);
        assert!(chrome.take_events().is_empty());
    }

    #[test]
    fn a_refused_command_and_a_script_that_throws_are_errors() {
        let (_dir, mut refused) = chrome(r#"{"id":1,"error":{"message":"no such page"}}\0"#);
        let error = refused.call(None, "Page.navigate", json!({}));
        let error = error.expect_err("refused");
        assert!(
            error.contains("Page.navigate") && error.contains("no such page"),
            "{error}"
        );

        let thrown = r#"{"id":1,"result":{"result":{},"exceptionDetails":{"exception":{"description":"boom"}}}}\0"#;
        let (_dir, mut page) = chrome(thrown);
        let error = page.evaluate("tab", "fail()").expect_err("thrown");
        assert_eq!(error, "the page threw: \"boom\"");
    }

    #[test]
    fn two_browsers_of_one_process_have_their_own_profile() {
        let ((_a, first), (_b, second)) = (chrome(""), chrome(""));
        assert_ne!(first.profile, second.profile);
    }
}

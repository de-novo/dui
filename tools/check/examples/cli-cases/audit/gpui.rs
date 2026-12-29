//! Read the viewer's actual state and network events through the local DevTools protocol.
use super::{Command, Duration, Result, Running, Stdio, Value, browser, json, string, thread};
use std::{collections::BTreeMap, time::Instant};

#[cfg(windows)]
#[path = "windows.rs"]
mod windows;
#[cfg(windows)]
use windows::Transport;

#[cfg(unix)]
struct Transport {
    writer: std::os::unix::net::UnixStream,
    reader: std::io::BufReader<std::os::unix::net::UnixStream>,
}
#[cfg(unix)]
impl Transport {
    fn send(&mut self, bytes: &[u8]) -> Result<()> {
        use std::io::Write;
        self.writer.write_all(bytes)?;
        self.writer.write_all(&[0])?;
        Ok(())
    }
    fn receive(&mut self, _deadline: Instant) -> Result<Vec<u8>> {
        use std::io::BufRead;
        let mut bytes = Vec::new();
        self.reader.read_until(0, &mut bytes)?;
        if bytes.pop() != Some(0) {
            return Err("Chrome disconnected".into());
        }
        Ok(bytes)
    }
}

#[derive(Default)]
struct Events {
    requests: BTreeMap<String, String>,
}
impl Events {
    fn record(&mut self, origin: &str, message: &Value) -> Result<()> {
        let p = &message["params"];
        let id = p["requestId"].as_str().unwrap_or_default();
        let local = |url: &str| {
            url.strip_prefix(origin)
                .is_some_and(|rest| rest.starts_with('/'))
        };
        match message["method"].as_str() {
            Some("Network.requestWillBeSent") => {
                if let Some(url) = p["request"]["url"].as_str() {
                    self.requests.insert(id.into(), url.into());
                }
            }
            Some("Network.responseReceived") => {
                let r = &p["response"];
                if r["url"].as_str().is_some_and(local)
                    && r["status"].as_f64().is_some_and(|s| s >= 400.0)
                {
                    return Err(format!("HTTP error: {r}").into());
                }
            }
            Some("Network.loadingFailed") => {
                if p["canceled"] != true
                    && self.requests.get(id).is_some_and(|u| local(u))
                    && !p["errorText"]
                        .as_str()
                        .unwrap_or_default()
                        .contains("ERR_ABORTED")
                {
                    return Err(format!("network error: {p}").into());
                }
            }
            Some("Runtime.consoleAPICalled") if p["type"] == "error" => {
                return Err(format!("console error: {p}").into());
            }
            Some("Runtime.exceptionThrown") => return Err(format!("exception: {p}").into()),
            Some("Log.entryAdded") if p["entry"]["level"] == "error" => {
                return Err(format!("log error: {p}").into());
            }
            _ => (),
        }
        Ok(())
    }
}
pub(super) fn verify(origin: &str, page: &str) -> Result<()> {
    let profile = tempfile::tempdir()?;
    let timeout = Duration::from_secs(30);
    #[cfg(unix)]
    let (mut transport, mut cmd) = {
        use std::{
            io::BufReader,
            os::{fd::OwnedFd, unix::net::UnixStream},
        };
        let (socket, chrome) = UnixStream::pair()?;
        socket.set_read_timeout(Some(timeout))?;
        socket.set_write_timeout(Some(timeout))?;
        let transport = Transport {
            reader: BufReader::new(socket.try_clone()?),
            writer: socket,
        };
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                r#"exec "$@" 3<&0 4>&1 </dev/null >/dev/null"#,
                "audit",
            ])
            .arg(browser()?)
            .arg("--remote-debugging-pipe")
            .stdin(Stdio::from(OwnedFd::from(chrome.try_clone()?)))
            .stdout(Stdio::from(OwnedFd::from(chrome)));
        (transport, command)
    };
    #[cfg(windows)]
    let mut cmd = {
        let mut command = Command::new(browser()?);
        command
            .args([
                "--remote-debugging-address=127.0.0.1",
                "--remote-debugging-port=0",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        command
    };
    cmd.args([
        "--headless",
        "--no-sandbox",
        "--no-first-run",
        "--use-mock-keychain",
        "--password-store=basic",
        "--no-startup-window",
        "--disable-extensions",
        "--disable-dev-shm-usage",
        "--window-size=1440,920",
        "--force-device-scale-factor=1",
        "--hide-scrollbars",
    ])
    .arg(format!("--user-data-dir={}", profile.path().display()));
    if cfg!(target_os = "linux") {
        cmd.args(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]);
    }
    let _browser = Running(cmd.spawn()?);
    drop(cmd);
    #[cfg(windows)]
    let transport = Transport::connect(profile.path(), timeout)?;
    let mut events = Events::default();
    let mut id = 0_u64;
    let mut call = |session: Option<&str>, method: &str, params: Value| -> Result<Value> {
        id += 1;
        let mut frame = json!({"id":id,"method":method,"params":params});
        if let Some(s) = session {
            frame["sessionId"] = json!(s);
        }
        transport.send(&serde_json::to_vec(&frame)?)?;
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let msg: Value = serde_json::from_slice(&transport.receive(deadline)?)?;
            if msg["id"] == id {
                if let Some(err) = msg.get("error") {
                    return Err(format!("{method}: {err}").into());
                }
                return Ok(msg["result"].clone());
            }
            events.record(origin, &msg)?;
        }
        Err(format!("{method} timed out").into())
    };
    let target = call(None, "Target.createTarget", json!({"url":"about:blank"}))?;
    let attached = call(
        None,
        "Target.attachToTarget",
        json!({"targetId":target["targetId"],"flatten":true}),
    )?;
    let session = Some(string(&attached["sessionId"]));
    for method in [
        "Page.enable",
        "Network.enable",
        "Runtime.enable",
        "Log.enable",
    ] {
        call(session, method, json!({}))?;
    }
    call(
        session,
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1440,"height":920,"deviceScaleFactor":1,"mobile":false}),
    )?;
    call(session, "Page.navigate", json!({"url":page}))?;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let reply = call(
            session,
            "Runtime.evaluate",
            json!({"expression":"document.documentElement?.dataset?.duiGpui","returnByValue":true,"awaitPromise":true}),
        )?;
        assert!(reply.get("exceptionDetails").is_none(), "{reply}");
        let state: Value = serde_json::from_str(reply["result"]["value"].as_str().unwrap_or("{}"))?;
        assert!(
            state["error"].is_null() || state["error"] == "" || state["error"] == false,
            "{state}"
        );
        if state["ready"] == true
            && state["renderer"] == "gpui"
            && ["cards", "openComments"]
                .iter()
                .all(|k| state[k].as_u64().is_some_and(|v| v >= 1))
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("GPUI audit timed out: {state}").into());
        }
        thread::sleep(Duration::from_millis(80));
    }
}

#[cfg(test)]
mod tests {
    use super::{Events, json};
    #[test]
    fn local_failures_and_console_errors_are_blockers() {
        let mut events = Events::default();
        let origin = "http://127.0.0.1:1234";
        for (method, params, fail) in [
            (
                "Network.requestWillBeSent",
                json!({"requestId":"1","request":{"url":format!("{origin}/run")}}),
                false,
            ),
            (
                "Network.loadingFailed",
                json!({"requestId":"1","canceled":true}),
                false,
            ),
            (
                "Network.loadingFailed",
                json!({"requestId":"1","errorText":"net::ERR_ABORTED"}),
                false,
            ),
            (
                "Network.loadingFailed",
                json!({"requestId":"1","errorText":"connection refused"}),
                true,
            ),
            (
                "Network.responseReceived",
                json!({"response":{"url":format!("{origin}5/data"),"status":503}}),
                false,
            ),
            (
                "Network.responseReceived",
                json!({"response":{"url":format!("{origin}/data"),"status":404}}),
                true,
            ),
            ("Runtime.consoleAPICalled", json!({"type":"error"}), true),
            ("Runtime.exceptionThrown", json!({}), true),
            ("Log.entryAdded", json!({"entry":{"level":"error"}}), true),
        ] {
            assert_eq!(
                events
                    .record(origin, &json!({"method":method,"params":params}))
                    .is_err(),
                fail,
                "{method} {params}"
            );
        }
    }
}

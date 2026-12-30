//! Opt-in checks of a local GPUI WebAssembly viewer served by the shipped CLI.
mod gates;
mod open;
mod routes;
mod visits;
use super::{Path, Reference, Result, Value, json};
use crate::{
    loopback,
    served_page::{local_origin, server_at},
};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};
use url::Url;

pub(super) struct Serving {
    child: Child,
    _on_interrupt: crate::interrupt::Guard,
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Serving {
    fn guard(child: Child) -> Self {
        Self {
            _on_interrupt: crate::interrupt::kill_on_interrupt(child.id()),
            child,
        }
    }

    pub(super) fn start(
        binary: &Path,
        home: &Path,
        run: &Path,
        server: Option<u16>,
    ) -> Result<(Self, Url)> {
        let mut command = Command::new(binary);
        command.args(["--offline", "serve"]);
        Self::launch(command, home, run, server)
    }

    fn launch(
        mut command: Command,
        home: &Path,
        run: &Path,
        server: Option<u16>,
    ) -> Result<(Self, Url)> {
        command
            .env("HOME", home)
            // The browser that it is compared with is in this zone too.
            .env("TZ", "UTC")
            .arg(run)
            .args(["--port", "0", "--viewer", "gpui"]);
        if let Some(port) = server {
            command
                .arg("--server")
                .arg(format!("http://127.0.0.1:{port}"));
        } else {
            command.arg("--no-execute");
        }
        Self::spawn(&mut command)
    }

    fn spawn(command: &mut Command) -> Result<(Self, Url)> {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut process = Self::guard(child);
        let log = process.child.stdout.take().ok_or("no viewer output")?;
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut lines = BufReader::new(log).lines();
            let _ = sender.send(lines.next());
            for line in lines {
                if line.is_err() {
                    break;
                }
            }
        });
        let message = receiver
            .recv_timeout(Duration::from_secs(30))?
            .ok_or("no local URL")??;
        let url = local_origin(message.trim())?;
        Ok((process, url))
    }
}

pub(super) fn archive(origin: &Url, expected: &str) -> Result<(Url, String)> {
    let server = server_at(origin).ok_or("missing loopback address")?;
    let reply = loopback::get(server, "/archive/runs.json", "fetch")?;
    let runs: Vec<Value> = serde_json::from_slice(&reply.body)?;
    let [run] = runs.as_slice() else {
        return Err("expected exactly one isolated run".into());
    };
    if run["id"].is_string() && run["id"] != expected {
        return Err("the viewer returned a different run".into());
    }
    let key = run["key"].as_str().ok_or("archive has no key")?;
    let mut url = origin.clone();
    url.query_pairs_mut()
        .append_pair("reports", "all")
        .append_pair("archive", &format!("/archive/{key}/graph.json"));
    Ok((url, key.to_owned()))
}

pub(super) fn state(page: &mut Reference<'_>) -> Result<Option<Value>> {
    // Navigation can replace the document between querying the root node
    // and reading its attributes. Read both from one browser snapshot.
    let document = page.call("DOM.getDocument", json!({"depth":1}))?;
    state_in(&document)
}

fn state_in(document: &Value) -> Result<Option<Value>> {
    let root = document.get("root").ok_or("missing viewer document")?;
    let Some(html) = root["children"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|node| node["localName"] == "html"))
    else {
        return Ok(None);
    };
    let attributes = html["attributes"]
        .as_array()
        .ok_or("missing root attributes")?;
    let (pairs, remainder) = attributes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("unpaired viewer attribute".into());
    }
    pairs
        .iter()
        .find(|pair| pair[0] == "data-dui-gpui")
        .map(|pair| {
            Ok(serde_json::from_str(
                pair[1].as_str().ok_or("invalid state")?,
            )?)
        })
        .transpose()
}

#[test]
fn navigation_can_have_no_document_element_but_cannot_hide_invalid_reports() -> Result<()> {
    let document = |attributes: Value| {
        json!({"root":{"children":[
            {"nodeName":"html","nodeType":10,"localName":""},
            {"localName":"html","attributes":attributes}
        ]}})
    };
    assert!(state_in(&json!({"root":{"children":[]}}))?.is_none());
    assert!(state_in(&document(json!(["lang", "en"])))?.is_none());
    assert_eq!(
        state_in(&document(json!([
            "lang",
            "en",
            "data-dui-gpui",
            r#"{"ready":true}"#
        ])))?,
        Some(json!({"ready":true}))
    );
    assert!(state_in(&document(json!(["data-dui-gpui", "{"]))).is_err());
    assert!(state_in(&document(json!(["data-dui-gpui"]))).is_err());
    Ok(())
}

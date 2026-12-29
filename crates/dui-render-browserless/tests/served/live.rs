//! Read the raw worker protocol, including facts consumed by the adapter.
use super::{Path, Server, Value, fs};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

pub(super) struct Page {
    child: Child,
    reader: Option<thread::JoinHandle<()>>,
    facts: Receiver<Value>,
    _root: tempfile::TempDir,
    pub server: Server,
}
impl Page {
    pub fn start(server: Server, state: Value, opened_with: Option<&Path>) -> Self {
        let root = tempfile::tempdir().expect("scratch");
        let dir = root.path().canonicalize().expect("root");
        fs::create_dir(dir.join("src")).expect("sources");
        fs::write(dir.join("src/part.ts"), "").expect("source");
        fs::create_dir(dir.join("cwd")).expect("cwd");
        fs::write(dir.join("index.html"), "").expect("html");
        fs::write(dir.join("state.json"), state.to_string()).expect("state");
        let mut cmd = Command::new("node");
        cmd.current_dir(dir.join("cwd"))
            .arg("--experimental-vm-modules")
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../adapters/browserless-execute/worker.mjs"),
            )
            .arg("--html")
            .arg(dir.join("index.html"))
            .arg("--root")
            .arg(&dir)
            .arg("--state-json")
            .arg(dir.join("state.json"))
            .arg("--out")
            .arg(dir.join("out.json"))
            .arg("--base-url")
            .arg(format!("http://{}/", server.address))
            .args(["--served", "--follow"])
            .arg("--project-root")
            .arg(&dir);
        if let Some(path) = opened_with {
            cmd.arg("--opened-with").arg(path);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("worker");
        let (tx, facts) = mpsc::channel();
        let stdout = child.stdout.take().expect("stdout");
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.starts_with('{')
                    && line.contains("\"follow\"")
                    && tx.send(serde_json::from_str(&line).expect("fact")).is_err()
                {
                    break;
                }
            }
        });
        Self {
            child,
            reader: Some(reader),
            facts,
            _root: root,
            server,
        }
    }
    pub fn next(&self) -> Value {
        loop {
            let fact = self
                .facts
                .recv_timeout(Duration::from_secs(15))
                .expect("worker fact");
            if !matches!(
                fact["follow"].as_str(),
                Some("queued" | "heard" | "listens")
            ) {
                return fact;
            }
        }
    }
    pub fn expect(&self, kind: &str) -> Value {
        let fact = self.next();
        assert_eq!(fact["follow"], kind, "{fact}");
        fact
    }
    pub fn opened(&self) -> Value {
        let report = result(&self.expect("opened"));
        self.expect("unchanged");
        report
    }
    pub fn change(&self, data: &str) -> Value {
        self.server.send(data);
        result(&self.expect("changed"))
    }
}
pub(super) fn result(fact: &Value) -> Value {
    let path = fact["result"]
        .as_str()
        .unwrap_or_else(|| panic!("missing result {fact}"));
    serde_json::from_slice(&fs::read(path).expect("report")).expect("json")
}
impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

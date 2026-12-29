use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub(super) struct Page {
    child: Child,
    root: tempfile::TempDir,
    reports: Receiver<Value>,
    deadline: Instant,
}
impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Page {
    pub fn start(
        origin: &str,
        pin: Option<&str>,
        follow: bool,
        state: Value,
        seconds: u64,
    ) -> Self {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let root = tempfile::tempdir().expect("worker root");
        let dir = root.path().canonicalize().expect("absolute root");
        fs::create_dir(dir.join("work")).expect("worker cwd");
        fs::write(dir.join("index.html"), "").expect("html");
        fs::write(dir.join("state.json"), state.to_string()).expect("state");
        let mut cmd = Command::new("node");
        cmd.current_dir(dir.join("work"))
            .args([
                "--import",
                "data:text/javascript,",
                "--experimental-vm-modules",
            ])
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
            .arg(format!("{origin}/"))
            .arg("--served");
        if follow {
            cmd.arg("--follow");
        }
        if let Some(address) = pin {
            cmd.args(["--served-address", address]);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("worker");
        let stdout = child.stdout.take().expect("stdout");
        let (sender, reports) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if !line.starts_with('{') || !line.contains("\"follow\"") {
                    continue;
                }
                let fact: Value = serde_json::from_str(&line).expect("follow report");
                if matches!(
                    fact["follow"].as_str(),
                    Some("queued" | "heard" | "listens")
                ) {
                    continue;
                }
                if sender.send(fact).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            root,
            reports,
            deadline,
        }
    }
    pub fn next(&self) -> Value {
        self.reports
            .recv_timeout(self.deadline.saturating_duration_since(Instant::now()))
            .expect("next worker report")
    }
    pub fn expect(&self, kind: &str) -> Value {
        let fact = self.next();
        assert_eq!(fact["follow"], kind, "{fact}");
        fact
    }
    pub fn within(&self, ms: u64) -> Option<Value> {
        match self.reports.recv_timeout(Duration::from_millis(ms)) {
            Ok(fact) => Some(fact),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => panic!("worker ended"),
        }
    }
    pub fn hang_up(&mut self) {
        drop(self.child.stdin.take());
    }
    pub fn ended(&mut self) {
        assert_eq!(
            self.reports
                .recv_timeout(self.deadline.saturating_duration_since(Instant::now())),
            Err(RecvTimeoutError::Disconnected)
        );
        while self.child.try_wait().expect("worker status").is_none() {
            assert!(Instant::now() < self.deadline, "worker did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    pub fn result(&self, fact: &Value) -> Value {
        let path = fact["result"]
            .as_str()
            .map_or_else(|| self.root.path().join("out.json"), Into::into);
        serde_json::from_slice(&fs::read(path).expect("worker report")).expect("JSON")
    }
}

//! Read the raw protocol of the bundled worker, including facts consumed by the adapter.
use super::{Path, Server, Value, fs, json};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

/// The program that the `dui` binary carries.
const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));
const LIMIT: Duration = Duration::from_secs(30);

pub(super) struct Page {
    pub(super) child: Child,
    reader: Option<thread::JoinHandle<()>>,
    pub(super) facts: Receiver<Value>,
    root: tempfile::TempDir,
    pub server: Server,
}
impl Page {
    /// Follows the page with its own scratch folder as the project.
    pub fn start(server: Server, state: Value, opened_with: Option<&Path>) -> Self {
        Self::launch(server, state, &[], |dir| {
            let mut options = vec!["--project-root".into(), dir.into()];
            if let Some(path) = opened_with {
                options.extend(["--opened-with".into(), path.into()]);
            }
            options
        })
    }
    /// Follows the page without a project, unless `options` name one.
    pub fn follow(server: Server, options: &[OsString]) -> Self {
        Self::launch(server, json!({}), &[], |_| options.to_vec())
    }
    /// `node` goes to the runtime that starts the worker, `options` to the worker.
    pub fn launch(
        server: Server,
        state: Value,
        node: &[&str],
        options: impl FnOnce(&Path) -> Vec<OsString>,
    ) -> Self {
        let root = tempfile::tempdir().expect("scratch");
        let dir = root.path().canonicalize().expect("root");
        for folder in ["src", "cwd", "runtime"] {
            fs::create_dir(dir.join(folder)).expect("folder");
        }
        fs::write(dir.join("src/part.ts"), "").expect("source");
        // The two files that the adapter puts into the private folder of a worker.
        fs::write(dir.join("runtime/worker.js"), WORKER).expect("worker");
        fs::write(dir.join("runtime/xhr-sync-worker.js"), "").expect("stub");
        fs::write(dir.join("index.html"), "").expect("html");
        fs::write(dir.join("state.json"), state.to_string()).expect("state");
        // `rust-dom suites` counts the tests whose output has this line.
        #[cfg(rust_dom)]
        println!("a page runs on the Rust DOM");
        let mut cmd = Command::new("node");
        cmd.current_dir(dir.join("cwd"))
            .args(node)
            .arg("--experimental-vm-modules")
            .arg(dir.join("runtime/worker.js"))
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
            .args(options(&dir));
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
            root,
            server,
        }
    }
    /// The next fact, whatever it says.
    pub fn word(&self) -> Value {
        self.facts.recv_timeout(LIMIT).expect("worker fact")
    }
    /// What the page came to: every word but those that it hears the server.
    pub fn next(&self) -> Value {
        loop {
            let fact = self.word();
            if !matches!(
                fact["follow"].as_str(),
                Some("queued" | "heard" | "listens")
            ) {
                return fact;
            }
        }
    }
    /// Waits until the page has loaded `path`. It says nothing before that.
    pub fn loads(&self, path: &str) {
        let start = Instant::now();
        while !self.loaded().iter().any(|loaded| loaded == path) {
            assert!(start.elapsed() < LIMIT, "{path} was not loaded");
            assert_eq!(
                self.facts.recv_timeout(Duration::from_millis(50)),
                Err(RecvTimeoutError::Timeout),
                "it never comes to rest"
            );
        }
    }
    /// The addresses that the page has loaded so far.
    pub fn loaded(&self) -> Vec<String> {
        let Ok(text) = fs::read_to_string(self.root.path().join("out.json.inputs")) else {
            return Vec::new();
        };
        let origin = format!("http://{}", self.server.address);
        text.split_inclusive('\n')
            .filter(|line| line.ends_with('\n'))
            .map(|line| {
                let input: Value = serde_json::from_str(line).expect("input");
                let url = input["url"].as_str().expect("url");
                let path = url.strip_prefix(&origin).expect("origin");
                path.split(['?', '#']).next().expect("path").to_owned()
            })
            .collect()
    }
    /// The folder that the worker was started in.
    pub fn works_in(&self) -> PathBuf {
        self.root.path().join("cwd")
    }
    /// Ends the worker's caller, as far as the worker can see.
    pub fn hang_up(&mut self) {
        drop(self.child.stdin.take());
    }
    pub fn ended(&mut self) {
        let start = Instant::now();
        while self.child.try_wait().expect("worker status").is_none() {
            assert!(start.elapsed() < LIMIT, "the worker did not end");
            thread::sleep(Duration::from_millis(10));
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

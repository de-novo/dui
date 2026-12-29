//! Conversation with the project's official TypeScript compiler in one Node process.
use super::{
    super::Error,
    kinds::{FIELDS, Numbers},
    tree::{RawNode, Tree},
};
use crate::{failure, replay::io};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

/// Why discovery ends without an inventory.
pub(super) enum Stop {
    /// A reason to report as the only limitation of an empty inventory.
    Limitation(String),
    /// The host process itself could not run.
    Failed(Error),
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Reply {
    error: Option<String>,
    kinds: BTreeMap<String, Value>,
    const_flag: u32,
    nodes: Option<Vec<RawNode>>,
}

pub(super) struct Host {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    numbers: Numbers,
    temp: tempfile::TempDir,
}

fn failed(reason: impl std::fmt::Display) -> Stop {
    Stop::Failed(failure(
        3,
        &format!("discover native JavaScript routes: {reason}"),
    ))
}

fn write_scripts(temp: &Path) -> std::io::Result<std::path::PathBuf> {
    let adapter = temp.join("native-map");
    fs::create_dir_all(&adapter)?;
    let script = adapter.join("discover.mjs");
    fs::write(
        &script,
        include_bytes!("../../../../../adapters/native-map/discover-js.mjs"),
    )?;
    fs::write(
        temp.join("typescript-compiler-discovery.mjs"),
        include_bytes!("../../../../../adapters/typescript-compiler-discovery.mjs"),
    )?;
    Ok(script)
}

impl Host {
    /// Open the compiler that `root` installs for these files. No file is parsed yet.
    pub(super) fn open(root: &str, files: &[String]) -> Result<Self, Stop> {
        let stopped = |error| Stop::Failed(io(error));
        let temp = tempfile::tempdir().map_err(stopped)?;
        let script = write_scripts(temp.path()).map_err(stopped)?;
        let errors = fs::File::create(temp.path().join("stderr")).map_err(stopped)?;
        let mut child = Command::new("node")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(errors)
            .spawn()
            .map_err(failed)?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(failed("the syntax host has no pipes"));
        };
        let mut host = Self {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            numbers: Numbers::new(&BTreeMap::new(), 0),
            temp,
        };
        let reply = host.ask(&json!({"root": root, "files": files, "fields": FIELDS}))?;
        host.numbers = Numbers::new(&reply.kinds, reply.const_flag);
        Ok(host)
    }

    /// The tree of one file, or `None` when the compiler reports a syntax error in it.
    pub(super) fn parse(&mut self, file: &str) -> Result<Option<Tree>, Stop> {
        self.ask(&json!({"file": file}))?
            .nodes
            .map(|nodes| {
                Tree::new(nodes, &self.numbers)
                    .ok_or_else(|| failed("the syntax host sent an incomplete tree"))
            })
            .transpose()
    }

    fn ask(&mut self, request: &Value) -> Result<Reply, Stop> {
        let sent = self
            .stdin
            .as_mut()
            .is_some_and(|stdin| writeln!(stdin, "{request}").is_ok());
        let mut line = String::new();
        if !sent || self.stdout.read_line(&mut line).map_err(failed)? == 0 {
            return Err(self.died());
        }
        let reply: Reply = serde_json::from_str(&line).map_err(failed)?;
        match reply.error {
            Some(reason) => Err(Stop::Limitation(reason)),
            None => Ok(reply),
        }
    }

    fn died(&mut self) -> Stop {
        self.stdin = None;
        let status = self.child.wait();
        let errors = fs::read(self.temp.path().join("stderr")).unwrap_or_default();
        let errors = String::from_utf8_lossy(&errors);
        match (errors.trim(), status) {
            ("", Ok(status)) => failed(format!("the syntax host stopped with {status}")),
            (errors, _) => failed(errors),
        }
    }
}

impl Drop for Host {
    /// The end of its input lets the host close the compiler before it exits.
    fn drop(&mut self) {
        self.stdin = None;
        let _ = self.child.wait();
    }
}

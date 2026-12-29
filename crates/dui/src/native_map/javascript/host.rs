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
    /// One part of a tree. More replies follow until `parsed` arrives.
    nodes: Vec<RawNode>,
    parsed: Option<bool>,
}

pub(super) struct Host {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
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
        use dui_lang_typescript::discovery::{
            DiscoveryOptions, discover_typescript_compiler, loader,
        };
        let discovery = discover_typescript_compiler(
            Path::new(root),
            DiscoveryOptions {
                allow_typescript6: true,
                ..Default::default()
            },
        )
        .map_err(failed)?;
        let compiler = loader(&discovery);
        if compiler.is_null() {
            let reason = discovery["reason"]
                .as_str()
                .unwrap_or("The project's official typescript package is required");
            return Err(Stop::Limitation(
                reason.split('\n').next().unwrap_or_default().to_owned(),
            ));
        }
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
            stdout: Some(BufReader::new(stdout)),
            numbers: Numbers::new(&BTreeMap::new(), 0),
            temp,
        };
        let reply = host.ask(&json!({"files": files, "fields": FIELDS, "compiler": compiler}))?;
        host.numbers = Numbers::new(&reply.kinds, reply.const_flag);
        Ok(host)
    }

    /// The tree of one file, or `None` when the compiler reports a syntax error in it.
    pub(super) fn parse(&mut self, file: &str) -> Result<Option<Tree>, Stop> {
        let mut reply = self.ask(&json!({"file": file}))?;
        let mut nodes = Vec::new();
        while reply.parsed.is_none() {
            nodes.append(&mut reply.nodes);
            reply = self.reply()?;
        }
        if reply.parsed == Some(false) {
            return Ok(None);
        }
        Tree::new(nodes, &self.numbers)
            .map(Some)
            .ok_or_else(|| failed("the syntax host sent an incomplete tree"))
    }

    fn ask(&mut self, request: &Value) -> Result<Reply, Stop> {
        // Node also ends a line at these two characters, which JSON allows inside a string.
        let request = request
            .to_string()
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
        let sent = self
            .stdin
            .as_mut()
            .is_some_and(|stdin| writeln!(stdin, "{request}").is_ok());
        if sent { self.reply() } else { Err(self.died()) }
    }

    fn reply(&mut self) -> Result<Reply, Stop> {
        let mut line = String::new();
        let read = self
            .stdout
            .as_mut()
            .map_or(Ok(0), |stdout| stdout.read_line(&mut line));
        if read.map_err(failed)? == 0 {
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
    /// The end of its input lets the host close the compiler before it exits. A host that still
    /// writes a tree must first lose its reader, or both sides would wait.
    fn drop(&mut self) {
        self.stdout = None;
        self.stdin = None;
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::{super::kinds::Kind, *};

    /// One reply with a whole large tree would pass the longest string that Node can hold.
    #[test]
    fn a_large_tree_comes_in_parts() {
        let source = format!("const sum = [{}]\n", "0,".repeat(25_000));
        let root = super::super::tests::fixture(&[("large.js", &source)], &[]);
        let root = root.path().to_str().expect("path");
        let file = format!("{root}/large.js");
        let mut host = Host::open(root, std::slice::from_ref(&file))
            .ok()
            .expect("host");
        let mut parts = Vec::new();
        let mut reply = host.ask(&json!({"file": file})).ok().expect("reply");
        while reply.parsed.is_none() {
            parts.push(reply.nodes.len());
            reply = host.reply().ok().expect("reply");
        }
        assert_eq!(parts[..2], [10_000, 10_000]);
        assert!(parts.len() == 3 && parts[2] > 5_000, "{parts:?}");
        assert!(matches!(host.parse(&file), Ok(Some(_))));
        // Give up in the middle of a tree. This must end the process, not wait for it forever.
        host.ask(&json!({"file": file})).ok().expect("reply");
        drop(host);
    }

    /// The compiler cannot give every text of a huge file. A gap must not become an exact link.
    #[test]
    fn a_template_without_one_of_its_texts_is_unknown() {
        let source = "const path = `/about${id}/edit`\n";
        let root = super::super::tests::fixture(&[("path.js", source)], &[]);
        let root = root.path().to_str().expect("path");
        let file = format!("{root}/path.js");
        let mut host = Host::open(root, std::slice::from_ref(&file))
            .ok()
            .expect("host");
        let known = |without: Option<&str>, host: &mut Host| {
            let mut nodes = host.ask(&json!({"file": file})).ok().expect("reply").nodes;
            host.reply().ok().expect("end of the tree");
            for node in &mut nodes {
                node.forget_text(without);
            }
            let tree = Tree::new(nodes, &host.numbers).expect("tree");
            let template = tree
                .preorder(Tree::ROOT)
                .into_iter()
                .find(|id| tree.is(*id, Kind::TemplateExpression))
                .expect("template");
            super::super::values::template(&tree, template).is_some()
        };
        assert!(known(None, &mut host));
        assert!(!known(Some("/about"), &mut host));
        assert!(!known(Some("/edit"), &mut host));
    }
}

//! Keep compiler-owned objects in the project's Node process. The syntax
//! adapter uses no inferred types and the discovery path loads no project code.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

pub(super) struct Host {
    child: Child,
    output: BufReader<ChildStdout>,
    _dir: tempfile::TempDir,
    pub vue: bool,
    kinds: Value,
}
impl Drop for Host {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Host {
    pub fn start(app: &Path, locale: bool) -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let script = dir.path().join("model.mjs");
        std::fs::write(
            &script,
            if locale {
                include_str!(concat!(env!("OUT_DIR"), "/vue/discover.mjs"))
            } else {
                include_str!(concat!(env!("OUT_DIR"), "/vue/model.mjs"))
            },
        )
        .map_err(|e| e.to_string())?;
        let mut child = Command::new("node")
            .arg(script)
            .arg(app)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let output = BufReader::new(child.stdout.take().ok_or("missing compiler output")?);
        let mut host = Self {
            child,
            output,
            _dir: dir,
            vue: false,
            kinds: Value::Null,
        };
        if !locale {
            let mut caps = host.call(json!({"op":"compiler"}))?;
            host.vue = caps["vue"] == true;
            host.kinds = caps["kinds"].take();
        }
        Ok(host)
    }
    pub fn call(&mut self, input: Value) -> Result<Value, String> {
        let pipe = self.child.stdin.as_mut().ok_or("compiler input closed")?;
        serde_json::to_writer(&mut *pipe, &input).map_err(|e| e.to_string())?;
        pipe.write_all(b"\n").map_err(|e| e.to_string())?;
        let mut line = String::new();
        if self
            .output
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("Vue compiler host closed its output".into());
        }
        let mut row: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(error) = row["error"].as_str() {
            return Err(error.to_owned());
        }
        if row.get("lists").is_some() {
            let mut result = row["row"]["result"].take();
            if result.is_object() {
                result["lists"] = row["lists"].take();
            }
            return Ok(result);
        }
        Ok(row["result"].take())
    }
    pub fn syntax(&mut self, file: &str, text: &str) -> Result<Tree, String> {
        let rows = if self.kinds.is_null() {
            Value::Null
        } else {
            self.call(json!({"op":"syntax","file":file,"text":text}))?
        };
        Ok(Tree {
            rows,
            kinds: self.kinds.clone(),
            text: text.encode_utf16().collect(),
        })
    }
}

pub(super) struct Tree {
    rows: Value,
    kinds: Value,
    text: Vec<u16>,
}
#[derive(Copy, Clone)]
pub(super) struct Node<'a> {
    tree: &'a Tree,
    row: &'a Value,
}
impl Tree {
    pub fn root(&self) -> Node<'_> {
        Node {
            tree: self,
            row: &self.rows[0],
        }
    }
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        self.rows
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| Node { tree: self, row })
    }
}
impl<'a> Node<'a> {
    pub fn present(self) -> bool {
        !self.row.is_null()
    }
    pub fn is(self, kind: &str) -> bool {
        self.present() && self.row["kind"] == self.tree.kinds[kind]
    }
    pub fn operator(self, kind: &str) -> bool {
        self.row["operator"].is_number() && self.row["operator"] == self.tree.kinds[kind]
    }
    pub fn text(self) -> &'a str {
        self.row["text"].as_str().unwrap_or_default()
    }
    pub fn source(self) -> String {
        let start = self.row["start"].as_u64().unwrap_or_default() as usize;
        let end = self.row["end"].as_u64().unwrap_or_default() as usize;
        String::from_utf16_lossy(self.tree.text.get(start..end).unwrap_or_default())
    }
    fn resolve(self, id: &Value) -> Self {
        let row = id
            .as_u64()
            .map_or(&Value::Null, |i| &self.tree.rows[i as usize]);
        Self {
            tree: self.tree,
            row,
        }
    }
    pub fn get(self, key: &str) -> Self {
        self.resolve(&self.row[key])
    }
    pub fn first(self, key: &str) -> Self {
        self.resolve(&self.row[key][0])
    }
    pub fn list(self, key: &str) -> impl Iterator<Item = Self> + 'a {
        self.row[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(move |id| self.resolve(id))
    }
    pub fn descendants(self) -> Vec<Self> {
        let mut out = vec![self];
        let mut i = 0;
        while i < out.len() {
            out.extend(out[i].list("children"));
            i += 1;
        }
        out.sort_by_key(|n| n.row["start"].as_u64());
        out
    }
}

pub(super) fn children<'a>(lists: &'a Value, node: &Value) -> &'a [Value] {
    node["children"]
        .as_u64()
        .and_then(|index| lists[index as usize].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

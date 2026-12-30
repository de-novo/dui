//! Keep compiler-owned objects in the project's Node process. The syntax
//! adapter uses no inferred types and the discovery path loads no project code.
use crate::typescript::{At, Fields, Parser, Syntax};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
};

/// The fields that the model reads from each kind of node.
pub(super) const FIELDS: Fields = &[
    (
        &[
            "Identifier",
            "NoSubstitutionTemplateLiteral",
            "NumericLiteral",
            "StringLiteral",
        ],
        &["text"],
    ),
    (
        &[
            "AsExpression",
            "ExpressionStatement",
            "NonNullExpression",
            "ParenthesizedExpression",
            "SatisfiesExpression",
        ],
        &["expression"],
    ),
    (
        &["CallExpression", "NewExpression"],
        &["expression", "arguments"],
    ),
    (&["PropertyAccessExpression"], &["expression", "name"]),
    (
        &["ElementAccessExpression"],
        &["expression", "argumentExpression"],
    ),
    (&["BinaryExpression"], &["left", "operatorToken", "right"]),
    (&["PrefixUnaryExpression"], &["operator", "operand"]),
    (&["ArrayLiteralExpression", "NamedImports"], &["elements"]),
    (&["ObjectLiteralExpression"], &["properties"]),
    (
        &["PropertyAssignment", "VariableDeclaration"],
        &["name", "initializer"],
    ),
    (
        &["ArrowFunction", "FunctionExpression", "MethodDeclaration"],
        &["name", "parameters", "body"],
    ),
    (
        &[
            "GetAccessor",
            "Parameter",
            "SetAccessor",
            "ShorthandPropertyAssignment",
        ],
        &["name"],
    ),
    (&["Block", "SourceFile"], &["statements"]),
    (&["VariableStatement"], &["modifiers", "declarationList"]),
    (&["VariableDeclarationList"], &["declarations"]),
    (&["ImportDeclaration"], &["importClause", "moduleSpecifier"]),
    (&["ImportClause"], &["name", "namedBindings"]),
    (&["ImportSpecifier"], &["propertyName", "name"]),
];

pub(super) struct Host<'h> {
    child: Child,
    output: BufReader<ChildStdout>,
    _dir: tempfile::TempDir,
    typescript: Option<&'h Parser<'h>>,
    pub vue: bool,
}
impl Drop for Host<'_> {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl<'h> Host<'h> {
    pub fn start(app: &Path, typescript: Option<&'h Parser<'h>>) -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let script = dir.path().join("model.mjs");
        std::fs::write(
            &script,
            include_str!(concat!(env!("OUT_DIR"), "/vue/model.mjs")),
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
            typescript,
            vue: false,
        };
        host.vue = host.receive()?["vue"] == true;
        Ok(host)
    }
    pub fn call(&mut self, input: Value) -> Result<Value, String> {
        let pipe = self.child.stdin.as_mut().ok_or("compiler input closed")?;
        serde_json::to_writer(&mut *pipe, &input).map_err(|e| e.to_string())?;
        pipe.write_all(b"\n").map_err(|e| e.to_string())?;
        let mut row = self.receive()?;
        if let Some(error) = row["error"].as_str() {
            return Err(error.to_owned());
        }
        let mut result = row["row"]["result"].take();
        if result.is_object() {
            result["lists"] = row["lists"].take();
        }
        Ok(result)
    }
    fn receive(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        let size = self
            .output
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if size == 0 {
            return Err("Vue compiler host closed its output".into());
        }
        serde_json::from_str(&line).map_err(|e| e.to_string())
    }
    /// The syntax of a TypeScript text. It has no nodes without the project's compiler.
    pub fn syntax(&self, text: &str) -> Result<Tree<'h>, String> {
        let parser = self.typescript;
        let syntax = parser.map(|parser| parser.parse("ts", text)).transpose()?;
        Ok(Tree(syntax))
    }
}

pub(super) struct Tree<'h>(Option<Syntax<'h>>);
/// A node, or the absence of one, which has no text, no fields and no kind.
#[derive(Copy, Clone)]
pub(super) struct Node<'a>(Option<At<'a>>);
impl Tree<'_> {
    pub fn root(&self) -> Node<'_> {
        Node(self.0.as_ref().and_then(Syntax::root))
    }
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        let nodes = self.0.iter().flat_map(Syntax::nodes);
        nodes.map(|node| Node(Some(node)))
    }
}
impl<'a> Node<'a> {
    pub fn present(self) -> bool {
        self.0.is_some()
    }
    pub fn is(self, kind: &str) -> bool {
        self.0.is_some_and(|node| node.is(kind))
    }
    pub fn operator(self, kind: &str) -> bool {
        self.0.is_some_and(|node| node.prefix() == Some(kind))
    }
    pub fn text(self) -> &'a str {
        self.0.and_then(|node| node.text()).unwrap_or_default()
    }
    pub fn source(self) -> String {
        self.0.map(|node| node.code()).unwrap_or_default()
    }
    pub fn get(self, key: &str) -> Self {
        Self(self.0.and_then(|node| node.get(key)))
    }
    pub fn first(self, key: &str) -> Self {
        Self(self.list(key).next().and_then(|node| node.0))
    }
    pub fn list(self, key: &str) -> impl Iterator<Item = Self> + use<'a> {
        let list = self.0.map(|node| node.list(key));
        list.into_iter().flatten().map(|node| Self(Some(node)))
    }
    /// The node and all nodes below it.
    pub fn descendants(self) -> Vec<Self> {
        let mut out: Vec<_> = self.0.into_iter().collect();
        let mut i = 0;
        while i < out.len() {
            out.extend(out[i].children());
            i += 1;
        }
        out.into_iter().map(|node| Self(Some(node))).collect()
    }
}

pub(super) fn children<'a>(lists: &'a Value, node: &Value) -> &'a [Value] {
    node["children"]
        .as_u64()
        .and_then(|index| lists[index as usize].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default()
}

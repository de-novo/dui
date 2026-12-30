//! Syntax nodes from the project's parser, in the order in which a visitor enters them.
//! They are ESTree nodes. `crate::vite_typescript` makes them for Vite 7, which has no parser.
use serde::Deserialize;
use serde_json::{Map, Value};

/// A node is a set of fields. A number refers to another node by its index.
pub type Fields = Map<String, Value>;

#[derive(Default, Deserialize)]
pub struct Parsed {
    /// The source has syntax errors.
    pub invalid: bool,
    #[serde(default)]
    pub body: Vec<usize>,
    #[serde(default)]
    pub nodes: Vec<Fields>,
}

pub(super) struct Tree {
    body: Vec<usize>,
    nodes: Vec<Fields>,
}

#[derive(Clone, Copy)]
pub(super) struct Node<'a> {
    tree: &'a Tree,
    pub(super) id: usize,
}

impl Tree {
    pub(super) fn new(parsed: Parsed) -> Self {
        Self {
            body: parsed.body,
            nodes: parsed.nodes,
        }
    }

    pub(super) fn body(&self) -> impl Iterator<Item = Node<'_>> {
        self.body.iter().filter_map(|id| self.node(*id))
    }

    /// Every node in the order in which a visitor enters it.
    pub(super) fn visit(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.nodes.len()).map(|id| Node { tree: self, id })
    }

    fn node(&self, id: usize) -> Option<Node<'_>> {
        (id < self.nodes.len()).then_some(Node { tree: self, id })
    }
}

impl<'a> Node<'a> {
    fn field(self, name: &str) -> Option<&'a Value> {
        self.tree.nodes[self.id].get(name)
    }

    fn link(self, value: &Value) -> Option<Self> {
        self.tree.node(usize::try_from(value.as_u64()?).ok()?)
    }

    pub(super) fn kind(self) -> &'a str {
        self.text("type").unwrap_or_default()
    }

    pub(super) fn text(self, name: &str) -> Option<&'a str> {
        self.field(name)?.as_str()
    }

    pub(super) fn is(self, name: &str) -> bool {
        self.field(name) == Some(&Value::Bool(true))
    }

    pub(super) fn child(self, name: &str) -> Option<Self> {
        self.link(self.field(name)?)
    }

    /// The nodes of a list. An array hole is `None`. A missing list is empty.
    pub(super) fn list(self, name: &str) -> Vec<Option<Self>> {
        let list = self.field(name).and_then(Value::as_array);
        list.into_iter().flatten().map(|v| self.link(v)).collect()
    }

    /// The text of one fixed part of a template literal.
    pub(super) fn cooked(self) -> Option<&'a str> {
        self.child("value")?.text("cooked")
    }
}

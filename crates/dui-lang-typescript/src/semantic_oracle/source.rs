//! The official AST, by opaque handle. Node identity, parent links and traversal
//! order all come from the compiler. No source parser is used here.
use super::{binding::*, regions::Positions};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, ops::Index};

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Node {
    pub id: Id,
    pub kind: String,
    pub text: String,
    pub flags: u64,
    pub pos: i64,
    pub end: i64,
    pub parent: Id,
    pub children: Vec<Id>,
    pub name: Id,
    pub expression: Id,
    pub initializer: Id,
    #[serde(rename = "type")]
    pub ty: Id,
    pub type_name: Id,
    pub body: Id,
    pub operator_token: Id,
    pub left: Id,
    pub right: Id,
    pub when_true: Id,
    pub when_false: Id,
    pub property_name: Id,
    pub module_specifier: Id,
    pub tag_name: Id,
    pub import_clause: Id,
    pub is_type_only: bool,
    pub is_export_equals: bool,
    pub arguments: Vec<Id>,
    pub properties: Vec<Id>,
    pub type_arguments: Vec<Id>,
    pub type_parameters: Vec<Id>,
    pub modifiers: Vec<Id>,
}
impl Node {
    pub fn assertion(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "AsExpression" | "TypeAssertionExpression" | "SatisfiesExpression"
        )
    }
}
#[derive(Default)]
pub(super) struct Source {
    pub file: String,
    pub text: String,
    pub order: Vec<Id>,
    pub nodes: BTreeMap<Id, Node>,
    pub calls: Vec<Id>,
    pub declarations: Vec<Id>,
    pub const_flag: u64,
    pub positions: Positions,
    pub starts: BTreeMap<Id, usize>,
    empty: Node,
}
impl Index<Id> for Source {
    type Output = Node;
    fn index(&self, n: Id) -> &Node {
        self.nodes.get(&n).unwrap_or(&self.empty)
    }
}
impl Source {
    pub fn read(api: &Api<'_>, file: &str) -> Result<Self, String> {
        let mut result = api.get("source", 0);
        let text: String =
            serde_json::from_value(result["text"].take()).map_err(|e| e.to_string())?;
        let nodes: Vec<Node> = serde_json::from_value(result["nodes"].take())
            .map_err(|e| format!("compiler AST: {e}"))?;
        let positions = Positions::new(&text, &[]);
        let mut s = Source {
            file: file.into(),
            text,
            positions,
            const_flag: id(&api.enums["NodeFlags"]["Const"]),
            ..Default::default()
        };
        let pos: Vec<_> = nodes.iter().map(|n| s.clamp(n.pos)).collect();
        let starts = api.call("starts", 0, json!({"args":pos}));
        for (i, n) in nodes.into_iter().enumerate() {
            s.starts.insert(
                n.id,
                starts[i].as_u64().map_or(pos[i], |p| s.clamp(p as i64)),
            );
            if n.kind == "CallExpression" {
                s.calls.push(n.id);
            }
            if n.kind == "VariableDeclaration" {
                s.declarations.push(n.id);
            }
            s.order.push(n.id);
            s.nodes.insert(n.id, n);
        }
        Ok(s)
    }
    pub fn clamp(&self, pos: i64) -> usize {
        (pos.max(0) as usize).min(self.positions.bytes.len().saturating_sub(1))
    }
    pub fn start(&self, n: Id) -> usize {
        self.starts.get(&n).copied().unwrap_or_default()
    }
    pub fn end(&self, n: Id) -> usize {
        self.clamp(self[n].end)
    }
    pub fn location(&self, api: &Api<'_>, n: Id) -> Value {
        let start = self.start(n);
        let p = api.call("position", 0, json!({"arg":start}));
        json!({
            "file": self.file,
            "line": id(&p["line"])+1,
            "column": id(&p["character"])+1,
            "start": self.positions.bytes[start],
            "end": self.positions.bytes[self.end(n)]
        })
    }
    pub fn is_const(&self, n: Id) -> bool {
        let parent = &self[self[n].parent];
        parent.kind == "VariableDeclarationList" && parent.flags & self.const_flag != 0
    }
    pub fn binding(&self, n: Id) -> bool {
        self[n].kind == "VariableDeclaration"
            && self[self[n].name].kind == "Identifier"
            && self[n].initializer != 0
            && self.is_const(n)
    }
    pub fn enclosing(&self, n: Id) -> Id {
        let mut next = self[n].parent;
        while next != 0
            && !matches!(
                self[next].kind.as_str(),
                "FunctionDeclaration"
                    | "ArrowFunction"
                    | "FunctionExpression"
                    | "MethodDeclaration"
            )
        {
            next = self[next].parent;
        }
        next
    }
    pub fn property(&self, n: Id, key: &str) -> bool {
        self[n].kind == "PropertyAccessExpression" && self[self[n].name].text == key
    }
}

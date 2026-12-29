//! The syntax of a file or a declaration, as the compiler gave it.
use super::host::{Enums, Host, Step};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::Path};

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "ref")]
    id: u64,
    kind: u32,
    start: usize,
    end: usize,
    #[serde(default)]
    parent: Option<u64>,
    children: Vec<u64>,
    text: Option<String>,
    /// The fields named in `host::FIELDS`: a node, a list of nodes or a number.
    #[serde(flatten)]
    fields: Map<String, Value>,
}

/// The offsets of the compiler are UTF-16 units.
pub(super) struct Tree {
    pub file: String,
    units: Vec<u16>,
    lines: Vec<usize>,
    rows: Vec<Row>,
    index: HashMap<u64, usize>,
}

#[derive(Deserialize)]
pub(super) struct Read {
    file: String,
    text: String,
    nodes: Vec<Row>,
    #[serde(default)]
    codes: Vec<u64>,
}

/// The start of each line, by the line ends of ECMAScript.
fn lines(units: &[u16]) -> Vec<usize> {
    let mut starts = vec![0];
    for (at, unit) in units.iter().enumerate() {
        let next = units.get(at + 1);
        if matches!(unit, 0x0A | 0x2028 | 0x2029) || (*unit == 0x0D && next != Some(&0x0A)) {
            starts.push(at + 1);
        }
    }
    starts
}

impl Tree {
    fn new(read: Read) -> (Self, Vec<u64>) {
        let units: Vec<u16> = read.text.encode_utf16().collect();
        let index = read.nodes.iter().enumerate();
        let tree = Self {
            file: read.file,
            lines: lines(&units),
            units,
            index: index.map(|(at, row)| (row.id, at)).collect(),
            rows: read.nodes,
        };
        (tree, read.codes)
    }
    /// A file of the program with the codes of its diagnostics.
    pub fn file(host: &Host, name: &str) -> Step<Option<(Self, Vec<u64>)>> {
        let read: Option<Read> = host.ask(&json!({"op":"file","file":name}))?;
        Ok(read.map(Self::new))
    }
    /// The subtree of one node.
    pub fn below(host: &Host, node: u64) -> Step<Option<Self>> {
        let read: Option<Read> = host.ask(&json!({"op":"tree","on":node}))?;
        Ok(read.map(|read| Self::new(read).0))
    }
    /// Every node, a parent before its children.
    pub fn nodes<'t>(&'t self, enums: &'t Enums) -> impl Iterator<Item = At<'t>> {
        self.rows.iter().map(move |row| At {
            tree: self,
            enums,
            row,
        })
    }
    pub fn root<'t>(&'t self, enums: &'t Enums) -> Option<At<'t>> {
        self.nodes(enums).next()
    }
    fn text(&self, start: usize, end: usize) -> String {
        let end = end.min(self.units.len());
        String::from_utf16_lossy(&self.units[start.min(end)..end])
    }
}

/// One node.
#[derive(Clone, Copy)]
pub(super) struct At<'t> {
    tree: &'t Tree,
    enums: &'t Enums,
    row: &'t Row,
}

impl<'t> At<'t> {
    fn at(&self, id: u64) -> Option<Self> {
        let row = &self.tree.rows[*self.tree.index.get(&id)?];
        Some(Self { row, ..*self })
    }
    pub fn id(&self) -> u64 {
        self.row.id
    }
    pub fn file(&self) -> &'t str {
        &self.tree.file
    }
    pub fn kind(&self) -> &'t str {
        self.enums.kind(self.row.kind)
    }
    pub fn is(&self, kind: &str) -> bool {
        self.kind() == kind
    }
    /// The name that the enumeration of the compiler gives for this kind.
    pub fn listed(&self) -> &'t str {
        self.enums.listed(self.row.kind)
    }
    pub fn start(&self) -> usize {
        self.row.start
    }
    pub fn end(&self) -> usize {
        self.row.end
    }
    pub fn line(&self) -> usize {
        self.tree
            .lines
            .partition_point(|line| *line <= self.row.start)
    }
    pub fn span(&self) -> Value {
        json!([self.row.start, self.row.end])
    }
    /// The value of a name or a literal.
    pub fn text(&self) -> Option<&'t str> {
        self.row.text.as_deref()
    }
    /// The code of the node, without the space and comments before it.
    pub fn code(&self) -> String {
        self.tree.text(self.row.start, self.row.end)
    }
    pub fn parent(&self) -> Option<Self> {
        self.at(self.row.parent?)
    }
    pub fn children(&self) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator + 't {
        let node = *self;
        let rows = self.row.children.iter();
        rows.map(move |id| node.at(*id).expect("a child has a row"))
    }
    pub fn get(&self, field: &str) -> Option<Self> {
        self.at(self.row.fields.get(field)?.as_u64()?)
    }
    pub fn list(&self, field: &str) -> impl DoubleEndedIterator<Item = Self> + 't {
        let node = *self;
        let ids = self.row.fields.get(field).and_then(Value::as_array);
        let ids = ids.map(Vec::as_slice).unwrap_or_default();
        ids.iter().filter_map(move |id| node.at(id.as_u64()?))
    }
    pub fn count(&self, field: &str) -> usize {
        let list = self.row.fields.get(field).and_then(Value::as_array);
        list.map_or(0, Vec::len)
    }
    /// The operator of a prefix expression, which is a kind and not a node.
    pub fn prefix(&self) -> Option<&'t str> {
        let operator = self.row.fields.get("operator")?.as_u64()?;
        Some(self.enums.listed(operator as u32))
    }
    pub fn operator(&self) -> &'t str {
        self.get("operatorToken").map_or("", |token| token.kind())
    }
    /// Skips the wrappers of these kinds.
    pub fn inside(self, wrappers: &[&str]) -> Option<Self> {
        let mut node = self;
        while wrappers.contains(&node.kind()) {
            node = node.get("expression")?;
        }
        Some(node)
    }
    /// The expression without parentheses and type assertions.
    pub fn plain(self) -> Option<Self> {
        self.inside(&[
            "ParenthesizedExpression",
            "AsExpression",
            "SatisfiesExpression",
            "NonNullExpression",
        ])
    }
    /// The name of a property as the program sees it.
    pub fn label(&self) -> String {
        self.text().map_or_else(|| self.code(), str::to_owned)
    }
    /// The property of an object literal with this name.
    pub fn property(&self, name: &str) -> Option<Self> {
        self.list("properties").find(|property| {
            matches!(
                property.kind(),
                "PropertyAssignment" | "ShorthandPropertyAssignment" | "MethodDeclaration"
            ) && property.get("name").is_some_and(|own| own.label() == name)
        })
    }
    /// The function that a property holds.
    pub fn function(self) -> Option<Self> {
        if self.is("MethodDeclaration") {
            return Some(self);
        }
        let value = self.get("initializer")?.plain()?;
        matches!(value.kind(), "ArrowFunction" | "FunctionExpression").then_some(value)
    }
    /// The one expression that a function returns.
    pub fn returned(&self) -> Option<Self> {
        let body = self.get("body")?;
        if !body.is("Block") {
            return body.plain();
        }
        let mut returns = body.list("statements").filter(|s| s.is("ReturnStatement"));
        let only = returns.next()?;
        match returns.next() {
            Some(_) => None,
            None => only.get("expression")?.plain(),
        }
    }
    pub fn returned_object(&self) -> Option<Self> {
        self.returned()
            .filter(|value| value.is("ObjectLiteralExpression"))
    }
}

/// A path from the root of the scan, with `..` for a file outside it.
pub(super) fn relative(root: &Path, file: &str) -> String {
    let file = Path::new(file);
    let shared = root.components().zip(file.components());
    let shared = shared.take_while(|(a, b)| a == b).count();
    if shared == 0 {
        return file.to_string_lossy().into_owned();
    }
    let up = root.components().skip(shared).map(|_| "..".into());
    let down = file.components().skip(shared);
    let down = down.map(|part| part.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<String>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_path_outside_the_root_climbs_and_the_root_itself_is_empty() {
        let root = Path::new("/work/app");
        for (file, expected) in [
            ("/work/app/src/a.ts", "src/a.ts"),
            ("/work/lib/b.ts", "../lib/b.ts"),
            ("/work/app2/b.ts", "../app2/b.ts"),
            ("/work/app", ""),
            ("bundled:///lib.dom.d.ts", "bundled:///lib.dom.d.ts"),
        ] {
            assert_eq!(relative(root, file), expected);
        }
    }
    #[test]
    fn every_line_end_of_the_language_starts_one_line() {
        let units: Vec<u16> = "a\r\nb\u{2028}😀\rc\n".encode_utf16().collect();
        assert_eq!(lines(&units), [0, 3, 5, 8, 10]);
    }
}

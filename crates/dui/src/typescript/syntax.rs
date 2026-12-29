//! The syntax of a file or a declaration, as the compiler gave it.
use super::host::{Enums, Host, Step};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

/// A field of a node: another node, a list of nodes, a text or a number.
#[derive(Deserialize)]
#[serde(untagged)]
enum Field {
    Number(u64),
    List(Vec<u64>),
    Text(String),
}

struct Row {
    kind: u32,
    start: usize,
    end: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    fields: Vec<(String, Field)>,
}

/// The offsets of the compiler are UTF-16 units.
pub(super) struct Tree {
    pub file: String,
    units: Vec<u16>,
    lines: Vec<usize>,
    rows: Vec<Row>,
    /// The handle of the first node. The others follow it.
    first: u64,
}

#[derive(Deserialize)]
pub(super) struct Read {
    file: String,
    text: String,
    first: u64,
    nodes: Vec<i64>,
    fields: Vec<(usize, String, Field)>,
    #[serde(default)]
    codes: Vec<u64>,
    #[serde(default)]
    invalid: bool,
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
        let mut rows: Vec<Row> = Vec::with_capacity(read.nodes.len() / 4);
        for (at, [kind, start, end, parent]) in read.nodes.as_chunks::<4>().0.iter().enumerate() {
            let parent = usize::try_from(*parent).ok();
            if let Some(parent) = parent {
                rows[parent].children.push(at);
            }
            rows.push(Row {
                kind: *kind as u32,
                start: *start as usize,
                end: *end as usize,
                parent,
                children: Vec::new(),
                fields: Vec::new(),
            });
        }
        for (at, name, value) in read.fields {
            rows[at].fields.push((name, value));
        }
        let tree = Self {
            file: read.file,
            lines: lines(&units),
            units,
            rows,
            first: read.first,
        };
        (tree, read.codes)
    }
    /// A file of the program with the codes of its diagnostics.
    pub fn file(host: &Host, name: &str) -> Step<Option<(Self, Vec<u64>)>> {
        let read: Option<Read> = host.ask(&json!({"op":"file","file":name}))?;
        Ok(read.map(Self::new))
    }
    /// A file that is read without a program, and whether it has syntax errors.
    pub fn alone(host: &Host, file: &Path) -> Step<(Self, bool)> {
        let read: Option<Read> = host.ask(&json!({"op":"parse","file":file}))?;
        let read = read.ok_or_else(|| super::host::error("the compiler gave no answer"))?;
        let invalid = read.invalid;
        Ok((Self::new(read).0, invalid))
    }
    /// The subtree of one node.
    pub fn below(host: &Host, node: u64) -> Step<Option<Self>> {
        let read: Option<Read> = host.ask(&json!({"op":"tree","on":node}))?;
        Ok(read.map(|read| Self::new(read).0))
    }
    /// Every node, a parent before its children.
    pub fn nodes<'t>(&'t self, enums: &'t Enums) -> impl Iterator<Item = At<'t>> {
        (0..self.rows.len()).map(move |at| At {
            tree: self,
            enums,
            at,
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
pub(crate) struct At<'t> {
    tree: &'t Tree,
    enums: &'t Enums,
    at: usize,
}

impl<'t> At<'t> {
    fn row(&self) -> &'t Row {
        &self.tree.rows[self.at]
    }
    /// The node of a handle, if it is in this tree.
    fn of(&self, id: u64) -> Option<Self> {
        let at = usize::try_from(id.checked_sub(self.tree.first)?).ok()?;
        (at < self.tree.rows.len()).then_some(Self { at, ..*self })
    }
    fn field(&self, name: &str) -> Option<&'t Field> {
        let mut fields = self.row().fields.iter();
        fields.find_map(|(own, value)| (own == name).then_some(value))
    }
    fn ids(&self, name: &str) -> &'t [u64] {
        match self.field(name) {
            Some(Field::List(ids)) => ids,
            Some(Field::Number(_) | Field::Text(_)) | None => &[],
        }
    }
    fn number(&self, name: &str) -> Option<u64> {
        match self.field(name)? {
            Field::Number(number) => Some(*number),
            Field::List(_) | Field::Text(_) => None,
        }
    }
    /// The position of the node in its tree, where a parent comes before its children.
    pub fn index(&self) -> usize {
        self.at
    }
    /// The handle of the node.
    pub fn id(&self) -> u64 {
        self.tree.first + self.at as u64
    }
    pub fn file(&self) -> &'t str {
        &self.tree.file
    }
    pub fn kind(&self) -> &'t str {
        self.enums.kind(self.row().kind)
    }
    pub fn is(&self, kind: &str) -> bool {
        self.kind() == kind
    }
    /// The name that the enumeration of the compiler gives for this kind.
    pub fn listed(&self) -> &'t str {
        self.enums.listed(self.row().kind)
    }
    pub fn start(&self) -> usize {
        self.row().start
    }
    pub fn end(&self) -> usize {
        self.row().end
    }
    pub fn line(&self) -> usize {
        self.tree
            .lines
            .partition_point(|line| *line <= self.row().start)
    }
    pub fn span(&self) -> Value {
        json!([self.row().start, self.row().end])
    }
    /// The value of a name or a literal.
    pub fn text(&self) -> Option<&'t str> {
        match self.field("text")? {
            Field::Text(text) => Some(text),
            Field::Number(_) | Field::List(_) => None,
        }
    }
    /// The code of the node, without the space and comments before it.
    pub fn code(&self) -> String {
        self.tree.text(self.row().start, self.row().end)
    }
    pub fn parent(&self) -> Option<Self> {
        let at = self.row().parent?;
        Some(Self { at, ..*self })
    }
    pub fn children(&self) -> impl ExactSizeIterator<Item = Self> + use<'t> {
        let node = *self;
        let children = self.row().children.iter();
        children.map(move |at| Self { at: *at, ..node })
    }
    pub fn get(&self, field: &str) -> Option<Self> {
        self.of(self.number(field)?)
    }
    pub fn list(&self, field: &str) -> impl Iterator<Item = Self> + use<'t> {
        let node = *self;
        self.ids(field).iter().filter_map(move |id| node.of(*id))
    }
    pub fn count(&self, field: &str) -> usize {
        self.ids(field).len()
    }
    /// Whether the compiler set this flag on the node.
    pub fn flagged(&self, flag: &str) -> bool {
        let flags = self.number("flags").unwrap_or_default();
        flags & self.enums.flag("NodeFlags", flag) != 0
    }
    /// The operator of a prefix expression, which is a kind and not a node.
    pub fn prefix(&self) -> Option<&'t str> {
        let operator = self.number("operator")?;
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

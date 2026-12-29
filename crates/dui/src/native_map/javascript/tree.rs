//! The syntax tree of one source file as the official compiler reports it.
use super::kinds::Numbers;
pub(super) use super::kinds::{Field, Kind};
use serde::Deserialize;
use std::num::NonZeroU32;

pub(super) type NodeId = u32;

/// One node of the host's reply. Positions count UTF-16 units.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawNode {
    kind: u32,
    pos: i64,
    start: i64,
    end: i64,
    flags: u32,
    operator: Option<u32>,
    type_only: bool,
    export_equals: bool,
    text: Option<String>,
    children: Box<[NodeId]>,
    links: Vec<Box<[NodeId]>>,
}

#[cfg(test)]
impl RawNode {
    /// Drop this text, as when the compiler cannot give it.
    pub(super) fn forget_text(&mut self, text: Option<&str>) {
        if text.is_some() && self.text.as_deref() == text {
            self.text = None;
        }
    }
}

struct Node {
    kind: Kind,
    operator: Kind,
    pos: i64,
    start: usize,
    end: usize,
    is_const: bool,
    type_only: bool,
    export_equals: bool,
    parent: Option<NodeId>,
    text: Option<Box<str>>,
    children: Box<[NodeId]>,
    links: Box<[Box<[NodeId]>]>,
}

pub(super) struct Tree {
    nodes: Vec<Node>,
    source: Vec<u16>,
    line_starts: Vec<usize>,
}

fn line_starts(source: &[u16]) -> Vec<usize> {
    let mut starts = vec![0];
    for (at, unit) in source.iter().enumerate() {
        let ends = match unit {
            0x0d => source.get(at + 1) != Some(&0x0a),
            0x0a | 0x2028 | 0x2029 => true,
            _ => false,
        };
        if ends {
            starts.push(at + 1);
        }
    }
    starts
}

impl Tree {
    pub(super) const ROOT: NodeId = 0;

    /// `None` when the list has no root or names a node that it does not contain.
    pub(super) fn new(raw: Vec<RawNode>, numbers: &Numbers) -> Option<Self> {
        let source: Vec<u16> = raw.first()?.text.as_deref()?.encode_utf16().collect();
        let known = |ids: &[NodeId]| ids.iter().all(|id| (*id as usize) < raw.len());
        let complete = raw.iter().all(|node| {
            known(&node.children)
                && node
                    .links
                    .iter()
                    .all(|link| link.split_first().is_some_and(|(_, ids)| known(ids)))
        });
        if !complete {
            return None;
        }
        let mut parents = vec![None; raw.len()];
        for (id, node) in (0..).zip(&raw) {
            for child in &node.children {
                parents[*child as usize] = Some(id);
            }
        }
        let nodes = raw
            .into_iter()
            .zip(parents)
            .map(|(raw, parent)| Node {
                kind: numbers.kind(raw.kind),
                operator: raw.operator.map_or(Kind::Other, |n| numbers.kind(n)),
                pos: raw.pos,
                start: usize::try_from(raw.start).unwrap_or(0),
                end: usize::try_from(raw.end).unwrap_or(0),
                is_const: raw.flags & numbers.const_flag != 0,
                type_only: raw.type_only,
                export_equals: raw.export_equals,
                parent,
                text: raw.text.map(String::into_boxed_str),
                children: raw.children,
                links: raw.links.into_boxed_slice(),
            })
            .collect();
        let line_starts = line_starts(&source);
        Some(Self {
            nodes,
            source,
            line_starts,
        })
    }

    fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    pub(super) fn kind(&self, id: NodeId) -> Kind {
        self.node(id).kind
    }

    pub(super) fn is(&self, id: NodeId, kind: Kind) -> bool {
        self.kind(id) == kind
    }

    pub(super) fn operator(&self, id: NodeId) -> Kind {
        self.node(id).operator
    }

    /// The kind of the token between the two sides of a binary expression.
    pub(super) fn binary_operator(&self, id: NodeId) -> Option<Kind> {
        if !self.is(id, Kind::BinaryExpression) {
            return None;
        }
        Some(self.kind(self.one(id, Field::OperatorToken)?))
    }

    pub(super) fn pos(&self, id: NodeId) -> i64 {
        self.node(id).pos
    }

    pub(super) fn is_const(&self, id: NodeId) -> bool {
        self.node(id).is_const
    }

    pub(super) fn is_type_only(&self, id: NodeId) -> bool {
        self.node(id).type_only
    }

    pub(super) fn is_export_equals(&self, id: NodeId) -> bool {
        self.node(id).export_equals
    }

    pub(super) fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    pub(super) fn children(&self, id: NodeId) -> &[NodeId] {
        &self.node(id).children
    }

    pub(super) fn many(&self, id: NodeId, field: Field) -> &[NodeId] {
        self.node(id)
            .links
            .iter()
            .filter_map(|link| link.split_first())
            .find(|(name, _)| **name == field as u32)
            .map_or(&[], |(_, ids)| ids)
    }

    pub(super) fn one(&self, id: NodeId, field: Field) -> Option<NodeId> {
        self.many(id, field).first().copied()
    }

    /// The cooked text of an identifier, a literal or a part of a template.
    pub(super) fn text(&self, id: NodeId) -> Option<&str> {
        self.node(id).text.as_deref()
    }

    pub(super) fn identifier(&self, id: NodeId) -> Option<&str> {
        self.text(id).filter(|_| self.is(id, Kind::Identifier))
    }

    pub(super) fn name(&self, id: NodeId) -> Option<&str> {
        self.text(self.one(id, Field::Name)?)
    }

    pub(super) fn source(&self, id: NodeId) -> String {
        let node = self.node(id);
        String::from_utf16_lossy(self.source.get(node.start..node.end).unwrap_or(&[]))
    }

    /// The line of the first token, from 1.
    pub(super) fn line(&self, id: NodeId) -> NonZeroU32 {
        let start = self.node(id).start;
        let line = self.line_starts.partition_point(|line| *line <= start);
        u32::try_from(line)
            .ok()
            .and_then(NonZeroU32::new)
            .unwrap_or(NonZeroU32::MIN)
    }

    /// The node and everything under it, parents before children, in source order.
    pub(super) fn preorder(&self, root: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut open = vec![root];
        while let Some(id) = open.pop() {
            found.push(id);
            open.extend(self.children(id).iter().rev());
        }
        found
    }

    /// The expression inside parentheses and type-only wrappers.
    pub(super) fn unwrap(&self, id: Option<NodeId>) -> Option<NodeId> {
        let mut id = id?;
        while matches!(
            self.kind(id),
            Kind::ParenthesizedExpression
                | Kind::AsExpression
                | Kind::SatisfiesExpression
                | Kind::TypeAssertionExpression
                | Kind::NonNullExpression
        ) {
            id = self.one(id, Field::Expression)?;
        }
        Some(id)
    }

    /// The component inside `memo` and `forwardRef`.
    pub(super) fn unwrap_component(&self, id: Option<NodeId>) -> Option<NodeId> {
        let mut id = self.unwrap(id)?;
        while self.is(id, Kind::CallExpression) {
            let Some(argument) = self.one(id, Field::Arguments) else {
                break;
            };
            let name = self
                .unwrap(self.one(id, Field::Expression))
                .and_then(|callee| {
                    if self.is(callee, Kind::PropertyAccessExpression) {
                        return self.name(callee);
                    }
                    self.identifier(callee)
                });
            if !matches!(name, Some("memo" | "forwardRef")) {
                break;
            }
            id = self.unwrap(Some(argument))?;
        }
        Some(id)
    }

    pub(super) fn string(&self, id: Option<NodeId>) -> Option<&str> {
        let id = self.unwrap(id)?;
        matches!(
            self.kind(id),
            Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral
        )
        .then(|| self.text(id))?
    }

    /// The value of the last property with this name.
    pub(super) fn member(&self, object: Option<NodeId>, key: &str) -> Option<NodeId> {
        let property = self
            .many(self.unwrap(object)?, Field::Properties)
            .iter()
            .rfind(|property| self.name(**property) == Some(key))?;
        self.one(*property, Field::Initializer)
    }

    /// The object and the property of `object.property` when the object is an identifier.
    pub(super) fn property_of_name(&self, id: NodeId) -> Option<(&str, &str)> {
        if !self.is(id, Kind::PropertyAccessExpression) {
            return None;
        }
        let object = self.identifier(self.one(id, Field::Expression)?)?;
        Some((object, self.name(id)?))
    }

    pub(super) fn is_function(&self, id: NodeId) -> bool {
        matches!(
            self.kind(id),
            Kind::ArrowFunction | Kind::FunctionExpression | Kind::FunctionDeclaration
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_at_every_ecmascript_terminator() {
        let source: Vec<u16> = "a\r\nb\rc\nd\u{2028}e\u{2029}".encode_utf16().collect();
        assert_eq!(line_starts(&source), [0, 3, 5, 7, 9, 11]);
    }
}

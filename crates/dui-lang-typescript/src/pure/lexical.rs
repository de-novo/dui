//! Owns the names a pure function binds and which of them closures captured.

use crate::syntax::{File, children};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

#[derive(Clone, Default)]
pub(super) struct Lexical {
    names: BTreeMap<String, usize>,
    pub(super) captured: BTreeSet<String>,
    pub(super) copy_mutable_objects: BTreeSet<String>,
    pub(super) program_mutables: BTreeSet<String>,
}

impl Lexical {
    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }
    pub(super) fn with(&self, name: &str) -> Self {
        let mut out = self.clone();
        *out.names.entry(name.into()).or_default() += 1;
        out
    }
}

fn identifiers_in(file: &File, node: Ast<'_>, out: &mut BTreeSet<String>) {
    if node.kind() == "identifier" {
        out.insert(file.text(node).to_owned());
    }
    for child in children(node) {
        identifiers_in(file, child, out);
    }
}

fn closure_captures(
    file: &File,
    node: Ast<'_>,
    lexical: &Lexical,
    owner: &str,
    out: &mut BTreeSet<String>,
) {
    if matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        let mut names = BTreeSet::new();
        identifiers_in(file, node, &mut names);
        out.extend(
            names
                .into_iter()
                .filter(|name| lexical.contains(name) || name == owner),
        );
        return;
    }
    for child in children(node) {
        closure_captures(file, child, lexical, owner, out);
    }
}

pub(super) fn lexical_after_value(
    file: &File,
    lexical: &Lexical,
    owner: &str,
    value: Ast<'_>,
) -> Lexical {
    let mut captured = BTreeSet::new();
    closure_captures(file, value, lexical, owner, &mut captured);
    let mut out = lexical.with(owner);
    out.captured.extend(captured);
    out
}

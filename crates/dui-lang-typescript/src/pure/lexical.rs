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

static NOTHING_BOUND: Lexical = Lexical {
    names: BTreeMap::new(),
    captured: BTreeSet::new(),
    copy_mutable_objects: BTreeSet::new(),
    program_mutables: BTreeSet::new(),
};

impl Lexical {
    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub(super) fn with(&self, name: &str) -> Self {
        let mut out = self.clone();
        *out.names.entry(name.into()).or_default() += 1;
        out
    }

    /// The names after `owner` received `value`. What a closure in `value` refers to counts as
    /// captured from then on.
    pub(super) fn after_value(&self, file: &File, owner: &str, value: Option<Ast<'_>>) -> Self {
        let mut out = self.with(owner);
        if let Some(value) = value {
            closure_captures(file, value, self, owner, &mut out.captured);
        }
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

/// Where a piece of syntax is lowered.
#[derive(Clone, Copy)]
pub(super) struct Scope<'s> {
    pub(super) file: &'s File,
    pub(super) lexical: &'s Lexical,
    /// Whether free names may refer to the render scope that entered the compiler.
    pub(super) host_active: bool,
    pub(super) depth: usize,
}

impl<'s> Scope<'s> {
    /// The render scope that calls the compiler.
    pub(super) fn render(file: &'s File) -> Self {
        Self {
            file,
            lexical: &NOTHING_BOUND,
            host_active: true,
            depth: 0,
        }
    }

    /// The top level of a module.
    pub(super) fn module(file: &'s File, depth: usize) -> Self {
        Self {
            file,
            lexical: &NOTHING_BOUND,
            host_active: false,
            depth,
        }
    }

    pub(super) fn deeper(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }

    pub(super) fn with_lexical(self, lexical: &'s Lexical) -> Self {
        Self { lexical, ..self }
    }
}

//! Reads one or more stylesheets into a cascade table.

use super::diagnostics::unread_declaration_diagnostics;
use super::table::{CascadeTable, Context, WalkState, empty_cascade_table, finish_cascade_table};
use super::walk::walk;
use crate::source::Stylesheet;
use crate::syntax::{LayerTree, unrecoverable_errors};

/// One independently parsed stylesheet in document order. Order metadata is cascade evidence
/// supplied by the caller; parsing itself never crosses into another sheet.
pub struct IndependentStylesheet<'a, S: Stylesheet + ?Sized> {
    pub file: &'a S,
    pub order_tied: bool,
    pub order_group: u32,
}

pub fn parse_file<S: Stylesheet + ?Sized>(file: &S) -> CascadeTable {
    parse_independent_files(&[IndependentStylesheet {
        file,
        order_tied: false,
        order_group: 0,
    }])
}

/// Parse independent sheets as one document-ordered cascade without letting a parse error,
/// unclosed block or unterminated comment consume text from the next sheet. Layer state and
/// source order are document-wide; namespace state stays per sheet because each file has its
/// own tree.
pub fn parse_independent_files<S: Stylesheet + ?Sized>(
    inputs: &[IndependentStylesheet<'_, S>],
) -> CascadeTable {
    let mut out = empty_cascade_table();
    let mut layers = LayerTree::default();
    let mut serial = 0usize;
    let mut order = 0u32;
    let mut rule_ranges = Vec::new();
    let mut keyframes_ranges = Vec::new();
    for input in inputs {
        let file = input.file;
        out.drops.extend(unread_declaration_diagnostics(file));
        let rules_start = out.model.rules.len();
        let keyframes_start = out.model.keyframes.len();
        let root = file.tree().root_node();
        let error_ranges = unrecoverable_errors(file.src(), root)
            .into_iter()
            .map(|node| (node.start_byte(), node.end_byte()))
            .collect();
        let mut state = WalkState {
            layers,
            serial,
            order,
            error_ranges,
            default_namespace: None,
            namespace_closed: false,
            out: &mut out,
        };
        walk(file, root, &Context::default(), &mut state);
        let progress = state.into_progress();
        layers = progress.0;
        serial = progress.1;
        order = progress.2;
        rule_ranges.push((
            rules_start,
            out.model.rules.len(),
            input.order_tied,
            input.order_group,
        ));
        keyframes_ranges.push((
            keyframes_start,
            out.model.keyframes.len(),
            input.order_tied,
            input.order_group,
        ));
    }
    finish_cascade_table(out, layers, &rule_ranges, &keyframes_ranges)
}

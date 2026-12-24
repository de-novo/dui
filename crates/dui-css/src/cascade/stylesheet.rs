//! Reads one or more stylesheets into a cascade table.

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
    parse_file_impl(file, Vec::new())
}

/// Parse concatenated sheets without letting one sheet's `@namespace` scope into the next.
/// `sheet_starts` is the ordered byte offset of every sheet in the concatenated text.
pub fn parse_concatenated_file<S: Stylesheet + ?Sized>(
    file: &S,
    sheet_starts: &[u32],
) -> CascadeTable {
    let mut starts: Vec<usize> = sheet_starts.iter().map(|start| *start as usize).collect();
    starts.sort_unstable();
    starts.dedup();
    parse_file_impl(file, starts)
}

fn parse_file_impl<S: Stylesheet + ?Sized>(file: &S, sheet_starts: Vec<usize>) -> CascadeTable {
    let mut out = empty_cascade_table();
    let root = file.tree().root_node();
    let error_ranges = unrecoverable_errors(file.src(), root)
        .into_iter()
        .map(|node| (node.start_byte(), node.end_byte()))
        .collect();
    let mut state = WalkState {
        layers: LayerTree::default(),
        serial: 0,
        order: 0,
        error_ranges,
        default_namespace: None,
        sheet_starts,
        active_sheet: None,
        namespace_closed: false,
        out: &mut out,
    };
    walk(file, root, &Context::default(), &mut state);
    let progress = state.into_progress();
    finish_cascade_table(out, progress.0, &[], &[])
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
            sheet_starts: Vec::new(),
            active_sheet: None,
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

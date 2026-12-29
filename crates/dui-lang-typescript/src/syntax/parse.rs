//! Parses sources and locates the parts the parser could not read.

use super::{File, SyncCache};
use dui_core::source_model::Location;
use dui_ports::CompilerTextRange;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser, Tree};

pub(super) fn parser_language_for(path: &str) -> tree_sitter::Language {
    if path.ends_with(".css") {
        tree_sitter_css::LANGUAGE.into()
    } else if path.ends_with(".tsx") || path.ends_with(".jsx") {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }
}

pub(crate) fn parse_file(path: &str, src: String, parser: &mut Parser) -> Result<File, String> {
    parser
        .set_language(&parser_language_for(path))
        .map_err(|e| e.to_string())?;
    // CSS is parsed from the url-token-masked view (`dui_css::parser_input`); node byte
    // ranges, and so all text reads, still refer to `src`.
    let tree = if path.ends_with(".css") {
        parser.parse(dui_css::parser_input(&src).as_bytes(), None)
    } else {
        parser.parse(src.as_bytes(), None)
    }
    .ok_or("parse interrupted")?;
    Ok(File {
        path: path.into(),
        src,
        tree,
        columns: Default::default(),
        imports: BTreeSet::new(),
        ordered_imports: Vec::new(),
        bindings: BTreeMap::new(),
        binding_resolutions: BTreeMap::new(),
        compiler_jsx_symbols: BTreeMap::new(),
        reexports: BTreeMap::new(),
        dynamic_imports: BTreeMap::new(),
        dynamic_aliases: Default::default(),
        router_sites: Default::default(),
        import_strings: Default::default(),
        require_strings: Default::default(),
        json_modules: BTreeMap::new(),
        unresolved_json: false,
        parse_diagnostics: Vec::new(),
        import_diagnostics: Vec::new(),
        compiler_default_export: None,
        build_time_at_rules: Vec::new(),
        build_time_imports: Vec::new(),
        assignment_cache: SyncCache::new(BTreeMap::new()),
        mutation_cache: SyncCache::new(BTreeMap::new()),
        sha256: String::new(),
        compiler_session_reads: None,
        compiler_session_writes: Vec::new(),
        compiler_fetch_reads: Vec::new(),
    })
}

pub(crate) fn tree_error_ranges(tree: &Tree) -> Vec<(u32, u32)> {
    let root = tree.root_node();
    if !root.has_error() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            ranges.push((node.start_byte() as u32, node.end_byte() as u32));
            continue;
        }
        if !node.has_error() {
            continue;
        }
        let mut cursor = node.walk();
        let mut kids: Vec<Ast<'_>> = node.children(&mut cursor).collect();
        kids.reverse();
        stack.extend(kids);
    }
    ranges.sort();
    ranges.dedup();
    ranges
}

/// The first node the parser could not read, or the whole file when it read everything.
pub(super) fn first_error_node(tree: &Tree) -> Ast<'_> {
    let root = tree.root_node();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return node;
        }
        if !node.has_error() {
            continue;
        }
        let mut cursor = node.walk();
        let mut kids: Vec<Ast<'_>> = node.children(&mut cursor).collect();
        kids.reverse();
        stack.extend(kids);
    }
    root
}

pub(crate) fn location_from_byte_range(path: &str, src: &str, start: u32, end: u32) -> Location {
    let mut start = (start as usize).min(src.len());
    while start > 0 && !src.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (end as usize).clamp(start, src.len());
    while end < src.len() && !src.is_char_boundary(end) {
        end += 1;
    }
    let prefix = &src[..start];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = src[line_start..start].chars().count() as u32 + 1;
    Location {
        file: path.to_owned(),
        line,
        column,
        start: start as u32,
        end: end as u32,
    }
}

pub(super) fn mask_byte_ranges(src: &str, ranges: &[CompilerTextRange]) -> Vec<u8> {
    let mut masked = src.as_bytes().to_vec();
    for range in ranges {
        let start = (range.start as usize).min(masked.len());
        let end = (range.end as usize).clamp(start, masked.len());
        if !src.is_char_boundary(start) || !src.is_char_boundary(end) {
            continue;
        }
        for byte in &mut masked[start..end] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    masked
}

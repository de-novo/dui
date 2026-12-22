//! Takes over what the official compiler said about a file.

use super::{
    CompilerDefaultExportResolution, File,
    module_paths::relative,
    parse::{first_error_node, location_from_byte_range, mask_byte_ranges, parser_language_for},
};
use dui_core::source_model::{Diagnostic, Location};
use dui_ports::{CompilerDefaultExport, CompilerFileFacts};
use std::path::Path;
use tree_sitter::Parser;

pub(crate) fn apply_syntax_facts(
    file: &mut File,
    compiler_facts: Option<&CompilerFileFacts>,
    parser: &mut Parser,
) -> Result<(), String> {
    file.parse_diagnostics.clear();
    // The compiler service sees absolute paths; model facts are project-relative like every
    // other location, so the file's own path replaces the service's spelling.
    file.compiler_session_reads = compiler_facts
        .filter(|facts| facts.in_program)
        .map(|facts| {
            let mut reads = facts.session_reads.clone();
            for read in &mut reads {
                read.location.file = file.path.clone();
                read.id = format!("{}#session-read.{}", file.path, read.location.start);
                if let Some(proof) = &mut read.consumer_shape_proof {
                    proof.location.file = file.path.clone();
                }
            }
            reads
        });
    file.compiler_session_writes = compiler_facts
        .filter(|facts| facts.in_program)
        .map(|facts| {
            let mut writes = facts.session_writes.clone();
            for write in &mut writes {
                write.location.file = file.path.clone();
                write.id = format!("{}#session-write.{}", file.path, write.location.start);
            }
            writes
        })
        .unwrap_or_default();
    file.compiler_fetch_reads = compiler_facts
        .map(|facts| facts.fetch_reads.clone())
        .unwrap_or_default();
    for read in &mut file.compiler_fetch_reads {
        read.location.file = file.path.clone();
        read.id = format!("{}#fetch-read.{}", file.path, read.location.start);
    }
    file.compiler_jsx_symbols = compiler_facts
        .filter(|facts| facts.in_program)
        .map(|facts| facts.jsx_symbols.clone())
        .unwrap_or_default();
    if file.path.ends_with(".css") {
        return Ok(());
    }
    if let Some(facts) = compiler_facts.filter(|facts| facts.in_program) {
        if !facts.syntax_ok {
            if facts.syntax_errors.is_empty() {
                let node = first_error_node(&file.tree).unwrap_or_else(|| file.tree.root_node());
                file.parse_diagnostics.push(Diagnostic {
                    code: "parse-error".into(),
                    message: "TypeScript compiler reported syntax errors in source".into(),
                    location: Some(file.loc(node)),
                });
            } else {
                for error in &facts.syntax_errors {
                    file.parse_diagnostics.push(Diagnostic {
                        code: "parse-error".into(),
                        message: error.message.clone(),
                        location: Some(Location {
                            file: file.path.clone(),
                            line: error.line,
                            column: error.column,
                            start: error.start,
                            end: error.end,
                        }),
                    });
                }
            }
            return Ok(());
        }
        if file.tree.root_node().has_error() {
            if !facts.type_only_regions.is_empty() {
                let masked = mask_byte_ranges(&file.src, &facts.type_only_regions);
                parser
                    .set_language(&parser_language_for(&file.path))
                    .map_err(|e| e.to_string())?;
                file.replace_tree(parser.parse(&masked, None).ok_or("parse interrupted")?);
                for region in &facts.type_only_regions {
                    file.parse_diagnostics.push(Diagnostic {
                        code: "unparsed-type-syntax".into(),
                        message: format!(
                            "Type-only syntax ({}) accepted by the TypeScript compiler could not be parsed into the syntax tree; runtime declarations preserved",
                            region.kind
                        ),
                        location: Some(location_from_byte_range(
                            &file.path,
                            &file.src,
                            region.start,
                            region.end,
                        )),
                    });
                }
            }
            if file.tree.root_node().has_error() {
                let node = first_error_node(&file.tree).unwrap_or_else(|| file.tree.root_node());
                file.parse_diagnostics.push(Diagnostic {
                    code: "parse-error".into(),
                    message: "Source accepted by the TypeScript compiler contains non-type syntax the syntax tree parser could not read".into(),
                    location: Some(file.loc(node)),
                });
            }
        }
        return Ok(());
    }
    if file.tree.root_node().has_error() {
        let node = first_error_node(&file.tree).unwrap_or_else(|| file.tree.root_node());
        file.parse_diagnostics.push(Diagnostic {
            code: "parse-error".into(),
            message: "Source contains syntax the fallback parser could not read without an official TypeScript compiler".into(),
            location: Some(file.loc(node)),
        });
    }
    Ok(())
}

pub(crate) fn localized_compiler_default(
    root: &Path,
    export: Option<&CompilerDefaultExport>,
) -> Option<CompilerDefaultExportResolution> {
    match export? {
        CompilerDefaultExport::Resolved { path, name, .. } => Some(match relative(root, path) {
            Some(file) => CompilerDefaultExportResolution::Resolved {
                file,
                name: name.clone(),
            },
            None => CompilerDefaultExportResolution::Unresolved {
                reason: "compiler resolved the default export outside the project".into(),
            },
        }),
        CompilerDefaultExport::Missing => Some(CompilerDefaultExportResolution::Missing),
        CompilerDefaultExport::Unresolved { reason } => {
            Some(CompilerDefaultExportResolution::Unresolved {
                reason: reason.clone(),
            })
        }
    }
}

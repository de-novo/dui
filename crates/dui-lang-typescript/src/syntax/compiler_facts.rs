//! Takes over what the official compiler said about a file.

use super::{
    CompilerDefaultExportResolution, File,
    module_paths::relative,
    parse::{first_error_node, location_from_byte_range, mask_byte_ranges, parser_language_for},
};
use dui_core::source_model::{Diagnostic, Location};
use dui_ports::{CompilerDefaultExport, CompilerDiagnostic, CompilerFileFacts, CompilerTextRange};
use std::path::Path;
use tree_sitter::Parser;

/// Store what the compiler read in a freshly parsed file and which syntax neither it nor the
/// parser could read.
pub(crate) fn apply_syntax_facts(
    file: &mut File,
    compiler_facts: Option<&CompilerFileFacts>,
    parser: &mut Parser,
) -> Result<(), String> {
    file.parse_diagnostics.clear();
    store_compiler_reads(file, compiler_facts);
    if file.path.ends_with(".css") {
        return Ok(());
    }
    let Some(facts) = compiler_facts.filter(|facts| facts.in_program) else {
        if file.tree.root_node().has_error() {
            report_unread_syntax(
                file,
                "Source contains syntax the fallback parser could not read without an official TypeScript compiler",
            );
        }
        return Ok(());
    };
    if !facts.syntax_ok {
        report_compiler_syntax_errors(file, &facts.syntax_errors);
        return Ok(());
    }
    if file.tree.root_node().has_error() && !facts.type_only_regions.is_empty() {
        parse_without_type_syntax(file, &facts.type_only_regions, parser)?;
    }
    if file.tree.root_node().has_error() {
        report_unread_syntax(
            file,
            "Source accepted by the TypeScript compiler contains non-type syntax the syntax tree parser could not read",
        );
    }
    Ok(())
}

/// The compiler service sees absolute paths; model facts are project-relative like every
/// other location, so the file's own path replaces the service's spelling.
fn store_compiler_reads(file: &mut File, compiler_facts: Option<&CompilerFileFacts>) {
    let in_program = compiler_facts.filter(|facts| facts.in_program);
    file.compiler_session_reads = in_program.map(|facts| facts.session_reads.clone());
    for read in file.compiler_session_reads.iter_mut().flatten() {
        read.location.file = file.path.clone();
        read.id = format!("{}#session-read.{}", file.path, read.location.start);
        if let Some(proof) = &mut read.consumer_shape_proof {
            proof.location.file = file.path.clone();
        }
    }
    file.compiler_session_writes = in_program
        .map(|facts| facts.session_writes.clone())
        .unwrap_or_default();
    for write in &mut file.compiler_session_writes {
        write.location.file = file.path.clone();
        write.id = format!("{}#session-write.{}", file.path, write.location.start);
    }
    file.compiler_fetch_reads = compiler_facts
        .map(|facts| facts.fetch_reads.clone())
        .unwrap_or_default();
    for read in &mut file.compiler_fetch_reads {
        read.location.file = file.path.clone();
        read.id = format!("{}#fetch-read.{}", file.path, read.location.start);
    }
    file.compiler_jsx_symbols = in_program
        .map(|facts| facts.jsx_symbols.clone())
        .unwrap_or_default();
}

fn report_compiler_syntax_errors(file: &mut File, errors: &[CompilerDiagnostic]) {
    if errors.is_empty() {
        report_unread_syntax(file, "TypeScript compiler reported syntax errors in source");
    }
    for error in errors {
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

fn report_unread_syntax(file: &mut File, message: &str) {
    let location = file.loc(first_error_node(&file.tree));
    file.parse_diagnostics.push(Diagnostic {
        code: "parse-error".into(),
        message: message.into(),
        location: Some(location),
    });
}

/// Type-only syntax has no effect at run time, so it is blanked out when it is what keeps the
/// parser from reading the declarations around it.
fn parse_without_type_syntax(
    file: &mut File,
    regions: &[CompilerTextRange],
    parser: &mut Parser,
) -> Result<(), String> {
    let masked = mask_byte_ranges(&file.src, regions);
    parser
        .set_language(&parser_language_for(&file.path))
        .map_err(|e| e.to_string())?;
    file.replace_tree(parser.parse(&masked, None).ok_or("parse interrupted")?);
    for region in regions {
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

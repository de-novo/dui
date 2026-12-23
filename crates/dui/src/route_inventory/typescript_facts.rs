//! Facts of the TypeScript program that belong to a route.

use dui_core::source_model::{Diagnostic, Language, SourceFile, SourceModel};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn compiler_fact_diagnostic(model: &mut SourceModel, message: String) {
    if model.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "compiler-oracle-unavailable" && diagnostic.message == message
    }) {
        return;
    }
    model.diagnostics.push(Diagnostic {
        code: "compiler-oracle-unavailable".into(),
        message,
        location: None,
    });
}

fn project_relative_fact_path(path: &Path) -> Option<String> {
    if path.is_absolute() {
        return None;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        let std::path::Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_string_lossy().into_owned());
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn compiler_resolved_project_path(app: &Path, path: &Path) -> Option<String> {
    let full = path.canonicalize().ok()?;
    if !full.is_file() {
        return None;
    }
    project_relative_fact_path(full.strip_prefix(app).ok()?)
}

fn typescript_program_imports(app: &Path, row: &dui_ports::CompilerFileFacts) -> Vec<String> {
    row.resolutions
        .iter()
        .filter(|(request, _)| !request.ends_with(".css") && !request.ends_with(".json"))
        .filter_map(|(_, resolution)| {
            let dui_ports::CompilerModuleResolution::File {
                path,
                is_external_library,
                ..
            } = resolution
            else {
                return None;
            };
            if *is_external_library {
                return None;
            }
            compiler_resolved_project_path(app, path)
        })
        .filter(|path| !path_in_node_modules(path))
        .collect()
}

fn path_in_node_modules(path: &str) -> bool {
    Path::new(path)
        .components()
        .any(|part| part.as_os_str() == "node_modules")
}

fn ensure_typescript_fact_file(
    app: &Path,
    model: &mut SourceModel,
    relative: &str,
    imports: Vec<String>,
) -> Result<(), String> {
    let imports = imports.into_iter().collect::<BTreeSet<_>>();
    if let Some(file) = model.files.iter_mut().find(|file| file.path == relative) {
        if !imports.is_empty() {
            file.imports = imports.iter().cloned().collect();
        }
        return Ok(());
    }
    let bytes = fs::read(app.join(relative))
        .map_err(|error| format!("cannot read compiler fact source {relative}: {error}"))?;
    model.files.push(SourceFile {
        path: relative.to_owned(),
        language: Language::Typescript,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        imports: imports.into_iter().collect(),
    });
    model
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    Ok(())
}

fn extend_unique_by_id<T>(target: &mut Vec<T>, incoming: Vec<T>, id: impl Fn(&T) -> &str) {
    let mut seen = target
        .iter()
        .map(|row| id(row).to_owned())
        .collect::<BTreeSet<_>>();
    for row in incoming {
        if seen.insert(id(&row).to_owned()) {
            target.push(row);
        }
    }
    target.sort_by(|left, right| id(left).cmp(id(right)));
}

fn merge_typescript_program_facts(
    app: &Path,
    model: &mut SourceModel,
    rows: Vec<dui_ports::CompilerFileFacts>,
) {
    for row in rows {
        if !row.in_program {
            continue;
        }
        let Some(file) = row.file.as_deref() else {
            compiler_fact_diagnostic(
                model,
                "TypeScript program facts unavailable: the compiler service returned a program fact row without its source file".into(),
            );
            continue;
        };
        let Some(relative) = project_relative_fact_path(file) else {
            compiler_fact_diagnostic(
                model,
                format!(
                    "TypeScript program facts unavailable: compiler fact source {} is not a project-relative file",
                    file.display()
                ),
            );
            continue;
        };
        let imports = typescript_program_imports(app, &row);
        if let Err(error) = ensure_typescript_fact_file(app, model, &relative, imports) {
            compiler_fact_diagnostic(
                model,
                format!("TypeScript program facts unavailable: {error}"),
            );
            continue;
        }
        extend_unique_by_id(&mut model.session_reads, row.session_reads, |row| &row.id);
        extend_unique_by_id(&mut model.session_writes, row.session_writes, |row| &row.id);
        extend_unique_by_id(&mut model.fetch_reads, row.fetch_reads, |row| &row.id);
    }
}

// Route-inventory adapters prove routes from framework build evidence, but they do not
// parse framework component markup. The project's own tsconfig still defines the official
// TypeScript program for its plain TypeScript modules; scan exactly those source files for
// the same compiler-proven browser facts TSX extraction already records.
pub(super) fn apply_typescript_program_facts(app: &Path, model: &mut SourceModel) {
    let tsconfig = app.join("tsconfig.json");
    if !tsconfig.is_file() {
        compiler_fact_diagnostic(
            model,
            "TypeScript program facts unavailable: tsconfig.json does not exist at the project root".into(),
        );
        return;
    }
    let start = dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle
        .type_service_detailed(
            app,
            &tsconfig,
            crate::tsx_map::semantic_memory_cap_bytes(),
            crate::tsx_map::semantic_timeout(),
        );
    let start = match start {
        Ok(start) => start,
        Err(error) => {
            compiler_fact_diagnostic(
                model,
                format!(
                    "TypeScript program facts unavailable: compiler service startup failed: {error}"
                ),
            );
            return;
        }
    };
    let Some(mut service) = start.service else {
        compiler_fact_diagnostic(
            model,
            format!(
                "TypeScript program facts unavailable: {}",
                start
                    .unavailable_reason
                    .unwrap_or_else(|| "compiler service did not report ready".into())
            ),
        );
        return;
    };
    match service.inspect_program_files(&[], false) {
        Ok(rows) => merge_typescript_program_facts(app, model, rows),
        Err(error) => compiler_fact_diagnostic(
            model,
            format!(
                "TypeScript program facts unavailable: tsconfig.json compiler program inspection failed: {error}"
            ),
        ),
    }
}

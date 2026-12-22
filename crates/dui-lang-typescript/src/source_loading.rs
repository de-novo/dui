//! Loads the entry file and everything it imports, one wave of files at a time.

use crate::{
    parse_cache::{CachedFile, LoadStats, ParseCache},
    syntax::{
        File, apply_syntax_facts, importer_aliases, json_modules_current,
        localized_compiler_default, parse_file, path_in_node_modules, relative, scan_imports,
        tree_error_ranges,
    },
};
use dui_core::source_model::Diagnostic;
use dui_ports::{CompilerFileFacts, CompilerFileRequest, TypeOracleSession};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use tree_sitter::Parser;

pub struct Sources {
    pub entry: String,
    pub artifact: Vec<String>,
    pub files: BTreeMap<String, Arc<File>>,
}

#[allow(clippy::too_many_arguments)]
pub fn load_cached_with_oracle<'a>(
    root: &Path,
    entry: &Path,
    built_css: Option<&[PathBuf]>,
    diagnostics: &mut Vec<Diagnostic>,
    cache: &mut ParseCache,
    refresh_imports: bool,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(Sources, LoadStats), String> {
    load_inner(
        root,
        entry,
        built_css,
        diagnostics,
        Some(cache),
        refresh_imports,
        oracle,
        changed_files,
        invalidate_all,
    )
}

struct PreparedWaveFile {
    path: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
    is_built: bool,
    needs_syntax_apply: bool,
    needs_import_scan: bool,
    file: Arc<File>,
}

#[allow(clippy::too_many_arguments)]
fn load_inner<'a>(
    root: &Path,
    entry: &Path,
    built_css: Option<&[PathBuf]>,
    diagnostics: &mut Vec<Diagnostic>,
    mut cache: Option<&mut ParseCache>,
    refresh_imports: bool,
    mut oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(Sources, LoadStats), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut alias_scopes = BTreeMap::new();
    let mut packages = crate::workspace_package::WorkspacePackages::default();
    let member = cache.as_ref().and_then(|cache| cache.member.as_deref());
    packages.member_only = member.is_some();
    // Some(empty) means a build exists but discovery could not prove applicability.
    // Suppress raw imports and invalidate cached no-build import scans in that state too.
    let ambiguous_build = built_css.is_some_and(|paths| paths.is_empty());
    let built_css: Vec<&Path> = built_css
        .unwrap_or_default()
        .iter()
        .map(|path| path.as_path())
        .filter(|p| {
            member.is_none_or(|app| {
                root.join(p)
                    .canonicalize()
                    .is_ok_and(|css| css.starts_with(app))
            })
        })
        .collect();
    let entry = relative(&root, &root.join(entry))
        .filter(|p| {
            p.ends_with(".tsx") || p.ends_with(".ts") || p.ends_with(".jsx") || p.ends_with(".js")
        })
        .ok_or("expected a TSX/TS/JSX/JS entry file inside PROJECT")?;
    let built_css: Vec<String> = built_css
        .iter()
        .map(|path| {
            relative(&root, &root.join(path))
                .filter(|p| p.ends_with(".css"))
                .ok_or("expected a built .css file inside PROJECT".to_owned())
        })
        .collect::<Result<_, String>>()?;
    let mut pending = vec![entry.clone()];
    pending.extend(built_css.iter().cloned());
    let has_built_css = ambiguous_build || !built_css.is_empty();
    let mut declared_workspace = None;
    let mut files = BTreeMap::new();
    let mut package_files: BTreeMap<String, Option<Arc<File>>> = BTreeMap::new();
    let mut stats = LoadStats::default();
    let mut parser = Parser::new();
    let mut oracle_synced = false;
    while !pending.is_empty() {
        let mut wave_paths = Vec::new();
        let mut wave_seen = BTreeSet::new();
        for path in pending.drain(..) {
            if !files.contains_key(&path) && wave_seen.insert(path.clone()) {
                wave_paths.push(path);
            }
        }
        wave_paths.sort();
        if wave_paths.is_empty() {
            break;
        }
        let compiler_available = oracle.is_some();
        let mut prepared = Vec::with_capacity(wave_paths.len());
        let mut inspect_indices = Vec::new();
        let mut inspect_requests = Vec::new();
        for path in wave_paths {
            let metadata = fs::metadata(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            let len = metadata.len();
            let modified = metadata.modified().ok();
            let is_built = built_css.iter().any(|built| built == &path);
            let is_css = path.ends_with(".css");
            let want_compiler = compiler_available && !is_css && !path_in_node_modules(&path);
            let metadata_hit = cache
                .as_ref()
                .and_then(|cache| cache.files.get(&path))
                .filter(|cached| {
                    !refresh_imports
                        && cached.built_css == is_built
                        && cached.has_built_css == has_built_css
                        && cached.compiler_used == want_compiler
                        && cached.len == len
                        && cached.modified == modified
                })
                .map(|cached| cached.file.clone());
            let mut reused_parse = false;
            let mut needs_syntax_apply = false;
            let file = if let Some(file) = metadata_hit {
                stats.reused.push(path.clone());
                reused_parse = true;
                file
            } else {
                let src =
                    fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
                if src.len() >= u32::MAX as usize {
                    return Err(format!("{path}: source exceeds model location range"));
                }
                let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
                let content_hit = cache
                    .as_ref()
                    .and_then(|cache| cache.files.get(&path))
                    .filter(|cached| {
                        cached.sha256 == sha256
                            && cached.built_css == is_built
                            && cached.compiler_used == want_compiler
                    })
                    .map(|cached| (cached.has_built_css, cached.file.clone()));
                if let Some((cached_has_built, file)) = content_hit {
                    stats.reused.push(path.clone());
                    reused_parse = cached_has_built == has_built_css;
                    file
                } else {
                    stats.parsed.push(path.clone());
                    let build_time_at_rules = if is_css && !is_built {
                        crate::css_source::unknown_at_rules(&path, &src)
                    } else {
                        Vec::new()
                    };
                    let mut parsed = parse_file(&path, src, &mut parser)?;
                    parsed.build_time_at_rules = build_time_at_rules;
                    if is_css
                        && !is_built
                        && parsed.build_time_at_rules.is_empty()
                        && let std::borrow::Cow::Owned(view) =
                            crate::style::directives::parser_input(&parsed.src)
                    {
                        parsed.replace_tree(parser.parse(&view, None).ok_or("parse interrupted")?);
                        parsed.src =
                            String::from_utf8(view).map_err(|_| "CSS directives are not UTF-8")?;
                    }
                    parsed.sha256 = sha256;
                    needs_syntax_apply = true;
                    Arc::new(parsed)
                }
            };
            let needs_import_scan =
                refresh_imports || !reused_parse || !json_modules_current(&root, &file);
            let error_ranges = if needs_syntax_apply && !is_css {
                tree_error_ranges(&file.tree)
            } else {
                Vec::new()
            };
            if want_compiler && (needs_syntax_apply || needs_import_scan) {
                inspect_indices.push(prepared.len());
                inspect_requests.push(CompilerFileRequest {
                    file: root.join(&path),
                    error_ranges,
                });
            }
            prepared.push(PreparedWaveFile {
                path,
                len,
                modified,
                is_built,
                needs_syntax_apply,
                needs_import_scan,
                file,
            });
        }

        let mut compiler_facts: Vec<Option<CompilerFileFacts>> = vec![None; prepared.len()];
        if !inspect_requests.is_empty()
            && let Some(session) = oracle.as_deref_mut()
        {
            let (sync_changed, sync_invalidate) = if !oracle_synced {
                oracle_synced = true;
                (changed_files, invalidate_all)
            } else {
                (&[][..], false)
            };
            match session.inspect_files(&inspect_requests, sync_changed, sync_invalidate) {
                Ok(facts_list) if facts_list.len() == inspect_indices.len() => {
                    for (idx, facts) in inspect_indices.into_iter().zip(facts_list) {
                        compiler_facts[idx] = Some(facts);
                    }
                }
                Ok(facts_list) => {
                    diagnostics.push(Diagnostic {
                        code: "compiler-oracle-unavailable".into(),
                        message: format!(
                            "compiler inspectFiles returned {} entries for {} requested files",
                            facts_list.len(),
                            inspect_indices.len()
                        ),
                        location: None,
                    });
                }
                Err(reason) => {
                    diagnostics.push(Diagnostic {
                        code: "compiler-oracle-unavailable".into(),
                        message: if reason.trim().is_empty() {
                            "compiler file inspection failed".into()
                        } else {
                            reason
                        },
                        location: None,
                    });
                    oracle = None;
                }
            }
        }

        for (index, item) in prepared.into_iter().enumerate() {
            let PreparedWaveFile {
                path,
                len,
                modified,
                is_built,
                needs_syntax_apply,
                needs_import_scan,
                mut file,
            } = item;
            let facts = compiler_facts[index].as_ref();
            let used_compiler =
                oracle.is_some() && !path.ends_with(".css") && !path_in_node_modules(&path);
            if needs_syntax_apply {
                let mut updated = (*file).clone();
                apply_syntax_facts(&mut updated, facts, &mut parser)?;
                file = Arc::new(updated);
            }
            diagnostics.extend(file.parse_diagnostics.iter().cloned());
            if needs_import_scan {
                let aliases = importer_aliases(&root, &file.path, &mut alias_scopes);
                let scan = scan_imports(
                    &root,
                    &file,
                    &aliases,
                    &mut packages,
                    &mut package_files,
                    &mut parser,
                    facts,
                    &mut declared_workspace,
                    has_built_css,
                    is_built,
                    &built_css,
                );
                let next_jsx_symbols = facts
                    .filter(|facts| facts.in_program)
                    .map(|facts| &facts.jsx_symbols);
                let jsx_symbols_changed =
                    next_jsx_symbols.is_some_and(|symbols| &file.compiler_jsx_symbols != symbols);
                if file.imports != scan.imports
                    || file.ordered_imports != scan.ordered_imports
                    || file.bindings != scan.bindings
                    || file.binding_resolutions != scan.binding_resolutions
                    || jsx_symbols_changed
                    || file.reexports != scan.reexports
                    || file.dynamic_imports != scan.dynamic_imports
                    || file.unresolved_json != scan.unresolved_json
                    || file.json_modules != scan.json_modules
                    || file.build_time_imports != scan.build_time_imports
                    || file.import_diagnostics != scan.diagnostics
                    || file.compiler_default_export
                        != localized_compiler_default(
                            &root,
                            facts.and_then(|f| f.default_export.as_ref()),
                        )
                {
                    let mut updated = (*file).clone();
                    updated.imports = scan.imports;
                    updated.ordered_imports = scan.ordered_imports;
                    updated.bindings = scan.bindings;
                    updated.binding_resolutions = scan.binding_resolutions;
                    if let Some(symbols) = next_jsx_symbols {
                        updated.compiler_jsx_symbols = symbols.clone();
                    }
                    updated.reexports = scan.reexports;
                    updated.dynamic_imports = scan.dynamic_imports;
                    updated.unresolved_json = scan.unresolved_json;
                    updated.json_modules = scan.json_modules;
                    updated.build_time_imports = scan.build_time_imports;
                    updated.import_diagnostics = scan.diagnostics;
                    updated.compiler_default_export = localized_compiler_default(
                        &root,
                        facts.and_then(|f| f.default_export.as_ref()),
                    );
                    file = Arc::new(updated);
                }
            }
            if file.path.ends_with(".css") {
                let suppress_css_parse_error = if is_built {
                    !crate::style::built::has_structural_error(&file)
                } else {
                    !file.build_time_at_rules.is_empty() || !file.build_time_imports.is_empty()
                };
                if file.tree.root_node().has_error() && !suppress_css_parse_error {
                    diagnostics.push(Diagnostic {
                        code: "parse-error".into(),
                        message: "Source contains syntax the parser could not read".into(),
                        location: Some(file.loc(file.tree.root_node())),
                    });
                }
            }
            diagnostics.extend(file.import_diagnostics.iter().cloned());
            if let Some(cache) = cache.as_mut() {
                cache.files.insert(
                    path.clone(),
                    CachedFile {
                        built_css: is_built,
                        has_built_css,
                        compiler_used: used_compiler,
                        sha256: file.sha256.clone(),
                        len,
                        modified,
                        file: file.clone(),
                    },
                );
            }
            for module in &file.imports {
                if !files.contains_key(module.as_str()) {
                    pending.push(module.clone());
                }
            }
            files.insert(path, file);
        }
    }
    Ok((
        Sources {
            entry,
            artifact: built_css,
            files,
        },
        stats,
    ))
}

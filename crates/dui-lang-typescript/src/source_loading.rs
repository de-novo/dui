//! Loads the entry file and everything it imports, one wave of files at a time.

use crate::{
    parse_cache::{CachedFile, LoadStats, ParseCache},
    style,
    syntax::{
        File, ImportScanner, apply_syntax_facts, json_modules_current, localized_compiler_default,
        parse_file, path_in_node_modules, relative, tree_error_ranges,
    },
    workspace_package::WorkspacePackages,
};
use dui_core::source_model::Diagnostic;
use dui_ports::{CompilerFileFacts, CompilerFileRequest, TypeOracleSession};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
use tree_sitter::Parser;

pub struct Sources {
    pub entry: String,
    pub artifact: Vec<String>,
    pub files: BTreeMap<String, Arc<File>>,
}

/// What changed since the cache was filled.
#[derive(Clone, Copy)]
pub(crate) struct Refresh<'a> {
    pub(crate) imports: bool,
    pub(crate) changed_files: &'a [PathBuf],
    pub(crate) invalidate_all: bool,
}

impl Refresh<'_> {
    /// Imports are resolved again and unchanged files keep their parse trees.
    pub(crate) const IMPORTS: Self = Self {
        imports: true,
        changed_files: &[],
        invalidate_all: false,
    };
}

pub(crate) struct LoadRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) entry: &'a Path,
    /// `Some` and empty means a build exists but discovery could not prove applicability.
    /// Raw imports are suppressed and cached no-build import scans are stale in that state too.
    pub(crate) built_css: Option<&'a [PathBuf]>,
    pub(crate) refresh: Refresh<'a>,
}

pub(crate) fn load<'a>(
    request: &LoadRequest<'_>,
    cache: &mut ParseCache,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(Sources, LoadStats), String> {
    let root = request.root.canonicalize().map_err(|e| e.to_string())?;
    let entry = entry_path(&root, request.entry)?;
    let built_css = built_css_paths(
        &root,
        request.built_css.unwrap_or_default(),
        cache.member.as_deref(),
    )?;
    let is_ambiguous_build = request.built_css.is_some_and(<[PathBuf]>::is_empty);
    let has_built_css = is_ambiguous_build || !built_css.is_empty();
    let mut packages = WorkspacePackages::default();
    packages.member_only = cache.member.is_some();
    let known_declarations = std::mem::take(&mut cache.known_declarations);
    let mut loader = Loader {
        root: &root,
        built_css: &built_css,
        has_built_css,
        refresh: request.refresh,
        cache,
        oracle,
        oracle_synced: false,
        parser: Parser::new(),
        imports: ImportScanner::new(
            &root,
            &built_css,
            has_built_css,
            packages,
            known_declarations,
        ),
        stats: LoadStats::default(),
        diagnostics,
    };
    let mut files = BTreeMap::new();
    let mut wave: BTreeSet<String> = built_css.iter().chain([&entry]).cloned().collect();
    while !wave.is_empty() {
        let loaded = loader.load_wave(wave)?;
        wave = loaded
            .iter()
            .flat_map(|(_, file)| &file.imports)
            .cloned()
            .collect();
        files.extend(loaded);
        wave.retain(|module| !files.contains_key(module));
    }
    loader.cache.known_declarations = loader.imports.known_declarations;
    let stats = loader.stats;
    Ok((
        Sources {
            entry,
            artifact: built_css,
            files,
        },
        stats,
    ))
}

fn entry_path(root: &Path, entry: &Path) -> Result<String, String> {
    relative(root, &root.join(entry))
        .filter(|p| {
            p.ends_with(".tsx") || p.ends_with(".ts") || p.ends_with(".jsx") || p.ends_with(".js")
        })
        .ok_or_else(|| "expected a TSX/TS/JSX/JS entry file inside PROJECT".into())
}

fn built_css_paths(
    root: &Path,
    built_css: &[PathBuf],
    member: Option<&Path>,
) -> Result<Vec<String>, String> {
    built_css
        .iter()
        .filter(|path| {
            member.is_none_or(|app| {
                root.join(path)
                    .canonicalize()
                    .is_ok_and(|css| css.starts_with(app))
            })
        })
        .map(|path| {
            relative(root, &root.join(path))
                .filter(|p| p.ends_with(".css"))
                .ok_or_else(|| "expected a built .css file inside PROJECT".into())
        })
        .collect()
}

fn asks_compiler(path: &str) -> bool {
    !path.ends_with(".css") && !path_in_node_modules(path)
}

struct Loader<'a, 'o, 's> {
    root: &'a Path,
    built_css: &'a [String],
    has_built_css: bool,
    refresh: Refresh<'a>,
    cache: &'a mut ParseCache,
    oracle: Option<&'o mut (dyn TypeOracleSession + 's)>,
    oracle_synced: bool,
    parser: Parser,
    imports: ImportScanner<'a>,
    stats: LoadStats,
    diagnostics: &'a mut Vec<Diagnostic>,
}

struct PreparedFile {
    path: String,
    len: u64,
    modified: Option<SystemTime>,
    is_built: bool,
    needs_syntax_apply: bool,
    needs_import_scan: bool,
    file: Arc<File>,
}

/// How much of a file is new since the cache was filled.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Freshness {
    Unchanged,
    /// The source is the same, but its imports were scanned for another build state.
    OtherBuild,
    Parsed,
}

impl Loader<'_, '_, '_> {
    fn load_wave(&mut self, paths: BTreeSet<String>) -> Result<Vec<(String, Arc<File>)>, String> {
        let prepared = paths
            .into_iter()
            .map(|path| self.prepare(path))
            .collect::<Result<Vec<_>, _>>()?;
        let compiler_facts = self.inspect(&prepared);
        prepared
            .into_iter()
            .zip(compiler_facts)
            .map(|(item, facts)| self.finish(item, facts.as_ref()))
            .collect()
    }

    fn prepare(&mut self, path: String) -> Result<PreparedFile, String> {
        let metadata = fs::metadata(self.root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
        let len = metadata.len();
        let modified = metadata.modified().ok();
        let is_built = self.built_css.contains(&path);
        let compiler_used = self.oracle.is_some() && asks_compiler(&path);
        let cached =
            self.cache.files.get(&path).filter(|cached| {
                cached.built_css == is_built && cached.compiler_used == compiler_used
            });
        let same_metadata = cached.filter(|cached| {
            !self.refresh.imports
                && cached.has_built_css == self.has_built_css
                && cached.len == len
                && cached.modified == modified
        });
        let (freshness, file) = if let Some(cached) = same_metadata {
            (Freshness::Unchanged, cached.file.clone())
        } else {
            let (src, sha256) = self.read(&path)?;
            match cached.filter(|cached| cached.sha256 == sha256) {
                Some(cached) if cached.has_built_css == self.has_built_css => {
                    (Freshness::Unchanged, cached.file.clone())
                }
                Some(cached) => (Freshness::OtherBuild, cached.file.clone()),
                None => (
                    Freshness::Parsed,
                    Arc::new(self.parse(&path, src, sha256, is_built)?),
                ),
            }
        };
        let needs_syntax_apply = freshness == Freshness::Parsed;
        if needs_syntax_apply {
            self.stats.parsed.push(path.clone());
        } else {
            self.stats.reused.push(path.clone());
        }
        let needs_import_scan = self.refresh.imports
            || freshness != Freshness::Unchanged
            || !json_modules_current(self.root, &file);
        Ok(PreparedFile {
            path,
            len,
            modified,
            is_built,
            needs_syntax_apply,
            needs_import_scan,
            file,
        })
    }

    fn read(&self, path: &str) -> Result<(String, String), String> {
        let src = fs::read_to_string(self.root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        if src.len() >= u32::MAX as usize {
            return Err(format!("{path}: source exceeds model location range"));
        }
        let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
        Ok((src, sha256))
    }

    fn parse(
        &mut self,
        path: &str,
        src: String,
        sha256: String,
        is_built: bool,
    ) -> Result<File, String> {
        let is_source_css = path.ends_with(".css") && !is_built;
        let build_time_at_rules = if is_source_css {
            crate::css_source::unknown_at_rules(path, &src)
        } else {
            Vec::new()
        };
        let mut parsed = parse_file(path, src, &mut self.parser)?;
        parsed.build_time_at_rules = build_time_at_rules;
        if is_source_css
            && parsed.build_time_at_rules.is_empty()
            && let Cow::Owned(view) = style::directives::parser_input(&parsed.src)
        {
            let tree = self.parser.parse(&view, None);
            parsed.replace_tree(tree.ok_or("parse interrupted")?);
            parsed.src = String::from_utf8(view).map_err(|_| "CSS directives are not UTF-8")?;
        }
        parsed.sha256 = sha256;
        Ok(parsed)
    }

    /// Ask the compiler about the files of one wave that changed. A failed answer is reported and
    /// the syntax rules take over; a failed session is not asked again.
    fn inspect(&mut self, prepared: &[PreparedFile]) -> Vec<Option<CompilerFileFacts>> {
        let mut compiler_facts = vec![None; prepared.len()];
        let Some(session) = self.oracle.as_deref_mut() else {
            return compiler_facts;
        };
        let (indices, requests): (Vec<usize>, Vec<CompilerFileRequest>) = prepared
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                asks_compiler(&item.path) && (item.needs_syntax_apply || item.needs_import_scan)
            })
            .map(|(index, item)| (index, item.compiler_request(self.root)))
            .unzip();
        if requests.is_empty() {
            return compiler_facts;
        }
        let (changed_files, invalidate_all) = if self.oracle_synced {
            (&[][..], false)
        } else {
            (self.refresh.changed_files, self.refresh.invalidate_all)
        };
        self.oracle_synced = true;
        let failure = match session.inspect_files(&requests, changed_files, invalidate_all) {
            Ok(facts) if facts.len() == indices.len() => {
                for (index, facts) in indices.into_iter().zip(facts) {
                    compiler_facts[index] = Some(facts);
                }
                return compiler_facts;
            }
            Ok(facts) => format!(
                "compiler inspectFiles returned {} entries for {} requested files",
                facts.len(),
                indices.len()
            ),
            Err(reason) => {
                self.oracle = None;
                if reason.trim().is_empty() {
                    "compiler file inspection failed".into()
                } else {
                    reason
                }
            }
        };
        self.diagnostics.push(Diagnostic {
            code: "compiler-oracle-unavailable".into(),
            message: failure,
            location: None,
        });
        compiler_facts
    }

    fn finish(
        &mut self,
        item: PreparedFile,
        facts: Option<&CompilerFileFacts>,
    ) -> Result<(String, Arc<File>), String> {
        let PreparedFile {
            path,
            len,
            modified,
            is_built,
            needs_syntax_apply,
            needs_import_scan,
            mut file,
        } = item;
        if needs_syntax_apply {
            apply_syntax_facts(Arc::make_mut(&mut file), facts, &mut self.parser)?;
        }
        self.diagnostics
            .extend(file.parse_diagnostics.iter().cloned());
        if needs_import_scan {
            self.update_imports(&mut file, facts);
        }
        if has_unexplained_css_error(&file, is_built) {
            self.diagnostics.push(Diagnostic {
                code: "parse-error".into(),
                message: "Source contains syntax the parser could not read".into(),
                location: Some(file.loc(file.tree.root_node())),
            });
        }
        self.diagnostics
            .extend(file.import_diagnostics.iter().cloned());
        self.cache.files.insert(
            path.clone(),
            CachedFile {
                built_css: is_built,
                has_built_css: self.has_built_css,
                compiler_used: self.oracle.is_some() && asks_compiler(&path),
                sha256: file.sha256.clone(),
                len,
                modified,
                file: file.clone(),
            },
        );
        Ok((path, file))
    }

    /// Scan the imports again. A file whose imports stay the same keeps its identity.
    fn update_imports(&mut self, file: &mut Arc<File>, facts: Option<&CompilerFileFacts>) {
        let scan = self.imports.scan(file, facts);
        let jsx_symbols = facts
            .filter(|facts| facts.in_program)
            .map(|facts| &facts.jsx_symbols)
            .filter(|symbols| **symbols != file.compiler_jsx_symbols);
        let default_export =
            localized_compiler_default(self.root, facts.and_then(|f| f.default_export.as_ref()));
        if !scan.differs_from(file)
            && jsx_symbols.is_none()
            && file.compiler_default_export == default_export
        {
            return;
        }
        let file = Arc::make_mut(file);
        scan.store_in(file);
        if let Some(symbols) = jsx_symbols {
            file.compiler_jsx_symbols = symbols.clone();
        }
        file.compiler_default_export = default_export;
    }
}

impl PreparedFile {
    fn compiler_request(&self, root: &Path) -> CompilerFileRequest {
        CompilerFileRequest {
            file: root.join(&self.path),
            error_ranges: if self.needs_syntax_apply {
                tree_error_ranges(&self.file.tree)
            } else {
                Vec::new()
            },
        }
    }
}

/// Whether a stylesheet has a syntax error that neither a build step nor the lenient reading of
/// a built sheet accounts for.
fn has_unexplained_css_error(file: &File, is_built: bool) -> bool {
    file.path.ends_with(".css")
        && file.tree.root_node().has_error()
        && if is_built {
            style::built::has_structural_error(file)
        } else {
            file.build_time_at_rules.is_empty() && file.build_time_imports.is_empty()
        }
}

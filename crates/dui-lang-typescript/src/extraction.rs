//! Owns extracting the source model of one TSX entry.

use super::{
    bootstrap, built_css, canvas_camera,
    cascade_sets::{canonicalize_cascade_candidate_sets, cascade_candidate_sets_for},
    catalog_preview,
    component_body::{component_functions_with_defaults, component_root},
    constants::constant_env,
    css_source,
    declared_types::fields,
    dependencies::{
        dependency_closures, dependency_content_hash, dependency_content_hash_excluding,
        stylesheet_order,
    },
    diagnostics::push_unique_diagnostics,
    document_mount,
    fingerprints::{
        SemanticStyleFingerprint, built_sheet_key, cached_font_inputs_current,
        document_supplement_key, font_intake_key, semantic_fingerprint,
    },
    fonts, hash_routes, image, message_namespace, module_exports,
    phase_log::{log_extract_phase, log_render_file, record_phase, timing_enabled},
    query_views, registry_package, render, root_classes, routes,
    slots::{props_object_name, slots},
    static_selection, style, syntax,
    syntax::{File, field, unwrap_expr},
    tables::{TableStyleInputs, materialize_tanstack_tables},
    validation::validate_or_degrade_components,
};
use crate::module_exports::ModuleDefaultExports;
use crate::syntax::{LoadStats, ParseCache};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

fn discover_built_css(project: &Path) -> Option<built_css::BuiltCssInput> {
    built_css::discover(project)
}

pub(crate) fn discover_built_css_for_cache(
    project: &Path,
    cache: &ParseCache,
) -> Option<built_css::BuiltCssInput> {
    if let Some(member) = cache.member() {
        let member = member.strip_prefix(project).ok()?;
        let mut discovered = discover_built_css(&project.join(member))?;
        for file in &mut discovered.files {
            file.path = member.join(&file.path);
        }
        for proof in &mut discovered.stylesheet_containers {
            proof.stylesheet = member.join(&proof.stylesheet);
            proof.artifact = member.join(&proof.artifact);
        }
        return Some(discovered);
    }
    discover_built_css(project)
}

pub fn extract(project: &Path, entry: &Path) -> Result<m::SourceModel, String> {
    let built = discover_built_css(project);
    extract_with_css_input(project, entry, built.as_ref())
}

pub fn extract_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let built = discover_built_css(project);
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        &mut cache,
        true,
        oracle,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

pub fn extract_with_css(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
) -> Result<m::SourceModel, String> {
    extract_at_width(project, entry, built_css, None)
}

fn extract_with_css_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
) -> Result<m::SourceModel, String> {
    extract_at_width_input(project, entry, built_css, None)
}

pub fn extract_at_width(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
) -> Result<m::SourceModel, String> {
    extract_in_context(project, entry, built_css, width, None)
}

fn extract_at_width_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
) -> Result<m::SourceModel, String> {
    extract_in_context_input(project, entry, built_css, width, None)
}

pub fn extract_in_context(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
) -> Result<m::SourceModel, String> {
    let input = built_css.map(built_css::BuiltCssInput::single);
    extract_in_context_input(project, entry, input.as_ref(), width, root_attribute)
}

pub fn extract_in_context_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let input = built_css.map(built_css::BuiltCssInput::single);
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        input.as_ref(),
        width,
        root_attribute,
        &mut cache,
        true,
        oracle,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

fn extract_in_context_input(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
) -> Result<m::SourceModel, String> {
    let mut cache = ParseCache::default();
    extract_in_context_impl(
        project,
        entry,
        built_css,
        width,
        root_attribute,
        &mut cache,
        true,
        None,
        &[],
        false,
    )
    .map(|(model, _, _)| model)
}

/// Extract with a caller-owned parse cache. Unchanged files reuse their trees; changed files are
/// the only files parsed again. Import declarations are re-read against the filesystem without
/// re-parsing so added and deleted imports stay correct.
pub fn extract_incremental(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
) -> Result<(m::SourceModel, LoadStats), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        true,
        None,
        &[],
        false,
    )
    .map(|(model, stats, _)| (model, stats))
}

/// Extract through a watcher that can prove whether module-resolution structure changed.
///
/// Pass `dependency_structure_changed` when any source file was added or removed, or when a
/// module-resolution configuration file changed. When it is false, unchanged parse trees keep
/// their previously scanned imports; files whose bytes changed are still parsed and scanned again.
pub fn extract_incremental_watched(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_incremental_watched_with_oracle(
        project,
        entry,
        cache,
        dependency_structure_changed,
        None,
        &[],
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn extract_incremental_watched_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        dependency_structure_changed,
        oracle,
        changed_files,
        invalidate_all,
    )
    .map(|(model, stats, _)| (model, stats))
}

#[allow(clippy::too_many_arguments)]
pub fn extract_incremental_watched_with_oracle_and_defaults<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_in_context_impl(
        project,
        entry,
        built.as_ref(),
        None,
        None,
        cache,
        dependency_structure_changed,
        oracle,
        changed_files,
        invalidate_all,
    )
}

fn remove_outer_ancestor_incompleteness(node: &mut m::Node) {
    if let m::Node::Element(element) = node {
        for declaration in &mut element.style {
            if let Some(cascade) = &mut declaration.cascade {
                cascade
                    .incompleteness
                    .retain(|item| item != &m::BuiltCssCascadeIncompleteness::OuterAncestor);
            }
        }
    }
    for child in node.children_mut() {
        remove_outer_ancestor_incompleteness(child);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn extract_in_context_impl<'a>(
    project: &Path,
    entry: &Path,
    built_css: Option<&built_css::BuiltCssInput>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    cache: &mut ParseCache,
    refresh_imports: bool,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    if let Some((name, value)) = root_attribute
        && (built_css.is_none()
            || !name.starts_with("data-")
            || name.len() == 5
            || [name, value].iter().any(|s| {
                s.is_empty()
                    || !s
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            }))
    {
        return Err(
            "root attribute requires built CSS and data-NAME=VALUE with simple identifiers".into(),
        );
    }
    if width.is_some() && (built_css.is_none() || width == Some(0)) {
        return Err("viewport width requires built CSS and a positive width in CSS pixels".into());
    }
    let extract_start = Instant::now();
    let mut diagnostics = Vec::new();
    if let Some(input) = built_css {
        diagnostics.extend(input.diagnostics.iter().cloned());
    }
    let built_paths = built_css.map_or_else(Vec::new, |input| input.paths());
    let load_cached_start = Instant::now();
    let (
        syntax::Sources {
            entry,
            artifact,
            mut files,
        },
        stats,
    ) = syntax::load_cached_with_oracle(
        project,
        entry,
        built_css.map(|_| built_paths.as_slice()),
        &mut diagnostics,
        cache,
        refresh_imports,
        oracle,
        changed_files,
        invalidate_all,
    )?;
    log_extract_phase("load_cached", load_cached_start);
    let external_stylesheet_start = Instant::now();
    let resources = fonts::document_resources(
        project,
        artifact.first().map(Path::new),
        built_css.and_then(|input| {
            (!input.output_root.as_os_str().is_empty()).then_some(input.output_root.as_path())
        }),
        built_css
            .map(|input| input.html_files.as_slice())
            .unwrap_or(&[]),
    );
    log_extract_phase("external_stylesheet_scan", external_stylesheet_start);
    let mut remote_files = BTreeMap::<String, Arc<File>>::new();
    let mut remote_unknown_sheets = Vec::<m::BuiltCssUnknownSheet>::new();
    let mut remote_readable_hrefs = BTreeMap::<String, (String, String)>::new();
    let mut remote_failed_stylesheets = Vec::<(String, String)>::new();
    let mut remote_records = BTreeMap::<String, m::RemoteResource>::new();
    let mut remote_parser = tree_sitter::Parser::new();
    for link in resources
        .ordered_stylesheets
        .iter()
        .filter(|link| link.external)
    {
        let url = link.key.clone();
        let position = link.position;
        let mut refused_no_rules = false;
        let (reason, fetched) = if remote_files.len() >= 32 {
            (
                Some("the remote stylesheet bound was exceeded".to_owned()),
                None,
            )
        } else {
            match dui_built_css::remote::fetch_stylesheet(&link.key) {
                dui_built_css::remote::StylesheetIntake::Readable(fetched) => {
                    for resource in
                        std::iter::once(&fetched.resource).chain(fetched.imported_resources.iter())
                    {
                        remote_records.insert(
                            resource.url.clone(),
                            dui_built_css::remote::model_resource(
                                resource,
                                m::RemoteResourceKind::Stylesheet,
                            ),
                        );
                    }
                    (fetched.import_gap.clone(), Some(fetched))
                }
                dui_built_css::remote::StylesheetIntake::Unreadable { reason, resource } => {
                    if let Some(resource) = resource {
                        refused_no_rules = resource.stylesheet_refused();
                        remote_records.insert(
                            resource.url.clone(),
                            dui_built_css::remote::model_resource(
                                &resource,
                                m::RemoteResourceKind::Stylesheet,
                            ),
                        );
                    }
                    (Some(reason), None)
                }
            }
        };
        if refused_no_rules {
            if let Some(reason) = reason {
                remote_failed_stylesheets.push((url.clone(), reason));
            }
            continue;
        }
        if let Some(fetched) = fetched {
            let sha256 = fetched.resource.sha256.clone();
            let path = format!("remote-stylesheet/{sha256}.css");
            match syntax::parse_file(&path, fetched.css, &mut remote_parser) {
                Ok(mut file) => {
                    file.sha256 = sha256.clone();
                    let file = Arc::new(file);
                    files.insert(path.clone(), file.clone());
                    remote_files.insert(url.clone(), file);
                    remote_readable_hrefs.insert(url.clone(), (url.clone(), path));
                }
                Err(parse_reason) => {
                    remote_unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position,
                        href: Some(url.clone()),
                        reason: format!("stylesheet rules could not be extracted: {parse_reason}"),
                        when: Vec::new(),
                    });
                    continue;
                }
            }
        }
        if let Some(reason) = reason {
            remote_unknown_sheets.push(m::BuiltCssUnknownSheet {
                position,
                href: Some(url),
                reason,
                when: Vec::new(),
            });
        }
    }
    let default_exports = module_exports::resolve_all_defaults(&files);
    let default_candidates =
        module_exports::cross_file_default_candidates(&files, &default_exports);
    let built_sheet_start = Instant::now();
    let theme_classes = style::built::ThemeClasses {
        dark: true,
        light: true,
    };
    let mut built_unreadable: Vec<m::UnreadableStylesheet> = Vec::new();
    let built_bundle = if artifact.is_empty() {
        None
    } else if let Some(input) = built_css {
        match built_css::load(&files, input) {
            Ok(mut bundle) => {
                built_css::weave_remote_stylesheets(
                    &mut bundle,
                    &resources.ordered_stylesheets,
                    &remote_files,
                );
                Some(bundle)
            }
            Err(reason) => {
                diagnostics.push(m::Diagnostic {
                    code: "unparseable-built-css".into(),
                    message: reason.clone(),
                    location: None,
                });
                for path in input.paths() {
                    built_unreadable.push(m::UnreadableStylesheet {
                        href: path.to_string_lossy().replace('\\', "/"),
                        reason: reason.clone(),
                    });
                }
                None
            }
        }
    } else {
        None
    };
    let built_sheet = built_bundle
        .as_ref()
        .zip(built_css)
        .and_then(|(bundle, input)| {
            let key = built_sheet_key(&bundle.sha256, input, width, root_attribute, theme_classes);
            if let Some(cached) = cache
                .built_sheet
                .as_ref()
                .filter(|cached| cached.key == key)
            {
                return Some(cached.sheet.clone());
            }
            match (syntax::CachedSheetTryBuilder {
                built: bundle.clone(),
                sheet_builder: |built| {
                    let (files, order) = built.inputs();
                    let sheet = style::built::Sheet::independent(
                        &files,
                        &order,
                        width,
                        root_attribute,
                        theme_classes,
                    )?;
                    Ok::<_, String>(sheet)
                },
            }
            .try_build())
            {
                Ok(sheet) => {
                    let sheet = std::sync::Arc::new(sheet);
                    cache.built_sheet = Some(syntax::CachedBuiltSheet {
                        key,
                        sheet: sheet.clone(),
                    });
                    Some(sheet)
                }
                Err(reason) => {
                    diagnostics.push(m::Diagnostic {
                        code: "unparseable-built-css".into(),
                        message: reason.clone(),
                        location: None,
                    });
                    for path in input.paths() {
                        built_unreadable.push(m::UnreadableStylesheet {
                            href: path.to_string_lossy().replace('\\', "/"),
                            reason: reason.clone(),
                        });
                    }
                    None
                }
            }
        });
    let built = built_sheet.as_ref().map(|sheet| sheet.borrow_sheet());
    if let Some(sheet) = built {
        for entry in sheet.unparseable_stylesheets() {
            built_unreadable.push(m::UnreadableStylesheet {
                href: entry.path.clone(),
                reason: entry.reason.clone(),
            });
        }
    }
    log_extract_phase("built_sheet_parse", built_sheet_start);
    let source_sheets_start = Instant::now();
    let mut sheet_diagnostics = Vec::new();
    let sheet_order = stylesheet_order(&files, &entry);
    let mut build_time_sheets = BTreeSet::new();
    if built.is_none() {
        for path in &sheet_order {
            if !path.ends_with(".css")
                || path.ends_with(".module.css")
                || artifact.iter().any(|built| built == path)
            {
                continue;
            }
            let Some(file) = files.get(path) else {
                continue;
            };
            if let Some(finding) = file
                .build_time_imports
                .first()
                .or_else(|| file.build_time_at_rules.first())
            {
                build_time_sheets.insert(path.clone());
                sheet_diagnostics.push(m::Diagnostic {
                    code: "stylesheet-needs-build".into(),
                    message: format!("{}: {}", css_source::NEEDS_BUILD_REASON, finding.summary),
                    location: Some(finding.location.clone()),
                });
            }
        }
        // Propagate transitively across `@import` edges: a stylesheet importing a build-time-only
        // stylesheet also requires a build.
        loop {
            let mut added = false;
            for path in &sheet_order {
                if !path.ends_with(".css")
                    || path.ends_with(".module.css")
                    || build_time_sheets.contains(path)
                {
                    continue;
                }
                if files.get(path).is_some_and(|file| {
                    file.imports
                        .iter()
                        .any(|imported| build_time_sheets.contains(imported))
                }) {
                    build_time_sheets.insert(path.clone());
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
    }
    let stylesheet_needs_build = built.is_none() && !build_time_sheets.is_empty();
    let source_sheets: Vec<_> = if built.is_some() {
        Vec::new()
    } else {
        sheet_order
            .iter()
            .filter(|path| {
                path.ends_with(".css")
                    && !path.ends_with(".module.css")
                    && !artifact.iter().any(|built| built == *path)
                    && !build_time_sheets.contains(*path)
            })
            .cloned()
            .filter_map(|path| {
                let file = files.get(&path)?;
                match style::built::Sheet::source(file) {
                    Ok(sheet) => {
                        // A successfully parsed sheet can still carry evidence such as
                        // declarations dropped at parse time; none of it may be silent.
                        sheet_diagnostics.extend(sheet.diagnostics().iter().cloned());
                        Some(sheet)
                    }
                    Err(reason) => {
                        sheet_diagnostics.push(m::Diagnostic {
                            code: "unsupported-stylesheet".into(),
                            message: reason,
                            location: None,
                        });
                        None
                    }
                }
            })
            .collect()
    };
    log_extract_phase("source_sheet_parse", source_sheets_start);
    let model_scan_start = Instant::now();
    let mut model = m::SourceModel {
        schema_version: m::SCHEMA_VERSION,
        extractor: m::Extractor {
            name: "dui-lang-typescript".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        files: vec![],
        screens: vec![],
        components: vec![],
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: built.map(|sheet| sheet.cascade_model()),
        motion: vec![],
        item_schemas: vec![],
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: vec![],
        edges: vec![],
        redirect_edges: vec![],
        diagnostics,
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
    };
    if let Some(sheet) = built {
        model
            .diagnostics
            .extend(sheet.diagnostics().iter().cloned());
    }
    model.diagnostics.extend(sheet_diagnostics);
    let dependency_closures = dependency_closures(&files);
    let mut dependency_hashes: BTreeMap<String, String> = dependency_closures
        .iter()
        .map(|(path, closure)| (path.clone(), dependency_content_hash(&files, closure)))
        .collect();
    for (path, names) in &default_candidates {
        if let Some(hash) = dependency_hashes.get_mut(path) {
            hash.push_str(":default-export-candidates:");
            hash.push_str(&names.join(","));
        }
    }
    let mut catalogs = BTreeMap::new();
    for module in files.values().flat_map(|file| file.json_modules.values()) {
        catalogs.insert(&module.path, &module.sha256);
    }
    for (path, hash) in catalogs {
        model.files.push(m::SourceFile {
            path: path.clone(),
            language: m::Language::Json,
            sha256: hash.clone(),
            imports: Vec::new(),
        });
    }
    let registry_packages = registry_package::RegistryPackages::load(project, &files);
    let mut signatures = BTreeMap::new();
    let mut binding_signatures = BTreeMap::new();
    for file in files.values() {
        let css = file.path.ends_with(".css");
        model.files.push(m::SourceFile {
            path: file.path.clone(),
            language: if css {
                m::Language::Css
            } else {
                m::Language::Typescript
            },
            sha256: file.sha256.clone(),
            imports: file
                .imports
                .iter()
                .chain(file.json_modules.values().map(|module| &module.path))
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
        });
        let is_build_time_css = build_time_sheets.contains(&file.path);
        let dependency_hash = format!(
            "{}{}{}",
            dependency_hashes[&file.path],
            registry_packages.fingerprint(&file.path),
            if is_build_time_css {
                ":build-time-css"
            } else {
                ""
            }
        );
        let facts = if let Some((key, facts)) = cache.facts.get(&file.path) {
            (*key == dependency_hash).then(|| (key.clone(), facts.clone()))
        } else {
            None
        };
        let (_, facts) = facts.unwrap_or_else(|| {
            let mut tokens = Vec::new();
            let mut item_schemas: Vec<m::ItemSchema> = Vec::new();
            let mut file_signatures = Vec::new();
            let mut sample_diagnostics = Vec::new();
            if css {
                if !is_build_time_css {
                    tokens.extend(style::theme(file));
                }
            } else {
                for n in file.declarations().into_iter().filter(|n| {
                    n.kind() == "interface_declaration"
                        || (n.kind() == "type_alias_declaration"
                            && field(*n, "value").is_some_and(|value| unwrap_expr(value).kind() == "object_type"))
                }) {
                    let body = if n.kind() == "interface_declaration" {
                        field(n, "body")
                    } else {
                        field(n, "value").map(unwrap_expr)
                    };
                    if let (Some(name), Some(body)) = (file.name(n, "name"), body) {
                        let id = format!("{}#{name}", file.path);
                        let parsed_fields = fields(&files, file, body);
                        if let Some(existing) =
                            item_schemas.iter_mut().find(|schema| schema.id == id)
                        {
                            for field in parsed_fields {
                                if !existing.fields.iter().any(|old| old.name == field.name) {
                                    existing.fields.push(field);
                                }
                            }
                        } else {
                            item_schemas.push(m::ItemSchema {
                                id,
                                name: name.into(),
                                fields: parsed_fields,
                                origin: m::Origin::Syntax,
                                location: file.loc(n),
                            });
                        }
                    }
                }
                if file.path.ends_with(".tsx") || file.path.ends_with(".jsx") {
                    for (name, f) in component_functions_with_defaults(file, &default_candidates) {
                        let id = format!("{}#{name}", file.path);
                        let mut public_names = BTreeMap::new();
                        let bindings = slots(
                            &files,
                            file,
                            f,
                            &id,
                            &mut sample_diagnostics,
                            &mut public_names,
                        );
                        if !public_names.is_empty() {
                            let mut keys = std::collections::BTreeSet::new();
                            let duplicate = bindings.iter().filter(|s| s.kind == m::SlotKind::Prop)
                                .find(|s| !keys.insert(public_names.get(&s.name).unwrap_or(&s.name)));
                            if let Some(slot) = duplicate {
                                sample_diagnostics.push(m::Diagnostic {
                                    code: "repeated-destructured-prop".into(),
                                    message: "The same public property has multiple lexical bindings; its prop signature remains unresolved.".into(),
                                    location: Some(slot.location.clone()),
                                });
                                public_names.clear();
                            }
                        }
                        file_signatures.push(syntax::ComponentSignature {
                            id,
                            bindings,
                            public_names,
                        });
                    }
                }
            }
            let session_reads = if css {
                Vec::new()
            } else if let Some(reads) = &file.compiler_session_reads {
                reads.clone()
            } else {
                crate::session_reads::extract(file)
            };
            let session_writes = if css {
                Vec::new()
            } else {
                file.compiler_session_writes.clone()
            };
            let fetch_reads = if css {
                Vec::new()
            } else {
                file.compiler_fetch_reads.clone()
            };
            let facts = Arc::new(syntax::FileFacts {
                tokens,
                item_schemas,
                signatures: file_signatures,
                sample_diagnostics,
                session_reads,
                session_writes,
                fetch_reads,
            });
            cache
                .facts
                .insert(file.path.clone(), (dependency_hash, facts.clone()));
            (String::new(), facts)
        });
        model
            .diagnostics
            .extend(facts.sample_diagnostics.iter().cloned());
        model.tokens.extend(facts.tokens.iter().cloned());
        model
            .item_schemas
            .extend(facts.item_schemas.iter().cloned());
        model
            .session_reads
            .extend(facts.session_reads.iter().cloned());
        model
            .session_writes
            .extend(facts.session_writes.iter().cloned());
        model.fetch_reads.extend(facts.fetch_reads.iter().cloned());
        for signature in &facts.signatures {
            let mut public = signature.bindings.clone();
            if !signature.public_names.is_empty() {
                binding_signatures.insert(signature.id.clone(), signature.bindings.clone());
                let mut used = std::collections::BTreeSet::new();
                for slot in public
                    .iter_mut()
                    .filter(|slot| slot.kind == m::SlotKind::Prop)
                {
                    if let Some(key) = signature.public_names.get(&slot.name) {
                        slot.name.clone_from(key);
                    }
                    used.insert(slot.name.clone());
                }
                // A component may rename a prop to declare a local with the public name.
                // Keep the lexical slot id intact and disambiguate only its display name.
                for slot in public
                    .iter_mut()
                    .filter(|slot| slot.kind != m::SlotKind::Prop)
                {
                    while !used.insert(slot.name.clone()) {
                        slot.name.insert_str(0, "local:");
                    }
                }
            }
            signatures.insert(signature.id.clone(), public);
        }
    }
    log_extract_phase("model_files_tokens_schemas_signatures", model_scan_start);
    let root_classes = root_classes::default_document_classes(&files);
    let modules_start = Instant::now();
    let modules = style::modules::Modules::new(&files);
    log_extract_phase("module_css_parse", modules_start);
    let catalog_preview = catalog_preview::Preview::load(project, &files);
    if let Some(preview) = &catalog_preview {
        for (path, hash) in &preview.files {
            if !model.files.iter().any(|f| f.path == *path) {
                model.files.push(m::SourceFile {
                    path: path.clone(),
                    sha256: hash.clone(),
                    language: if path.ends_with(".json") {
                        m::Language::Json
                    } else {
                        m::Language::Typescript
                    },
                    imports: vec![],
                });
            }
        }
    }
    let message_catalogs = message_namespace::Catalog::reachable(project, &files);
    for catalog in &message_catalogs {
        for (path, hash) in &catalog.files {
            if !path.ends_with(".json") || model.files.iter().any(|file| file.path == *path) {
                continue;
            }
            model.files.push(m::SourceFile {
                path: path.clone(),
                sha256: hash.clone(),
                language: m::Language::Json,
                imports: vec![],
            });
        }
    }
    let component_render_start = Instant::now();
    let mut render_reused: u64 = 0;
    let mut render_fresh: u64 = 0;
    for file in files
        .values()
        .filter(|f| f.path.ends_with(".tsx") || f.path.ends_with(".jsx"))
    {
        let file_render_start = Instant::now();
        let preview = catalog_preview.as_ref().filter(|p| p.applies(file));
        let messages = message_namespace::Catalog::for_file(&message_catalogs, &files, file);
        // Locale catalog bytes are not part of the file fingerprint. A component records the
        // static keys it rendered and stays cached until one of those values, including
        // presence, changes. A non-literal key is an opaque unresolved translation and does
        // not read catalog bytes, so it does not invalidate this component.
        let dependency_hash = if let Some(preview) = preview {
            dependency_content_hash_excluding(
                &files,
                &dependency_closures[&file.path],
                preview.catalog_paths(),
            )
        } else {
            dependency_hashes[&file.path].clone()
        };
        let mut fingerprint = semantic_fingerprint(
            &files,
            &dependency_hash,
            &entry,
            SemanticStyleFingerprint {
                artifact: &artifact,
                sheet_order: &sheet_order,
                width,
                root_attribute,
                theme_classes,
                stylesheet_needs_build,
            },
        );
        if let Some(p) = preview {
            for (path, hash) in &p.files {
                if p.catalog_paths().contains(path) {
                    continue;
                }
                fingerprint.push_str(hash);
            }
            if let Some(owner) = model.files.iter_mut().find(|f| f.path == file.path) {
                owner
                    .imports
                    .extend(p.files.keys().filter(|k| *k != &file.path).cloned());
                owner.imports.sort();
                owner.imports.dedup();
            }
        }
        if let Some(catalog) = messages {
            fingerprint.push_str("paraglide-message-catalog");
            for hash in catalog.files.values() {
                fingerprint.push_str(hash);
            }
            if let Some(owner) = model.files.iter_mut().find(|item| item.path == file.path) {
                owner.imports.extend(
                    catalog
                        .files
                        .keys()
                        .filter(|path| path.ends_with(".json") && *path != &file.path)
                        .cloned(),
                );
                owner.imports.sort();
                owner.imports.dedup();
            }
        }
        fingerprint.push_str(&registry_packages.fingerprint(&file.path));
        let mut parts = Vec::new();
        let mut saw_screen = false;
        let mut file_reused = 0u64;
        let mut file_fresh = 0u64;
        for (name, f) in component_functions_with_defaults(file, &default_candidates) {
            let id = format!("{}#{name}", file.path);
            let reused = cache.rendered.get(&file.path).and_then(|cached| {
                if !cached.cacheable || cached.fingerprint != fingerprint {
                    return None;
                }
                cached
                    .parts
                    .iter()
                    .find(|part| part.components.iter().any(|component| component.id == id))
                    .filter(|part| {
                        preview.is_none_or(|preview| preview.dependency_current(&part.catalog))
                    })
                    .cloned()
            });
            if let Some(part) = reused {
                if let Some(table) = model.built_css_cascade.as_mut() {
                    for set in &part.cascade_candidate_sets {
                        if !table
                            .candidate_sets
                            .iter()
                            .any(|existing| existing.id == set.id)
                        {
                            table.candidate_sets.push(set.clone());
                        }
                    }
                }
                model.components.extend(part.components.iter().cloned());
                model.edges.extend(part.edges.iter().cloned());
                model.diagnostics.extend(part.diagnostics.iter().cloned());
                parts.push(part);
                file_reused += 1;
                continue;
            }
            if let Some(preview) = preview {
                preview.clear_use();
            }
            let component_start = model.components.len();
            let screen_start = model.screens.len();
            let edge_start = model.edges.len();
            let diagnostic_start = model.diagnostics.len();
            let mut slot_values = binding_signatures
                .get(&id)
                .unwrap_or(&signatures[&id])
                .clone();
            if let Some(p) = preview
                && !slot_values.iter().any(|slot| slot.name == "$previewLocale")
                && p.has_consumer(file, f)
            {
                slot_values.push(p.slot(file, f, &id));
                p.diagnostics(file, f, &slot_values, &mut model.diagnostics);
            }
            let referenced = render::Context::referenced_factories(file, f, &slot_values);
            if let Some(catalog) = messages {
                let calls = catalog.component_calls(&files, file, f, referenced.direct_calls());
                if catalog.declares(&files, file, &calls)
                    && !slot_values.iter().any(|slot| slot.name == "$previewLocale")
                {
                    slot_values.push(catalog.slot(file, f, &id));
                }
                catalog.diagnostics(
                    &files,
                    file,
                    f,
                    &calls,
                    &slot_values,
                    &mut model.diagnostics,
                );
            }
            let slot = &slot_values;
            let mut cx = render::Context {
                catalog_preview: preview,
                message_catalog: messages,
                file,
                component: Some(f),
                files: &files,
                slots: slot,
                props_object: props_object_name(file, f),
                class_render: f.kind() == "method_definition",
                stylesheet_needs_build,
                built,
                sources: &source_sheets,
                modules: modules.bindings(file, f),
                signatures: &signatures,
                items: vec![],
                item_types: BTreeMap::new(),
                table_template: false,
                bindings: vec![],
                constants: constant_env(file, f, slot),
                jsx_const_uses: Vec::new(),
                model: &mut model,
                pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                registry: Some(&registry_packages),
                use_render_rule: registry_packages
                    .render_rule(&file.path)
                    .map(|(rule, _)| rule.to_owned()),
            };
            let mut root = component_root(&mut cx, f, format!("{id}@0"));
            canvas_camera::apply(&cx, f, &mut root);
            let mut initials = cx.collection_initials(f);
            let mut factories = cx.factory_initials(referenced);
            let pending = cx.pending_diagnostics.into_inner();
            push_unique_diagnostics(&mut model.diagnostics, pending);
            for slot in &mut slot_values {
                if let Some(initial) = initials.remove(&slot.id) {
                    slot.initial = Some(initial);
                }
                if let Some(initial) = factories.remove(&slot.id) {
                    slot.initial = Some(initial);
                    slot.kind = m::SlotKind::Local;
                }
            }
            if binding_signatures.contains_key(&id) {
                for (slot, public) in slot_values.iter_mut().zip(&signatures[&id]) {
                    slot.name.clone_from(&public.name);
                }
            }
            model.components.push(m::Component {
                id,
                name,
                location: file.loc(f),
                slots: slot_values,
                root,
            });
            if model.screens.len() > screen_start {
                saw_screen = true;
            }
            let catalog = match preview {
                Some(preview) => preview.dependency(&preview.snapshot_use()),
                None => catalog_preview::CatalogDependency::None,
            };
            let cascade_candidate_sets =
                cascade_candidate_sets_for(&model, &model.components[component_start..]);
            parts.push(syntax::RenderedPart {
                components: model.components[component_start..].to_vec(),
                edges: model.edges[edge_start..].to_vec(),
                diagnostics: model.diagnostics[diagnostic_start..].to_vec(),
                cascade_candidate_sets,
                catalog,
            });
            file_fresh += 1;
        }
        cache.rendered.insert(
            file.path.clone(),
            syntax::RenderedFile {
                fingerprint,
                cacheable: !saw_screen,
                parts,
            },
        );
        render_reused += file_reused;
        render_fresh += file_fresh;
        log_render_file(&file.path, file_fresh == 0, file_render_start);
    }
    if timing_enabled() {
        eprintln!(
            "{{\"kind\":\"render-reuse\",\"reused\":{},\"rendered\":{}}}",
            render_reused, render_fresh
        );
    }
    log_extract_phase("component_model_render", component_render_start);
    materialize_tanstack_tables(
        &files,
        &mut model,
        &signatures,
        &binding_signatures,
        TableStyleInputs {
            modules: &modules,
            stylesheet_needs_build,
            built,
            sources: &source_sheets,
        },
    );
    let route_discovery_start = Instant::now();
    routes::discover(&files, &mut model);
    log_extract_phase("route_discovery", route_discovery_start);
    let route_postprocess_start = Instant::now();
    let mut pending_bootstrap_diag: Option<m::Diagnostic> = None;
    if model.screens.is_empty() {
        let entry_file = &files[&entry];
        match bootstrap::discover_mounted_root(&files, entry_file, &model) {
            bootstrap::Discovery::Component(id) => {
                if let Some(c) = model.components.iter().find(|c| c.id == id) {
                    model.screens.push(m::Screen {
                        route_template: None,
                        id: c.id.clone(),
                        name: c.name.clone(),
                        route: None,
                        component: c.id.clone(),
                        layout_chain: Vec::new(),
                        origin: m::Origin::Syntax,
                        location: c.location.clone(),
                    });
                }
            }
            bootstrap::Discovery::InlineJsx { node, name } => {
                let base_id = format!("{}#{name}", entry_file.path);
                let id = if model.components.iter().any(|c| c.id == base_id) {
                    format!("{base_id}@mount@{}", node.start_byte())
                } else {
                    base_id
                };
                let preview = catalog_preview.as_ref().filter(|p| p.applies(entry_file));
                let messages =
                    message_namespace::Catalog::for_file(&message_catalogs, &files, entry_file);
                let mut cx = render::Context {
                    catalog_preview: preview,
                    message_catalog: messages,
                    file: entry_file,
                    component: None,
                    files: &files,
                    slots: &[],
                    props_object: None,
                    class_render: false,
                    stylesheet_needs_build,
                    built,
                    sources: &source_sheets,
                    modules: modules.bindings(entry_file, node),
                    signatures: &signatures,
                    items: vec![],
                    item_types: BTreeMap::new(),
                    table_template: false,
                    bindings: vec![],
                    constants: BTreeMap::new(),
                    jsx_const_uses: Vec::new(),
                    model: &mut model,
                    pending_diagnostics: std::cell::RefCell::new(Vec::new()),
                    registry: Some(&registry_packages),
                    use_render_rule: registry_packages
                        .render_rule(&entry_file.path)
                        .map(|(rule, _)| rule.to_owned()),
                };
                let root = cx.node(node, format!("{id}@0"));
                let pending = cx.pending_diagnostics.into_inner();
                push_unique_diagnostics(&mut model.diagnostics, pending);
                let location = entry_file.loc(node);
                model.components.push(m::Component {
                    id: id.clone(),
                    name: name.clone(),
                    location: location.clone(),
                    slots: Vec::new(),
                    root,
                });
                model.screens.push(m::Screen {
                    route_template: None,
                    id: id.clone(),
                    name,
                    route: None,
                    component: id,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location,
                });
            }
            bootstrap::Discovery::Unresolved { reason, location } => {
                pending_bootstrap_diag = Some(m::Diagnostic {
                    code: "unresolved-bootstrap-mount".into(),
                    message: format!("{entry}: {reason}"),
                    location: Some(location),
                });
            }
            bootstrap::Discovery::None => {
                let candidates: Vec<_> = model
                    .components
                    .iter()
                    .filter(|c| c.location.file == entry)
                    .collect();
                let default_resolution = module_exports::resolve_default_export(&files, entry_file);
                if let Err(error) = &default_resolution
                    && error.reason != "module does not declare a default export"
                {
                    model.diagnostics.push(m::Diagnostic {
                        code: "unresolved-default-export".into(),
                        message: format!("{}: {}", entry, error.reason),
                        location: error.location.clone(),
                    });
                }
                let default_resolution = default_resolution.ok();
                let explicit_nonrenderable =
                    default_resolution.as_ref().is_some_and(|(target, name)| {
                        target.renderable_component_declaration(name).is_none()
                    });
                let default = default_resolution.and_then(|(target, name)| {
                    target.renderable_component_declaration(name)?;
                    let id = format!("{}#{name}", target.path);
                    model.components.iter().find(|c| c.id == id)
                });
                let exported: Vec<_> = entry_file
                    .exported_names()
                    .into_iter()
                    .filter_map(|exported| candidates.iter().find(|c| c.name == exported).copied())
                    .collect();
                let root = if explicit_nonrenderable {
                    None
                } else {
                    default
                        .or(match candidates.as_slice() {
                            [root] => Some(*root),
                            _ => None,
                        })
                        .or(match exported.as_slice() {
                            [root] => Some(*root),
                            _ => None,
                        })
                };
                if let Some(c) = root {
                    model.screens.push(m::Screen {
                        route_template: None,
                        id: c.id.clone(),
                        name: c.name.clone(),
                        route: None,
                        component: c.id.clone(),
                        layout_chain: Vec::new(),
                        origin: m::Origin::Syntax,
                        location: c.location.clone(),
                    })
                }
            }
        }
    }
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    hash_routes::apply(&files[&entry], &mut model);
    query_views::apply(&files, &entry, &mut model);
    if model.screens.is_empty()
        && let Some(diag) = pending_bootstrap_diag
    {
        model.diagnostics.push(diag);
    }
    for e in &mut model.edges {
        if let m::EdgeTarget::Route { route } = &e.to
            && model
                .screens
                .iter()
                .any(|s| s.route.as_ref() == Some(route))
        {
            e.to = m::EdgeTarget::Screen {
                screen: format!("route:{route}"),
            }
        }
    }
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.item_schemas.sort_by(|a, b| a.id.cmp(&b.id));
    model.tokens.sort_by(|a, b| a.id.cmp(&b.id));
    log_extract_phase("route_postprocess", route_postprocess_start);
    let document_style_start = Instant::now();
    if let Some(sheet) = &built {
        model.document_style = sheet.document_style(&root_classes);
    } else {
        model.document_style = source_sheets
            .iter()
            .rev()
            .find_map(|sheet| sheet.document_style(&root_classes));
        let supplement_key = document_supplement_key(
            &files,
            &sheet_order,
            &artifact,
            stylesheet_needs_build,
            model.document_style.as_ref(),
        );
        let supplement_start = Instant::now();
        if let Some(cached) = cache
            .document_supplement
            .as_ref()
            .filter(|cached| cached.key == supplement_key)
        {
            model.document_style.clone_from(&cached.style);
        } else {
            model.document_style = if stylesheet_needs_build {
                style::document::unresolved_for_build(
                    model.document_style,
                    &files,
                    &sheet_order,
                    &artifact,
                )
            } else {
                style::document::supplement(
                    model.document_style,
                    &files,
                    &sheet_order,
                    &artifact,
                    false,
                )
            };
            cache.document_supplement = Some(syntax::CachedDocumentSupplement {
                key: supplement_key,
                style: model.document_style.clone(),
            });
        }
        record_phase("document_style_supplement", supplement_start, false);
    }
    log_extract_phase("document_style", document_style_start);
    let external_stylesheet_start = Instant::now();
    let resources = fonts::document_resources(
        project,
        artifact.first().map(Path::new),
        built_css.and_then(|input| {
            (!input.output_root.as_os_str().is_empty()).then_some(input.output_root.as_path())
        }),
        built_css
            .map(|input| input.html_files.as_slice())
            .unwrap_or(&[]),
    );
    log_extract_phase("external_stylesheet_scan", external_stylesheet_start);
    if let Some(html) = &resources.html_file
        && let Ok(html_src) = fs::read_to_string(project.join(&html.path))
        && let Some(entry_file) = files.get(&entry)
    {
        let mount_ancestors = document_mount::mount_ancestors(&html.path, &html_src, entry_file);
        if !mount_ancestors.is_empty() {
            model
                .document_style
                .get_or_insert_with(m::DocumentStyle::default)
                .mount_ancestors = mount_ancestors;
            for component in &mut model.components {
                remove_outer_ancestor_incompleteness(&mut component.root);
            }
        }
    }
    let font_face_start = Instant::now();
    if let Some(html) = resources.html_file.clone()
        && !model.files.iter().any(|file| file.path == html.path)
    {
        model.files.push(html);
    }
    let stylesheet_containers = built_css
        .map(|input| input.stylesheet_containers.as_slice())
        .unwrap_or(&[]);
    let font_key = font_intake_key(&files, &artifact, &resources, stylesheet_containers);
    let mut intake = if let Some(cached) = cache.fonts.as_ref().filter(|cached| {
        cached.key == font_key && cached_font_inputs_current(project, &cached.intake)
    }) {
        cached.intake.clone()
    } else {
        let diagnostic_start = model.diagnostics.len();
        let intake = fonts::font_faces(
            project,
            &files,
            &artifact,
            &resources,
            stylesheet_containers,
            &mut model.diagnostics,
        );
        if model.diagnostics.len() == diagnostic_start {
            cache.fonts = Some(syntax::CachedFontIntake {
                key: font_key,
                intake: intake.clone(),
            });
        } else {
            cache.fonts = None;
        }
        intake
    };
    fonts::apply_included_font_face_evidence(project, &resources, &mut intake.faces);
    for file in intake.extra_files {
        if !model
            .files
            .iter()
            .any(|existing| existing.path == file.path)
        {
            model.files.push(file);
        }
    }
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
    if !stylesheet_containers.is_empty() {
        let document = model.document_style.get_or_insert_with(Default::default);
        document.stylesheet_containers = stylesheet_containers
            .iter()
            .map(|proof| m::StylesheetContainerProof {
                stylesheet: proof.stylesheet.to_string_lossy().replace('\\', "/"),
                stylesheet_sha256: proof.stylesheet_sha256.clone(),
                artifact: proof.artifact.to_string_lossy().replace('\\', "/"),
                artifact_sha256: proof.artifact_sha256.clone(),
            })
            .collect();
    }
    if !resources.external_stylesheets.is_empty() || !intake.faces.is_empty() {
        let document = model
            .document_style
            .get_or_insert_with(|| m::DocumentStyle {
                display_classes: Default::default(),
                root: None,
                body: None,
                root_font_size: None,
                color_scheme: None,
                external_stylesheets: vec![],
                remote_resources: vec![],
                page_styles: None,
                style_evidence: vec![],
                font_faces: vec![],
                stylesheet_containers: vec![],
                mount_ancestors: vec![],
            });
        document.external_stylesheets = resources.external_stylesheets.clone();
        document.remote_resources = remote_records.values().cloned().collect();
        document.font_faces = intake.faces;
        if !resources.external_stylesheets.is_empty() {
            let screens: Vec<String> = model
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect();
            for screen in screens {
                for href in &resources.external_stylesheets {
                    if let Some((href, path)) = remote_readable_hrefs.get(href) {
                        document.record_readable_stylesheet(
                            &screen,
                            Some(m::StyleEvidenceKind::StylesheetLink),
                            m::ReadableStylesheet {
                                href: Some(href.clone()),
                                file: Some(path.clone()),
                                cascade_file: Some(path.clone()),
                                source_start: None,
                                source_end: None,
                            },
                        );
                    } else if !remote_failed_stylesheets
                        .iter()
                        .any(|(failed, _)| failed == href)
                    {
                        let reason = remote_unknown_sheets
                            .iter()
                            .find(|sheet| sheet.href.as_deref() == Some(href.as_str()))
                            .map(|sheet| sheet.reason.clone())
                            .unwrap_or_else(|| {
                                "external stylesheet rules are unavailable without fetching"
                                    .to_owned()
                            });
                        document.record_style_evidence(
                            &screen,
                            Some(m::StyleEvidenceKind::StylesheetLink),
                            Some(m::UnreadableStylesheet {
                                href: href.clone(),
                                reason,
                            }),
                        );
                    }
                }
            }
        }
    }
    for (href, _, reason) in &resources.failed_stylesheets {
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(m::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
    for (href, reason) in &remote_failed_stylesheets {
        let message = format!("{href}: {reason}");
        if !model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            model.diagnostics.push(m::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }
    for (href, _, reason) in &resources.unreadable_stylesheets {
        built_unreadable.push(m::UnreadableStylesheet {
            href: href.clone(),
            reason: reason.clone(),
        });
    }
    if !built_unreadable.is_empty() {
        let screens: Vec<String> = model
            .screens
            .iter()
            .map(|screen| screen.id.clone())
            .collect();
        if !screens.is_empty() {
            let document = model.document_style.get_or_insert_with(Default::default);
            for screen in &screens {
                for entry in &built_unreadable {
                    document.record_style_evidence(
                        screen,
                        Some(m::StyleEvidenceKind::StylesheetLink),
                        Some(entry.clone()),
                    );
                }
            }
        }
    }
    if !resources.local_stylesheets.is_empty() {
        let cascade_input_paths: BTreeSet<String> = built_paths
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        let screens: Vec<String> = model
            .screens
            .iter()
            .map(|screen| screen.id.clone())
            .collect();
        let document = model.document_style.get_or_insert_with(Default::default);
        for screen in screens {
            for (path, _) in &resources.local_stylesheets {
                let Ok(src) = fs::read_to_string(project.join(path)) else {
                    continue;
                };
                if dui_css::StylesheetFile::parse(path.clone(), src).is_err() {
                    continue;
                }
                document.record_readable_stylesheet(
                    &screen,
                    Some(m::StyleEvidenceKind::StylesheetLink),
                    m::ReadableStylesheet {
                        href: None,
                        file: Some(path.clone()),
                        cascade_file: cascade_input_paths.contains(path).then(|| path.clone()),
                        source_start: None,
                        source_end: None,
                    },
                );
            }
        }
    }
    if let Some(table) = model.built_css_cascade.as_mut() {
        table.unknown_sheets.extend(remote_unknown_sheets);
        table.unknown_sheets.sort_by_key(|sheet| sheet.position);
        table
            .unknown_sheets
            .dedup_by(|a, b| a.position == b.position && a.href == b.href && a.reason == b.reason);
        let mut position = table
            .unknown_sheets
            .last()
            .map_or(0, |sheet| sheet.position.saturating_add(1));
        let mut seen: BTreeSet<(String, String)> = table
            .unknown_sheets
            .iter()
            .map(|sheet| (sheet.href.clone().unwrap_or_default(), sheet.reason.clone()))
            .collect();
        let mut push_unknown = |href: String, reason: String| {
            if seen.insert((href.clone(), reason.clone())) {
                table.unknown_sheets.push(m::BuiltCssUnknownSheet {
                    position,
                    href: Some(href),
                    reason,
                    when: Vec::new(),
                });
                position = position.saturating_add(1);
            }
        };
        for entry in &built_unreadable {
            push_unknown(entry.href.clone(), entry.reason.clone());
        }
        table.unknown_sheets.sort_by_key(|sheet| sheet.position);
    }
    log_extract_phase("font_face_scan", font_face_start);
    static_selection::apply(project, &files, &mut model);
    image::apply(project, &mut model);
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    canonicalize_cascade_candidate_sets(&mut model);
    let validate_start = Instant::now();
    validate_or_degrade_components(&mut model, "invalid source model")?;
    log_extract_phase("validate_model", validate_start);
    log_extract_phase("extract_total", extract_start);
    Ok((model, stats, default_exports))
}

//! Owns extracting the source model of one TSX entry.
//!
//! `request` says what to read. `remote_stylesheets`, `built_sheet` and `source_sheets` read
//! the styles, `file_facts` and `translations` the per-file facts. `component_rendering` turns
//! components into model nodes and `entry_screen` picks a screen when no route does.
//! `document_style`, `font_intake` and `stylesheet_evidence` describe the document around them.

mod built_sheet;
mod component_rendering;
mod document_style;
mod entry_screen;
mod file_facts;
mod font_intake;
mod remote_stylesheets;
mod request;
mod source_sheets;
mod stylesheet_evidence;
mod translations;

use self::{
    built_sheet::{BuiltSheet, THEME_CLASSES},
    component_rendering::ComponentRenderer,
    file_facts::FileFactsReader,
    remote_stylesheets::RemoteStylesheets,
    source_sheets::SourceSheets,
    stylesheet_evidence::StylesheetEvidence,
    translations::Translations,
};
use super::{
    built_css,
    cascade_sets::canonicalize_cascade_candidate_sets,
    dependencies::Dependencies,
    document_mount,
    fingerprints::SemanticStyleFingerprint,
    fonts::DocumentResources,
    hash_routes, image,
    module_exports::{self, ModuleDefaultExports},
    parse_cache::{LoadStats, ParseCache},
    phase_log::log_extract_phase,
    query_views,
    registry_package::RegistryPackages,
    render_scope::RenderScope,
    routes, source_loading, static_selection,
    style::modules::Modules,
    symbols::Files,
    tables::materialize_tanstack_tables,
    validation::validate_or_degrade_components,
};
use dui_core::source_model as m;
use dui_ports::TypeOracleSession;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

pub(crate) use self::request::{ExtractionRequest, Refresh};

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

/// Extract once, without a cache to fill for a later call.
fn extract_uncached<'a>(
    request: ExtractionRequest<'_>,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let mut cache = ParseCache::default();
    extract_request(request, Refresh::IMPORTS, &mut cache, oracle).map(|(model, _, _)| model)
}

pub fn extract(project: &Path, entry: &Path) -> Result<m::SourceModel, String> {
    extract_with_oracle(project, entry, None)
}

pub fn extract_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let built = discover_built_css(project);
    extract_uncached(
        ExtractionRequest::new(project, entry, built.as_ref()),
        oracle,
    )
}

pub fn extract_with_css(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
) -> Result<m::SourceModel, String> {
    extract_at_width(project, entry, built_css, None)
}

pub fn extract_at_width(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
) -> Result<m::SourceModel, String> {
    extract_in_context(project, entry, built_css, width, None)
}

pub fn extract_in_context(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
) -> Result<m::SourceModel, String> {
    extract_in_context_with_oracle(project, entry, built_css, width, root_attribute, None)
}

pub fn extract_in_context_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    built_css: Option<&Path>,
    width: Option<u32>,
    root_attribute: Option<(&str, &str)>,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let input = built_css.map(built_css::BuiltCssInput::single);
    let request = ExtractionRequest {
        width,
        root_attribute,
        ..ExtractionRequest::new(project, entry, input.as_ref())
    };
    extract_uncached(request, oracle)
}

/// Extract with a caller-owned parse cache. Unchanged files reuse their trees; changed files are
/// the only files parsed again. Import declarations are re-read against the filesystem without
/// re-parsing so added and deleted imports stay correct.
pub fn extract_incremental(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_incremental_watched(project, entry, cache, true)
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

pub fn extract_incremental_watched_with_oracle<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_incremental_watched_with_oracle_and_defaults(
        project,
        entry,
        cache,
        dependency_structure_changed,
        oracle,
        changed_files,
        invalidate_all,
    )
    .map(|(model, stats, _)| (model, stats))
}

pub fn extract_incremental_watched_with_oracle_and_defaults<'a>(
    project: &Path,
    entry: &Path,
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    let built = discover_built_css_for_cache(project, cache);
    extract_request(
        ExtractionRequest::new(project, entry, built.as_ref()),
        Refresh {
            imports: dependency_structure_changed,
            changed_files,
            invalidate_all,
        },
        cache,
        oracle,
    )
}

pub(crate) fn extract_request<'a>(
    request: ExtractionRequest<'_>,
    refresh: Refresh<'_>,
    cache: &mut ParseCache,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    request.validate()?;
    let extract_start = Instant::now();
    let project = request.project;
    let mut diagnostics = request
        .built_css
        .map_or_else(Vec::new, |input| input.diagnostics.clone());
    let (sources, stats) = load_sources(&request, refresh, cache, oracle, &mut diagnostics)?;
    let source_loading::Sources {
        entry,
        artifact,
        mut files,
    } = sources;
    let resources = request.document_resources(&artifact);
    let remote = RemoteStylesheets::fetch(&resources, &mut files);
    let files = files;
    let default_exports = module_exports::resolve_all_defaults(&files);
    let default_candidates =
        module_exports::cross_file_default_candidates(&files, &default_exports);
    let built = BuiltSheet::load(
        &request,
        &artifact,
        &files,
        &resources.ordered_stylesheets,
        &remote,
        cache,
        &mut diagnostics,
    );
    let source = SourceSheets::load(&files, &entry, &artifact, built.sheet().is_some());
    if let Some(sheet) = built.sheet() {
        diagnostics.extend(sheet.diagnostics().iter().cloned());
    }
    diagnostics.extend(source.diagnostics.iter().cloned());
    let mut model = empty_model(
        diagnostics,
        built.sheet().map(|sheet| sheet.cascade_model()),
    );

    let dependencies = Dependencies::of(&files, &default_candidates);
    let registry = RegistryPackages::load(project, &files);
    let signatures = FileFactsReader {
        files: &files,
        dependencies: &dependencies,
        registry: &registry,
        build_time_sheets: &source.build_time,
        default_candidates: &default_candidates,
    }
    .add_to(&mut model, cache);
    let modules_start = Instant::now();
    let modules = Modules::new(&files);
    log_extract_phase("module_css_parse", modules_start);
    let translations = Translations::load(project, &files);
    translations.add_files_to(&mut model);
    let renderer = ComponentRenderer {
        scope: RenderScope {
            files: &files,
            signatures: &signatures.public,
            modules: &modules,
            stylesheet_needs_build: source.needs_build(),
            built: built.sheet(),
            sources: &source.sheets,
        },
        signatures: &signatures,
        translations: &translations,
        registry: &registry,
        dependencies: &dependencies,
        default_candidates: &default_candidates,
        entry: &entry,
        style_inputs: SemanticStyleFingerprint {
            artifact: &artifact,
            sheet_order: &source.order,
            width: request.width,
            root_attribute: request.root_attribute,
            theme_classes: THEME_CLASSES,
            stylesheet_needs_build: source.needs_build(),
        },
    };
    renderer.render_all(&mut model, cache);
    materialize_tanstack_tables(renderer.scope, &signatures.lexical, &mut model);
    add_screens(&renderer, &mut model);

    model.document_style =
        document_style::document_style(&files, &artifact, built.sheet(), &source, cache);
    let resources = request.document_resources(&artifact);
    add_mount_ancestors(project, &resources, &files, &entry, &mut model);
    let font_face_start = Instant::now();
    if let Some(html) = &resources.html_file
        && !model.files.iter().any(|file| file.path == html.path)
    {
        model.files.push(html.clone());
    }
    let faces = font_intake::font_faces(&request, &files, &artifact, &resources, &mut model, cache);
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
    StylesheetEvidence {
        request: &request,
        resources: &resources,
        remote,
        unreadable: built.unreadable,
    }
    .add_to(faces, &mut model);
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

fn load_sources<'a>(
    request: &ExtractionRequest<'_>,
    refresh: Refresh<'_>,
    cache: &mut ParseCache,
    oracle: Option<&mut (dyn TypeOracleSession + 'a)>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Result<(source_loading::Sources, LoadStats), String> {
    let start = Instant::now();
    let built_paths = request.built_css.map(|input| input.paths());
    let loaded = source_loading::load_cached_with_oracle(
        request.project,
        request.entry,
        built_paths.as_deref(),
        diagnostics,
        cache,
        refresh.imports,
        oracle,
        refresh.changed_files,
        refresh.invalidate_all,
    )?;
    log_extract_phase("load_cached", start);
    Ok(loaded)
}

fn empty_model(
    diagnostics: Vec<m::Diagnostic>,
    built_css_cascade: Option<m::BuiltCssCascade>,
) -> m::SourceModel {
    m::SourceModel {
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
        built_css_cascade,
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
    }
}

/// Add the screens routes, the entry, hashes and query views declare, then order the model.
fn add_screens(renderer: &ComponentRenderer<'_>, model: &mut m::SourceModel) {
    let files = renderer.scope.files;
    let entry = renderer.entry;
    let discovery_start = Instant::now();
    routes::discover(files, model);
    log_extract_phase("route_discovery", discovery_start);
    let postprocess_start = Instant::now();
    let unresolved_mount = if model.screens.is_empty() {
        entry_screen::add_entry_screen(renderer, model)
    } else {
        None
    };
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    hash_routes::apply(&files[entry], model);
    query_views::apply(files, entry, model);
    if model.screens.is_empty() {
        model.diagnostics.extend(unresolved_mount);
    }
    for edge in &mut model.edges {
        if let m::EdgeTarget::Route { route } = &edge.to
            && model
                .screens
                .iter()
                .any(|screen| screen.route.as_ref() == Some(route))
        {
            edge.to = m::EdgeTarget::Screen {
                screen: format!("route:{route}"),
            }
        }
    }
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    model.edges.sort_by(|a, b| a.id.cmp(&b.id));
    model.item_schemas.sort_by(|a, b| a.id.cmp(&b.id));
    model.tokens.sort_by(|a, b| a.id.cmp(&b.id));
    log_extract_phase("route_postprocess", postprocess_start);
}

/// With the elements around the mount point known, no cascade is missing its outer ancestors.
fn add_mount_ancestors(
    project: &Path,
    resources: &DocumentResources,
    files: &Files,
    entry: &str,
    model: &mut m::SourceModel,
) {
    let Some(html) = &resources.html_file else {
        return;
    };
    let Ok(html_src) = fs::read_to_string(project.join(&html.path)) else {
        return;
    };
    let Some(entry_file) = files.get(entry) else {
        return;
    };
    let mount_ancestors = document_mount::mount_ancestors(&html.path, &html_src, entry_file);
    if mount_ancestors.is_empty() {
        return;
    }
    model.document_style.get_or_insert_default().mount_ancestors = mount_ancestors;
    for component in &mut model.components {
        remove_outer_ancestor_incompleteness(&mut component.root);
    }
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

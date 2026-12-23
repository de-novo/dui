//! Extracts the model of a set of documents, given as entries or as a directory.

use super::{
    cascade::{OrderedCssInput, build_shared_cascade, ordered_css_inputs},
    declared,
    directory::{self, DirectoryScope},
    document::extract_document,
    dom::{Dom, parse_html_in_site},
    fonts,
    media_assets::{MediaAsset, sha256},
    paths::{entry_site_relative, project_relative, resolve_html_link, safe_project_path},
    style_evidence::{document_files, document_style_evidence},
    unknown_sheets::scan_static_unknown_sheets,
};
use dui_core::{html_parser, source_model as m};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// Extraction result. The model is self-contained schema-v1 JSON; assets must be copied beside it
/// by the caller when an archive is written.
#[derive(Clone, Debug)]
pub struct Extraction {
    pub model: m::SourceModel,
    pub assets: Vec<MediaAsset>,
}

/// Extract a source model and bounded local media assets from static HTML entries served under
/// `site_root`, which must be `project` or a directory inside `project`. Entries seed the crawl in
/// the order given; literal same-root links then add further documents breadth-first.
///
/// Leading-slash `href` / `src` references and screen routes resolve relative to `site_root`,
/// while recorded source file paths, locations and media asset paths remain project-relative.
pub fn extract_with_assets_in_root_entries<P: AsRef<Path>>(
    project: &Path,
    site_root: &Path,
    entries: &[P],
) -> Result<Extraction, String> {
    extract_entries(project, site_root, entries, false)
}

fn extract_entries<P: AsRef<Path>>(
    project: &Path,
    site_root: &Path,
    entries: &[P],
    include_declared: bool,
) -> Result<Extraction, String> {
    if entries.is_empty() {
        return Err("at least one HTML entry is required".into());
    }
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let site_full = if site_root.is_absolute() {
        site_root.to_owned()
    } else {
        project.join(site_root)
    };
    let site_root = site_full.canonicalize().map_err(|e| e.to_string())?;
    if !site_root.starts_with(&project) || !site_root.is_dir() {
        return Err("HTML root must be a directory inside the project".into());
    }
    let site_prefix = site_root
        .strip_prefix(&project)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    let mut html_paths = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries {
        let site_path = entry_site_relative(&project, &site_root, &site_prefix, entry.as_ref())?;
        if seen.insert(site_path.clone()) {
            html_paths.push(site_path);
        }
    }
    let Some(entry_site_rel) = html_paths.first().cloned() else {
        return Err("at least one HTML entry is required".into());
    };
    let mut doms = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut cursor = 0usize;
    while cursor < html_paths.len() {
        let site_path = html_paths[cursor].clone();
        cursor += 1;
        let project_path = project_relative(&site_prefix, &site_path);
        let src = fs::read_to_string(site_root.join(&site_path))
            .map_err(|e| format!("{project_path}: {e}"))?;
        let dom = parse_html_in_site(&project_path, &site_path, src)?;
        for node in &dom.nodes {
            if node.tag.as_deref() != Some("a") {
                continue;
            }
            let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                continue;
            };
            if let Some(file) = resolve_html_link(&site_root, &site_path, href)
                && safe_project_path(&site_root, &file).is_some()
                && seen.insert(file.clone())
            {
                html_paths.push(file);
            }
        }
        doms.insert(site_path, dom);
    }

    // Preserve the original crawl order and do not recursively crawl unlinked pages.
    if include_declared && entry_site_rel == "index.html" {
        match declared::additional(&site_root, &doms[&entry_site_rel], &seen) {
            Ok(extra) => {
                if extra.from_sitemap > 0 {
                    diagnostics.push(m::Diagnostic {
                        code: "static-sitemap-documents".into(),
                        message: format!("{} additional local HTML documents match the sitemap. File routes do not establish public URLs, navigation or execution.", extra.from_sitemap),
                        location: None,
                    });
                }
                html_paths.extend(extra.documents.keys().cloned());
                doms.extend(extra.documents);
            }
            Err(reason) => diagnostics.push(m::Diagnostic {
                code: "static-page-inventory-limit".into(),
                message: reason.into(),
                location: None,
            }),
        }
    }

    finish_documents(
        site_root,
        site_prefix,
        html_paths,
        doms,
        Some(entry_site_rel),
        diagnostics,
    )
}

/// Map only standalone HTML documents under an explicit project-relative directory.
/// The project remains the root for asset paths and file routes. A directory has
/// no single entry document from which to inherit global styles.
pub fn extract_directory(project: &Path, directory: &Path) -> Result<Extraction, String> {
    extract_directory_with_scope(project, directory, DirectoryScope::Recursive)
}

/// Select documents without changing the site root or following navigation links.
pub fn extract_directory_with_scope(
    project: &Path,
    directory: &Path,
    scope: DirectoryScope,
) -> Result<Extraction, String> {
    let root = project.canonicalize().map_err(|e| e.to_string())?;
    let doms = directory::documents(&root, directory, scope)?;
    let selection = match scope {
        DirectoryScope::Recursive => "by directory",
        DirectoryScope::Direct => "in the selected directory only, excluding subdirectories",
    };
    let paths = doms.keys().cloned().collect::<Vec<_>>();
    let diagnostics = vec![m::Diagnostic {
        code: "static-html-directory".into(),
        message: format!(
            "{} local HTML documents were selected {selection}. File routes do not establish public URLs, navigation or execution.",
            paths.len()
        ),
        location: None,
    }];
    finish_documents(root, String::new(), paths, doms, None, diagnostics)
}

fn finish_documents(
    site_root: PathBuf,
    site_prefix: String,
    html_paths: Vec<String>,
    doms: BTreeMap<String, Dom>,
    entry_site_rel: Option<String>,
    mut diagnostics: Vec<m::Diagnostic>,
) -> Result<Extraction, String> {
    // Report recovery for every selected document, including sitemap entries.
    for path in &html_paths {
        let dom = &doms[path];
        let message = match dom.recovery {
            html_parser::HtmlRecovery::None => continue,
            html_parser::HtmlRecovery::RedundantDataAttributes => {
                "repeated identical HTML data attributes were discarded"
            }
            html_parser::HtmlRecovery::ImpliedParagraph => {
                "an unmatched paragraph end following a block produced an implied empty paragraph"
            }
            html_parser::HtmlRecovery::DuplicateClass => {
                "duplicate class attributes were discarded after the first class"
            }
            html_parser::HtmlRecovery::IgnoredFlowEnd => {
                "an unmatched end tag was ignored before the surrounding block closed"
            }
            html_parser::HtmlRecovery::Incomplete => {
                "HTML parse errors were recovered by the clean-room HTML parser"
            }
        };
        diagnostics.push(m::Diagnostic {
            code: "html-parse-recovered".into(),
            message: format!("{}: {message}", dom.path),
            location: None,
        });
    }

    // Link and style-element order across the breadth-first documents is extraction evidence.
    // The shared CSS crate parses and records that order; it does not decide the cascade here.
    let separate = entry_site_rel.is_none() && !directory::same_sheet_sequence(&doms);
    let (ordered_css, remote_css, remote_records) = if separate {
        (Vec::new(), BTreeMap::new(), BTreeMap::new())
    } else {
        ordered_css_inputs(&doms, &html_paths, &site_prefix, entry_site_rel.is_none())
    };
    let mut css_files = BTreeMap::new();
    for remote in remote_css.values() {
        if let (Some(path), Some(hash)) = (&remote.cascade_path, &remote.sha256) {
            css_files.insert(path.clone(), hash.clone());
        }
    }
    for input in &ordered_css {
        if let OrderedCssInput::Linked {
            site_path,
            project_path,
        } = input
            && let Some(full) = safe_project_path(&site_root, site_path)
            && let Ok(bytes) = fs::read(full)
        {
            css_files.insert(project_path.clone(), sha256(&bytes));
        }
    }
    let shared_cascade = if separate {
        diagnostics.push(m::Diagnostic {
            code: "html-directory-distinct-styles".into(),
            message: "The directory records document-specific stylesheet sequences.".into(),
            location: None,
        });
        None
    } else {
        build_shared_cascade(
            &ordered_css,
            &site_root,
            &doms,
            &mut diagnostics,
            scan_static_unknown_sheets(&doms, &html_paths, &site_root, &remote_css),
        )
    };
    // Every document of a shared directory links the same sheet sequence, so the first one
    // declares the faces of all of them. Separate sequences are scanned per page below.
    let font_document = match &entry_site_rel {
        Some(entry) => Some(entry),
        None if !separate => html_paths.first(),
        None => None,
    };
    let mut font_intake = font_document
        .and_then(|path| doms.get(path))
        .map(|entry_dom| fonts::intake(&site_root, &site_prefix, entry_dom))
        .unwrap_or_default();
    diagnostics.append(&mut font_intake.diagnostics);

    let mut assets = BTreeMap::new();
    let mut screens = Vec::new();
    let mut components = Vec::new();
    let mut edges = Vec::new();
    let mut document_style = None;
    if separate {
        let pages = directory::page_styles(
            &site_root,
            &doms,
            &mut css_files,
            &mut font_intake,
            &mut diagnostics,
        )?;
        document_style = Some(m::DocumentStyle {
            page_styles: Some(pages),
            ..Default::default()
        });
    }
    for site_path in &html_paths {
        let dom = &doms[site_path];
        let (s, c, e, document, script_has_unproven_effects) = extract_document(
            &site_root,
            &site_prefix,
            dom,
            shared_cascade.as_ref().map(|shared| &shared.table),
            shared_cascade
                .as_ref()
                .map_or("", |shared| shared.candidate_set_id.as_str()),
            &mut assets,
            &mut diagnostics,
        );
        let evidence = document_style_evidence(
            &site_root,
            &site_prefix,
            dom,
            script_has_unproven_effects,
            &s.iter().map(|screen| screen.id.clone()).collect::<Vec<_>>(),
            &mut diagnostics,
            &remote_css,
        );
        screens.extend(s);
        components.extend(c);
        edges.extend(e);
        if !evidence.is_empty() {
            let target = document_style.get_or_insert_with(m::DocumentStyle::default);
            target.style_evidence.extend(evidence);
        }
        if Some(site_path) == entry_site_rel.as_ref()
            && let Some(document) = document
        {
            let target = document_style.get_or_insert_with(m::DocumentStyle::default);
            target.display_classes = document.display_classes;
            target.root = document.root;
            target.body = document.body;
            target.root_font_size = document.root_font_size;
            target.color_scheme = document.color_scheme;
            target.mount_ancestors = document.mount_ancestors;
        }
    }

    // Cascade stylesheet provenance and font-scan provenance share one content-hash cache,
    // so the same URL replays identical bytes in both. Merge keyed by URL and kind, which is
    // also the sorted order the model requires.
    let mut merged_records = BTreeMap::<(String, m::RemoteResourceKind), m::RemoteResource>::new();
    for record in remote_records
        .values()
        .chain(font_intake.remote_resources.values())
    {
        merged_records.insert((record.url.clone(), record.kind), record.clone());
    }
    if !merged_records.is_empty() {
        let document = document_style.get_or_insert_with(m::DocumentStyle::default);
        document.remote_resources = merged_records.values().cloned().collect();
    }

    if !font_intake.faces.is_empty()
        || !font_intake.palettes.is_empty()
        || !font_intake.external_stylesheets.is_empty()
    {
        let document = document_style.get_or_insert_with(|| m::DocumentStyle {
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
            font_palette_values: vec![],
            stylesheet_containers: vec![],
            mount_ancestors: vec![],
        });
        document.font_faces = font_intake.faces;
        document.font_palette_values = font_intake.palettes;
        document.external_stylesheets = font_intake.external_stylesheets;
    }
    for (path, hash) in font_intake.files {
        if path.ends_with(".css") {
            css_files.entry(path).or_insert(hash);
        }
    }

    // Route edges pointing at unavailable HTML stay explicit route targets instead of pretending
    // they are screens.
    let screen_ids: BTreeSet<String> = screens.iter().map(|screen| screen.id.clone()).collect();
    for edge in &mut edges {
        if let m::EdgeTarget::Screen { screen } = &edge.to
            && !screen_ids.contains(screen)
        {
            edge.to = m::EdgeTarget::Route {
                route: screen.trim_start_matches("route:").into(),
            };
        }
    }

    let mut files: Vec<m::SourceFile> = html_paths
        .iter()
        .map(|site_path| {
            let dom = &doms[site_path];
            let mut imports: Vec<String> = document_files(dom)
                .into_iter()
                .map(|import| project_relative(&site_prefix, &import))
                .filter(|import| css_files.contains_key(import))
                .collect();
            // The source model stores imports in sorted order. Cascade order is the link order
            // used while parsing, above.
            imports.sort();
            m::SourceFile {
                path: dom.path.clone(),
                language: m::Language::Html,
                sha256: sha256(dom.src.as_bytes()),
                imports,
            }
        })
        .collect();
    files.extend(css_files.into_iter().map(|(path, hash)| m::SourceFile {
        imports: font_intake.imports.get(&path).cloned().unwrap_or_default(),
        path,
        language: m::Language::Css,
        sha256: hash,
    }));
    files.sort_by(|a, b| a.path.cmp(&b.path));
    screens.sort_by(|a, b| a.id.cmp(&b.id));
    components.sort_by(|a, b| a.id.cmp(&b.id));
    edges.sort_by(|a, b| a.id.cmp(&b.id));
    edges.dedup_by(|a, b| a.id == b.id);
    let model = m::SourceModel {
        schema_version: m::SCHEMA_VERSION,
        extractor: m::Extractor {
            name: "dui-lang-html".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        files,
        screens,
        components,
        document_style,
        document_ancestry: Vec::new(),
        motion: vec![],
        animations: vec![],
        item_schemas: vec![],
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: vec![],
        edges,
        redirect_edges: Vec::new(),
        diagnostics,
        built_css_cascade: shared_cascade.map(|shared| shared.table),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
        text_selection: None,
    };
    if let Err(errors) = m::validate(&model) {
        return Err(errors
            .into_iter()
            .map(|error| error.to_string())
            .collect::<Vec<_>>()
            .join("; "));
    }
    Ok(Extraction {
        model,
        assets: assets.into_values().collect(),
    })
}

/// Extract a source model and bounded local media assets from one static HTML entry served under
/// `site_root`. This is the single-entry form of [`extract_with_assets_in_root_entries`].
pub fn extract_with_assets_in_root(
    project: &Path,
    site_root: &Path,
    entry: &Path,
) -> Result<Extraction, String> {
    extract_with_assets_in_root_entries(project, site_root, &[entry])
}

/// Extract a source model and bounded local media assets from a static HTML entry.
///
/// `entry` may be project-relative or absolute. Linked same-project `.html` documents are read
/// breadth-first from literal anchors. At the site root, matching document URLs can additionally
/// identify unlinked directory indexes and anchor a local sitemap. Page scripts are analysed with the bounded first-visit
/// semantics documented for the source model; no browser or page process runs. Stylesheet facts come from local
/// `<link rel="stylesheet">` files and media conditions remain symbolic model conditions.
pub fn extract_with_assets(project: &Path, entry: &Path) -> Result<Extraction, String> {
    extract_entries(project, Path::new("."), &[entry], true)
}

/// Extract only the schema-v1 model. Use [`extract_with_assets`] when writing an archive.
pub fn extract(project: &Path, entry: &Path) -> Result<m::SourceModel, String> {
    extract_with_assets(project, entry).map(|extraction| extraction.model)
}

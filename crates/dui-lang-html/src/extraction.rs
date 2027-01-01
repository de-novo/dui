//! Extracts the model of a set of documents, given as entries or as a directory.

use super::{
    cascade::{
        OrderedCssInput, SharedCascade, StylesheetInputs, build_shared_cascade, ordered_css_inputs,
    },
    declared,
    directory::{self, DirectoryScope},
    document::extract_document,
    dom::{Dom, parse_html_in_site},
    external_styles::RemoteCssState,
    fonts::{self, FontIntake},
    media_assets::{MediaAsset, sha256},
    page_styles,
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

    Documents {
        site_root,
        site_prefix,
        paths: html_paths,
        doms,
        entry: Some(entry_site_rel),
    }
    .extract(diagnostics)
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
    let directory::Selection {
        documents: doms,
        left_out,
    } = directory::documents(&root, directory, scope)?;
    let selection = match scope {
        DirectoryScope::Recursive => "by directory",
        DirectoryScope::Direct => "in the selected directory only, excluding subdirectories",
    };
    let paths = doms.keys().cloned().collect::<Vec<_>>();
    let mut diagnostics = vec![m::Diagnostic {
        code: "static-html-directory".into(),
        message: format!(
            "{} local HTML documents were selected {selection}. File routes do not establish public URLs, navigation or execution.",
            paths.len()
        ),
        location: None,
    }];
    let reasons = directory::describe(&left_out).into_iter();
    diagnostics.extend(reasons.map(|message| m::Diagnostic {
        code: "static-html-left-out".into(),
        message,
        location: None,
    }));
    Documents {
        site_root: root,
        site_prefix: String::new(),
        paths,
        doms,
        entry: None,
    }
    .extract(diagnostics)
}

/// The model of one document that another one holds. Its links lead away from the page, so no
/// other document is read for it.
pub(super) fn extract_embedded(
    site_root: &Path,
    site_prefix: &str,
    dom: Dom,
) -> Result<Extraction, String> {
    let path = dom.site_path.clone();
    Documents {
        site_root: site_root.to_owned(),
        site_prefix: site_prefix.to_owned(),
        paths: vec![path.clone()],
        doms: BTreeMap::from([(path.clone(), dom)]),
        entry: Some(path),
    }
    .extract(Vec::new())
}

/// The parsed documents one model is made of.
struct Documents {
    site_root: PathBuf,
    site_prefix: String,
    /// The site paths of the documents, in the order they were found.
    paths: Vec<String>,
    doms: BTreeMap<String, Dom>,
    /// The document whose root styles the whole model takes; none for a directory.
    entry: Option<String>,
}

/// The stylesheets of the documents, before any element is read.
struct SharedStyles {
    /// The documents link different sheets, so that nothing is shared.
    separate: bool,
    cascade: Option<SharedCascade>,
    /// The content hash of each stylesheet file.
    css_files: BTreeMap<String, String>,
    remote_css: BTreeMap<String, RemoteCssState>,
    remote_records: BTreeMap<String, m::RemoteResource>,
}

/// What the documents hold, gathered one after the other.
#[derive(Default)]
struct Contents {
    assets: BTreeMap<String, MediaAsset>,
    screens: Vec<m::Screen>,
    components: Vec<m::Component>,
    edges: Vec<m::Edge>,
    document_style: Option<m::DocumentStyle>,
}

impl Documents {
    fn extract(self, mut diagnostics: Vec<m::Diagnostic>) -> Result<Extraction, String> {
        self.report_recovery(&mut diagnostics);
        let mut styles = self.shared_styles(&mut diagnostics);
        let mut fonts = self.fonts(styles.separate);
        diagnostics.append(&mut fonts.diagnostics);
        let mut contents = Contents::default();
        if styles.separate {
            let pages = page_styles::page_styles(
                &self.site_root,
                &self.doms,
                &mut styles.css_files,
                &mut fonts,
                &mut diagnostics,
            )?;
            contents.document_style().page_styles = Some(pages);
        }
        for site_path in &self.paths {
            self.read(site_path, &styles, &mut contents, &mut diagnostics);
        }
        contents.add_remote_resources(&styles.remote_records, &fonts.remote_resources);
        for (path, hash) in std::mem::take(&mut fonts.files) {
            if path.ends_with(".css") {
                styles.css_files.entry(path).or_insert(hash);
            }
        }
        let files = self.source_files(styles.css_files, &fonts.imports);
        contents.add_fonts(fonts);
        contents.finish(files, styles.cascade, diagnostics)
    }

    /// Report recovery for every selected document, including sitemap entries.
    fn report_recovery(&self, diagnostics: &mut Vec<m::Diagnostic>) {
        for path in &self.paths {
            let dom = &self.doms[path];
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
                html_parser::HtmlRecovery::IgnoredTag => {
                    "a tag that has no effect at its place was ignored"
                }
                html_parser::HtmlRecovery::EndedElement => {
                    "a start tag ended the open elements that cannot hold it"
                }
                html_parser::HtmlRecovery::RepeatedStructure => {
                    "a repeated html, head or body start tag was joined with the element that was already there"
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
    }

    /// Link and style-element order across the breadth-first documents is extraction
    /// evidence. The shared CSS crate parses and records that order; it does not decide the
    /// cascade here.
    fn shared_styles(&self, diagnostics: &mut Vec<m::Diagnostic>) -> SharedStyles {
        if self.entry.is_none() && !page_styles::same_sheet_sequence(&self.doms) {
            diagnostics.push(m::Diagnostic {
                code: "html-directory-distinct-styles".into(),
                message: "The directory records document-specific stylesheet sequences.".into(),
                location: None,
            });
            return SharedStyles {
                separate: true,
                cascade: None,
                css_files: BTreeMap::new(),
                remote_css: BTreeMap::new(),
                remote_records: BTreeMap::new(),
            };
        }
        let StylesheetInputs {
            ordered: ordered_css,
            remotes: remote_css,
            records: remote_records,
        } = ordered_css_inputs(
            &self.doms,
            &self.paths,
            &self.site_prefix,
            self.entry.is_none(),
        );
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
                && let Some(full) = safe_project_path(&self.site_root, site_path)
                && let Ok(bytes) = fs::read(full)
            {
                css_files.insert(project_path.clone(), sha256(&bytes));
            }
        }
        let cascade = build_shared_cascade(
            &ordered_css,
            &self.site_root,
            &self.doms,
            diagnostics,
            scan_static_unknown_sheets(&self.doms, &self.paths, &self.site_root, &remote_css),
        );
        SharedStyles {
            separate: false,
            cascade,
            css_files,
            remote_css,
            remote_records,
        }
    }

    /// Every document of a shared directory links the same sheet sequence, so the first one
    /// declares the faces of all of them. Separate sequences are scanned per page.
    fn fonts(&self, separate: bool) -> FontIntake {
        match &self.entry {
            Some(entry) => Some(entry),
            None if !separate => self.paths.first(),
            None => None,
        }
        .and_then(|path| self.doms.get(path))
        .map(|dom| fonts::intake(&self.site_root, &self.site_prefix, dom))
        .unwrap_or_default()
    }

    /// Adds the screens, components, links and style evidence of one document.
    fn read(
        &self,
        site_path: &String,
        styles: &SharedStyles,
        contents: &mut Contents,
        diagnostics: &mut Vec<m::Diagnostic>,
    ) {
        let dom = &self.doms[site_path];
        let cascade = styles.cascade.as_ref();
        let (screens, components, edges, document, script_has_unproven_effects) = extract_document(
            &self.site_root,
            &self.site_prefix,
            dom,
            cascade.map(|shared| &shared.table),
            cascade.map_or("", |shared| shared.candidate_set_id.as_str()),
            &mut contents.assets,
            diagnostics,
        );
        let evidence = document_style_evidence(
            &self.site_root,
            &self.site_prefix,
            dom,
            script_has_unproven_effects,
            &screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect::<Vec<_>>(),
            diagnostics,
            &styles.remote_css,
        );
        contents.screens.extend(screens);
        contents.components.extend(components);
        contents.edges.extend(edges);
        if !evidence.is_empty() {
            contents.document_style().style_evidence.extend(evidence);
        }
        if Some(site_path) == self.entry.as_ref()
            && let Some(document) = document
        {
            let target = contents.document_style();
            target.display_classes = document.display_classes;
            target.root = document.root;
            target.body = document.body;
            target.root_font_size = document.root_font_size;
            target.color_scheme = document.color_scheme;
            target.mount_ancestors = document.mount_ancestors;
        }
    }

    fn source_files(
        &self,
        css_files: BTreeMap<String, String>,
        css_imports: &BTreeMap<String, Vec<String>>,
    ) -> Vec<m::SourceFile> {
        let mut files: Vec<m::SourceFile> = self
            .paths
            .iter()
            .map(|site_path| {
                let dom = &self.doms[site_path];
                let mut imports: Vec<String> = document_files(dom)
                    .into_iter()
                    .map(|import| project_relative(&self.site_prefix, &import))
                    .filter(|import| css_files.contains_key(import))
                    .collect();
                // The source model stores imports in sorted order. Cascade order is the link
                // order used while parsing.
                imports.sort();
                m::SourceFile {
                    path: dom.path.clone(),
                    language: m::Language::Html,
                    sha256: sha256(dom.src.as_bytes()),
                    imports,
                }
            })
            .collect();
        files.extend(css_files.iter().map(|(path, hash)| {
            m::SourceFile {
                // An `@import` of a file that was not read is an unread sheet of the documents,
                // not a file of the model.
                imports: css_imports
                    .get(path)
                    .into_iter()
                    .flatten()
                    .filter(|import| *import != path && css_files.contains_key(*import))
                    .cloned()
                    .collect(),
                path: path.clone(),
                language: m::Language::Css,
                sha256: hash.clone(),
            }
        }));
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files
    }
}

impl Contents {
    fn document_style(&mut self) -> &mut m::DocumentStyle {
        self.document_style.get_or_insert_default()
    }

    /// Cascade stylesheet provenance and font-scan provenance share one content-hash cache,
    /// so the same URL replays identical bytes in both. Merge keyed by URL and kind, which
    /// is also the sorted order the model requires.
    fn add_remote_resources(
        &mut self,
        stylesheets: &BTreeMap<String, m::RemoteResource>,
        fonts: &BTreeMap<(String, m::RemoteResourceKind), m::RemoteResource>,
    ) {
        let merged: BTreeMap<_, _> = stylesheets
            .values()
            .chain(fonts.values())
            .map(|record| ((record.url.clone(), record.kind), record.clone()))
            .collect();
        if !merged.is_empty() {
            self.document_style().remote_resources = merged.into_values().collect();
        }
    }

    fn add_fonts(&mut self, fonts: FontIntake) {
        if fonts.faces.is_empty()
            && fonts.palettes.is_empty()
            && fonts.external_stylesheets.is_empty()
        {
            return;
        }
        let document = self.document_style();
        document.font_faces = fonts.faces;
        document.font_palette_values = fonts.palettes;
        document.external_stylesheets = fonts.external_stylesheets;
    }

    /// Route edges pointing at unavailable HTML stay explicit route targets instead of
    /// pretending they are screens.
    fn retarget_edges(&mut self) {
        let screens: BTreeSet<&str> = self
            .screens
            .iter()
            .map(|screen| screen.id.as_str())
            .collect();
        for edge in &mut self.edges {
            if let m::EdgeTarget::Screen { screen } = &edge.to
                && !screens.contains(screen.as_str())
            {
                edge.to = m::EdgeTarget::Route {
                    route: screen.trim_start_matches("route:").into(),
                };
            }
        }
    }

    fn finish(
        mut self,
        files: Vec<m::SourceFile>,
        cascade: Option<SharedCascade>,
        diagnostics: Vec<m::Diagnostic>,
    ) -> Result<Extraction, String> {
        self.retarget_edges();
        self.screens.sort_by(|a, b| a.id.cmp(&b.id));
        self.components.sort_by(|a, b| a.id.cmp(&b.id));
        self.edges.sort_by(|a, b| a.id.cmp(&b.id));
        self.edges.dedup_by(|a, b| a.id == b.id);
        let model = m::SourceModel {
            schema_version: m::SCHEMA_VERSION,
            extractor: m::Extractor {
                name: "dui-lang-html".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
            files,
            screens: self.screens,
            components: self.components,
            document_style: self.document_style,
            document_ancestry: Vec::new(),
            motion: vec![],
            animations: vec![],
            item_schemas: vec![],
            session_reads: vec![],
            session_writes: vec![],
            fetch_reads: vec![],
            tokens: vec![],
            edges: self.edges,
            redirect_edges: Vec::new(),
            diagnostics,
            built_css_cascade: cascade.map(|shared| shared.table),
            mock_values: Vec::new(),
            viewport_values: Vec::new(),
            environment: None,
            executed_document: None,
            text_selection: None,
        };
        m::validate(&model).map_err(|errors| {
            errors
                .into_iter()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        Ok(Extraction {
            model,
            assets: self.assets.into_values().collect(),
        })
    }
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

//! Font faces of a stylesheet and of everything it imports.

use super::document::imported_evidence;
use super::served::{ServedSheet, address_of};
use super::sheet::{CssSheet, MAX_CSS_BYTES, import_urls, unquote_css};
use super::source::{FontFiles, fetch_public, normalize_local_path};
use super::url::{Url, public_https_url};
use crate::css_source::{CssImportResolution, resolve_css_import, unknown_at_rules};
use crate::syntax::children;
use dui_built_css::remote;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use tree_sitter::Node as Ast;

const MAX_REMOTE_SHEETS: usize = 16;

#[derive(Clone)]
pub(crate) struct FontIntake {
    pub faces: Vec<m::FontFace>,
    pub extra_files: Vec<m::SourceFile>,
}

/// Collects the font faces of stylesheets and of what they import, each sheet once.
pub(super) struct FontCollector<'a> {
    project: &'a Path,
    pub(super) files: FontFiles<'a>,
    /// The sheet that is read now, when a running server gave it.
    pub(super) served: Option<ServedSheet>,
    faces: Vec<m::FontFace>,
    extra_files: Vec<m::SourceFile>,
    seen_sheets: BTreeSet<String>,
    bounded_sheets: usize,
}

/// The declarations of one `@font-face` rule that the model keeps.
#[derive(Default)]
struct FaceDeclarations {
    family: Option<String>,
    src: Option<String>,
    descriptors: BTreeMap<String, String>,
}

impl FaceDeclarations {
    fn read(sheet: &CssSheet, rule: Ast<'_>) -> Self {
        let mut out = Self::default();
        for declaration in children(rule)
            .into_iter()
            .flat_map(children)
            .filter(|part| part.kind() == "declaration")
        {
            let Some((name, value)) = sheet.text(declaration).split_once(':') else {
                continue;
            };
            let name = name.trim();
            let value = value.trim().trim_end_matches(';').trim();
            let key = match name {
                "font-family" => {
                    out.family = Some(unquote_css(value));
                    continue;
                }
                "src" => {
                    out.src = Some(value.to_owned());
                    continue;
                }
                "font-style" | "font-weight" | "font-stretch" | "font-display" => {
                    name.trim_start_matches("font-")
                }
                "unicode-range"
                | "size-adjust"
                | "ascent-override"
                | "descent-override"
                | "line-gap-override"
                | "font-feature-settings"
                | "font-variation-settings" => name,
                _ => continue,
            };
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            out.descriptors.insert(key.to_owned(), value);
        }
        out
    }
}

fn is_font_face(sheet: &CssSheet, node: Ast<'_>) -> bool {
    node.kind() == "at_rule"
        && children(node)
            .first()
            .is_some_and(|part| sheet.text(*part) == "@font-face")
}

fn has_authority(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://") || url.starts_with("//")
}

/// Reads a public stylesheet. `location` is where the project links it.
pub(super) fn fetch_sheet(url: Url, location: m::Location) -> Result<CssSheet, String> {
    let resource = fetch_public(&url, MAX_CSS_BYTES, remote::RequestMode::NoCors)?;
    let src =
        String::from_utf8(resource.bytes).map_err(|_| "stylesheet is not UTF-8".to_owned())?;
    CssSheet::parse(url.to_string(), src, Some(location), Some(url))
}

impl<'a> FontCollector<'a> {
    pub(super) fn new(project: &'a Path, files: FontFiles<'a>) -> Self {
        Self {
            project,
            files,
            served: None,
            faces: Vec::new(),
            extra_files: Vec::new(),
            seen_sheets: BTreeSet::new(),
            bounded_sheets: 0,
        }
    }

    pub(super) fn first_visit(&mut self, id: &str) -> bool {
        self.seen_sheets.insert(id.to_owned())
    }

    /// The first visit of a sheet that counts against the sheet limit.
    pub(super) fn first_bounded_visit(&mut self, id: &str) -> bool {
        let first = self.first_visit(id);
        self.bounded_sheets += usize::from(first);
        first
    }

    pub(super) fn keep_file(&mut self, path: &str, src: &str) {
        self.extra_files.push(m::SourceFile {
            path: path.to_owned(),
            language: m::Language::Css,
            sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
            imports: vec![],
        });
    }

    pub(super) fn collect(
        &mut self,
        sheet: &CssSheet,
        depth: usize,
        evidence: Option<m::FontFaceScreenEvidence>,
    ) {
        let location = sheet.location(sheet.tree.root_node());
        if depth > 4 || self.bounded_sheets > MAX_REMOTE_SHEETS {
            let message = format!("{}: stylesheet import bound exceeded", sheet.id);
            self.files.report(&location, message);
            return;
        }
        let mut stack = vec![sheet.tree.root_node()];
        while let Some(node) = stack.pop() {
            if !is_font_face(sheet, node) {
                stack.extend(children(node));
            } else if let Some(face) = self.face(sheet, node, &evidence) {
                self.faces.push(face);
            }
        }
        // An imported sheet has another address.
        self.served = None;
        for import in import_urls(sheet) {
            let imported = if has_authority(&import) || sheet.base_url.is_some() {
                self.remote_import(sheet, &import, &location)
            } else {
                self.local_import(sheet, &import)
            };
            match imported {
                Ok(Some(imported)) => {
                    self.collect(&imported, depth + 1, imported_evidence(&evidence));
                }
                Ok(None) => {}
                Err(message) => self.files.report(&location, message),
            }
        }
    }

    fn face(
        &mut self,
        sheet: &CssSheet,
        rule: Ast<'_>,
        evidence: &Option<m::FontFaceScreenEvidence>,
    ) -> Option<m::FontFace> {
        let FaceDeclarations {
            family,
            src,
            descriptors,
        } = FaceDeclarations::read(sheet, rule);
        let family = family.filter(|family| !family.is_empty())?;
        let location = sheet.location(rule);
        let sources = self.face_sources(sheet, &family, &src?, &location);
        if sources.is_empty() {
            return None;
        }
        Some(m::FontFace {
            id: format!("{}#font-face-{}", sheet.id, rule.start_byte()),
            order: u32::try_from(self.faces.len()).ok(),
            settings: m::FontFaceSettings::from_descriptors(|name| descriptors.get(name).cloned()),
            family,
            style: descriptors.get("style").cloned(),
            weight: descriptors.get("weight").cloned(),
            stretch: descriptors.get("stretch").cloned(),
            display: descriptors.get("display").cloned(),
            unicode_range: descriptors.get("unicode-range").cloned(),
            stylesheet: Some(sheet.id.clone()),
            stylesheet_sha256: sheet.sha256.clone(),
            screen_evidence: evidence.clone(),
            sources,
            origin: m::Origin::Syntax,
            location,
        })
    }

    fn face_sources(
        &mut self,
        sheet: &CssSheet,
        family: &str,
        src: &str,
        location: &m::Location,
    ) -> Vec<m::FontSource> {
        let mut sources = Vec::new();
        let base = sheet.base_url.as_ref();
        for entry in dui_css::fonts::parse_font_src(src) {
            let Some(url) = entry.url else {
                if let Some(name) = entry.local {
                    sources.push(m::FontSource::Local { name });
                }
                continue;
            };
            let embedded = url.starts_with("data:");
            let served = self.served.as_ref();
            let font = served
                .filter(|_| !embedded)
                .and_then(|served| Some((served, served.font(&url)?)));
            let source = if let Some((served, font)) = font {
                let known = if served.is_text {
                    let places = served.places(&font, &self.files.project_root);
                    self.files.first_of(&places, entry.format.as_ref())
                } else {
                    self.files
                        .local(&sheet.id, &url, entry.format.clone(), location)
                };
                Some(known.unwrap_or_else(|| address_of(font, entry.format)))
                    .filter(|source| !sources.contains(source))
            } else if served.is_some_and(|served| served.is_text) {
                // Fonts of other servers have a reader of their own.
                None
            } else if has_authority(&url)
                || base.is_some() && (!embedded || Url::parse(&url).is_ok())
            {
                Some(self.files.remote(&url, base, entry.format, location))
            } else if embedded {
                let message = format!("{family}: embedded data font URLs are not extracted");
                self.files.report(location, message);
                None
            } else {
                self.files
                    .local(&sheet.id, &url, entry.format, location)
                    .filter(|source| !sources.contains(source))
            };
            if let Some(mut source) = source {
                source.set_tech(entry.tech);
                sources.push(source);
            }
        }
        sources
    }

    /// The imported public sheet, `None` when it is already read, or why it cannot be read.
    fn remote_import(
        &mut self,
        sheet: &CssSheet,
        import: &str,
        location: &m::Location,
    ) -> Result<Option<CssSheet>, String> {
        let url = public_https_url(import, sheet.base_url.as_ref())
            .map_err(|reason| format!("{import}: {reason}"))?;
        let key = url.to_string();
        if !self.first_bounded_visit(&key) {
            return Ok(None);
        }
        fetch_sheet(url, location.clone())
            .map(Some)
            .map_err(|reason| format!("{key}: {reason}"))
    }

    /// The imported project sheet, `None` when there is nothing to read in it, or why it
    /// cannot be read.
    fn local_import(&mut self, sheet: &CssSheet, import: &str) -> Result<Option<CssSheet>, String> {
        let unavailable = |path: &str| format!("{path}: imported stylesheet is unavailable");
        let path = match resolve_css_import(self.project, &sheet.id, import, &mut None) {
            CssImportResolution::Css(path) => path,
            CssImportResolution::UnresolvedBarePackage
            | CssImportResolution::NonCss(_)
            | CssImportResolution::Remote => return Ok(None),
            CssImportResolution::MissingLocal => {
                return normalize_local_path(&sheet.id, import)
                    .map_or(Ok(None), |path| Err(unavailable(&path)));
            }
        };
        if !self.first_bounded_visit(&path) {
            return Ok(None);
        }
        let full = self
            .project
            .join(&path)
            .canonicalize()
            .map_err(|_| unavailable(&path))?;
        if !full.starts_with(&self.files.project_root) || !full.is_file() {
            return Err(format!("{path}: imported stylesheet escapes the project"));
        }
        let src = fs::read_to_string(&full).map_err(|error| format!("{path}: {error}"))?;
        if src.len() as u64 > MAX_CSS_BYTES {
            return Err(format!("{path}: stylesheet exceeds the byte bound"));
        }
        if !unknown_at_rules(&path, &src).is_empty() {
            return Ok(None);
        }
        self.keep_file(&path, &src);
        CssSheet::parse(path.clone(), src, None, None)
            .map(Some)
            .map_err(|reason| format!("{path}: {reason}"))
    }

    pub(super) fn finish(self) -> FontIntake {
        let Self {
            mut faces,
            mut extra_files,
            ..
        } = self;
        faces.sort_by(|a, b| a.id.cmp(&b.id));
        faces.dedup_by(|a, b| a.id == b.id);
        extra_files.sort_by(|a, b| a.path.cmp(&b.path));
        extra_files.dedup_by(|a, b| a.path == b.path);
        FontIntake { faces, extra_files }
    }
}

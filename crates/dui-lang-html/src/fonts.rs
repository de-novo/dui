//! Static HTML font-resource resolution.
//!
//! CSS parsing stays in `dui-css`; this module owns only project-relative resource resolution,
//! bounded reads, diagnostics, and conversion into source-model font facts.

use super::{
    Dom, mask_except_range, normalize_relative, project_relative, safe_project_path, sha256,
};
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

const DIAGNOSTIC: &str = "unsupported-font-resource";
const MAX_DEPTH: usize = 8;
const MAX_SHEETS: usize = 32;
const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_FONT_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct FontIntake {
    pub(crate) faces: Vec<m::FontFace>,
    pub(crate) external_stylesheets: Vec<String>,
    pub(crate) diagnostics: Vec<m::Diagnostic>,
    pub(crate) files: BTreeMap<String, String>,
    pub(crate) imports: BTreeMap<String, Vec<String>>,
}

fn diagnostic(location: Option<m::Location>, message: String) -> m::Diagnostic {
    m::Diagnostic {
        code: DIAGNOSTIC.into(),
        message,
        location,
    }
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'') && bytes[bytes.len() - 1] == bytes[0] {
        trimmed[1..trimmed.len() - 1].replace('\\', "")
    } else {
        trimmed.replace('\\', "")
    }
}

fn remote_url(url: &str) -> bool {
    url.starts_with("//") || url.contains("://")
}

fn extension(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "woff2" => "woff2",
            "woff" => "woff",
            "ttf" => "ttf",
            "otf" => "otf",
            _ => return None,
        },
    )
}

fn owner_evidence(node: &super::DomNode) -> m::FontFaceScreenEvidence {
    let media = node.attrs.get("media").and_then(Value::as_str);
    let handler = node
        .attrs
        .keys()
        .any(|name| name.len() > 2 && name.starts_with("on"));
    m::static_font_sheet_screen_evidence(media, handler)
}

fn imported_evidence(
    parent: &Option<m::FontFaceScreenEvidence>,
) -> Option<m::FontFaceScreenEvidence> {
    let parent = parent.as_ref()?;
    match parent.status {
        m::FontFaceScreenApplicability::DoesNotApply | m::FontFaceScreenApplicability::Unknown => {
            Some(parent.clone())
        }
        m::FontFaceScreenApplicability::Applies => Some(m::FontFaceScreenEvidence {
            status: m::FontFaceScreenApplicability::Unknown,
            media: None,
            owner_has_event_handler: Some(false),
            reason: Some("the stylesheet import's media applicability is unproven".to_owned()),
        }),
    }
}

struct ScanContext<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    seen_sheets: BTreeSet<String>,
    imported_sheets: usize,
    total_font_bytes: u64,
}

impl ScanContext<'_> {
    fn scan_sheet(
        &mut self,
        intake: &mut FontIntake,
        site_path: &str,
        project_path: &str,
        src: String,
        bytes_hash: String,
        depth: usize,
        evidence: Option<m::FontFaceScreenEvidence>,
        counts_toward_import_bound: bool,
    ) {
        if depth > MAX_DEPTH {
            intake.diagnostics.push(diagnostic(
                None,
                format!("{project_path}: stylesheet nesting exceeds the bounded font scan"),
            ));
            return;
        }
        if !self.seen_sheets.insert(site_path.to_owned()) {
            return;
        }
        if counts_toward_import_bound {
            self.imported_sheets += 1;
            if self.imported_sheets > MAX_SHEETS {
                intake.diagnostics.push(diagnostic(
                    None,
                    format!("{project_path}: stylesheet nesting exceeds the bounded font scan"),
                ));
                return;
            }
        }
        self.scan_one_text(
            intake,
            site_path,
            project_path,
            src,
            bytes_hash,
            depth,
            evidence,
        );
    }

    fn scan_one_text(
        &mut self,
        intake: &mut FontIntake,
        base_site_path: &str,
        project_path: &str,
        src: String,
        bytes_hash: String,
        depth: usize,
        evidence: Option<m::FontFaceScreenEvidence>,
    ) {
        let file = match dui_css::StylesheetFile::parse(project_path.to_owned(), src) {
            Ok(file) => file,
            Err(error) => {
                intake.diagnostics.push(diagnostic(
                    None,
                    format!("{project_path}: stylesheet cannot be parsed for font facts: {error}"),
                ));
                return;
            }
        };
        intake
            .files
            .entry(project_path.to_owned())
            .or_insert(bytes_hash.clone());
        let scan = dui_css::fonts::scan_fonts(&file);
        for import in &scan.imports {
            if remote_url(&import.url) {
                if !intake.external_stylesheets.contains(&import.url) {
                    intake.external_stylesheets.push(import.url.clone());
                }
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!(
                        "{}: remote font stylesheet is evidence only; static HTML intake does not fetch it",
                        import.url
                    ),
                ));
                continue;
            }
            if import.url.starts_with("data:") {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!(
                        "{}: embedded stylesheet imports are not extracted",
                        import.url
                    ),
                ));
                continue;
            }
            let Some(import_site) = normalize_relative(base_site_path, &import.url) else {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{}: imported stylesheet escapes the HTML root", import.url),
                ));
                continue;
            };
            let import_project = project_relative(self.site_prefix, &import_site);
            intake
                .imports
                .entry(project_path.to_owned())
                .or_default()
                .push(import_project.clone());
            let Some(full) = safe_project_path(self.site_root, &import_site) else {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{import_project}: imported stylesheet is unavailable"),
                ));
                continue;
            };
            match fs::read(&full) {
                Ok(bytes) => match String::from_utf8(bytes.clone()) {
                    Ok(import_src) => self.scan_sheet(
                        intake,
                        &import_site,
                        &import_project,
                        import_src,
                        sha256(&bytes),
                        depth + 1,
                        imported_evidence(&evidence),
                        true,
                    ),
                    Err(_) => intake.diagnostics.push(diagnostic(
                        Some(import.location.clone()),
                        format!("{import_project}: imported stylesheet is not UTF-8"),
                    )),
                },
                Err(error) => intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{import_project}: {error}"),
                )),
            }
        }
        for face in scan.faces {
            self.face(
                intake,
                base_site_path,
                project_path,
                &bytes_hash,
                face,
                &evidence,
            );
        }
    }

    fn face(
        &mut self,
        intake: &mut FontIntake,
        base_site_path: &str,
        project_path: &str,
        bytes_hash: &str,
        face: dui_css::fonts::FontFaceRule,
        evidence: &Option<m::FontFaceScreenEvidence>,
    ) {
        let Some(family) = face.descriptors.get("font-family").map(|raw| unquote(raw)) else {
            intake.diagnostics.push(diagnostic(
                Some(face.location.clone()),
                format!("{project_path}: @font-face has no font-family"),
            ));
            return;
        };
        let mut sources = Vec::new();
        if let Some(src) = face.descriptors.get("src") {
            for (url, format) in dui_css::fonts::parse_font_src(src) {
                let Some(url) = url else {
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{family}: local() font names are not archive assets"),
                    ));
                    continue;
                };
                if remote_url(&url) {
                    sources.push(m::FontSource::External {
                        url: url.clone(),
                        format,
                        asset: None,
                        sha256: None,
                        bytes: None,
                        retrieved_url: None,
                        license: None,
                    });
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!(
                            "{url}: remote font URL is evidence only; static HTML intake does not fetch it"
                        ),
                    ));
                    continue;
                }
                if url.starts_with("data:") {
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{family}: embedded data font URLs are not extracted"),
                    ));
                    continue;
                }
                let Some(font_site) = normalize_relative(base_site_path, &url) else {
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{url}: font path escapes the HTML root or is not a file URL"),
                    ));
                    continue;
                };
                let font_project = project_relative(self.site_prefix, &font_site);
                let Some(ext) = extension(&font_project) else {
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{font_project}: font extension is not woff2, woff, ttf or otf"),
                    ));
                    continue;
                };
                let Some(full) = safe_project_path(self.site_root, &font_site) else {
                    intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{font_project}: font file is unavailable"),
                    ));
                    continue;
                };
                match fs::read(&full) {
                    Ok(bytes) => {
                        let digest = sha256(&bytes);
                        if bytes.is_empty()
                            || bytes.len() as u64 > MAX_FONT_BYTES
                            || !dui_css::fonts::font_magic_matches(ext, &bytes)
                        {
                            intake.diagnostics.push(diagnostic(
                                Some(face.location.clone()),
                                format!(
                                    "{font_project}: font bytes are empty, oversized or do not match their extension"
                                ),
                            ));
                            continue;
                        }
                        self.total_font_bytes += bytes.len() as u64;
                        if self.total_font_bytes > MAX_TOTAL_FONT_BYTES {
                            intake.diagnostics.push(diagnostic(
                                Some(face.location.clone()),
                                format!("{font_project}: project font assets exceed the bounded total size"),
                            ));
                            continue;
                        }
                        sources.push(m::FontSource::Asset {
                            path: font_project,
                            asset: format!("asset-{digest}.{ext}"),
                            sha256: digest,
                            bytes: bytes.len() as u64,
                            format,
                            license: None,
                        });
                    }
                    Err(error) => intake.diagnostics.push(diagnostic(
                        Some(face.location.clone()),
                        format!("{font_project}: {error}"),
                    )),
                }
            }
        }
        if sources.is_empty() {
            return;
        }
        sources.dedup();
        intake.faces.push(m::FontFace {
            id: format!("{project_path}#font-face-{}", face.start),
            family,
            style: face.descriptors.get("font-style").cloned(),
            weight: face.descriptors.get("font-weight").cloned(),
            stretch: face.descriptors.get("font-stretch").cloned(),
            display: face.descriptors.get("font-display").cloned(),
            unicode_range: face.descriptors.get("unicode-range").cloned(),
            stylesheet: Some(project_path.to_owned()),
            stylesheet_sha256: Some(bytes_hash.to_owned()),
            screen_evidence: evidence.clone(),
            sources,
            origin: m::Origin::Syntax,
            location: face.location,
        });
    }
}

/// Collect font facts from the entry document's local linked and inline stylesheets plus their
/// bounded local `@import` closure. Remote references stay evidence; nothing is fetched.
pub(crate) fn intake(site_root: &Path, site_prefix: &str, dom: &Dom) -> FontIntake {
    let mut out = FontIntake::default();
    let mut context = ScanContext {
        site_root,
        site_prefix,
        seen_sheets: BTreeSet::new(),
        imported_sheets: 0,
        total_font_bytes: 0,
    };
    for node in &dom.nodes {
        match node.tag.as_deref() {
            Some("link") => {
                let rel = node
                    .attrs
                    .get("rel")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !rel
                    .split_ascii_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("stylesheet"))
                {
                    continue;
                }
                let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                    continue;
                };
                if remote_url(href) {
                    if !out.external_stylesheets.contains(&href.to_owned()) {
                        out.external_stylesheets.push(href.to_owned());
                    }
                    continue;
                }
                let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                    continue;
                };
                let project_path = project_relative(site_prefix, &site_path);
                let Some(full) = safe_project_path(site_root, &site_path) else {
                    out.diagnostics.push(diagnostic(
                        Some(node.location.clone()),
                        format!("{project_path}: linked stylesheet is unavailable"),
                    ));
                    continue;
                };
                match fs::read(&full) {
                    Ok(bytes) => match String::from_utf8(bytes.clone()) {
                        Ok(src) => context.scan_sheet(
                            &mut out,
                            &site_path,
                            &project_path,
                            src,
                            sha256(&bytes),
                            0,
                            Some(owner_evidence(node)),
                            false,
                        ),
                        Err(_) => out.diagnostics.push(diagnostic(
                            Some(node.location.clone()),
                            format!("{project_path}: linked stylesheet is not UTF-8"),
                        )),
                    },
                    Err(error) => out.diagnostics.push(diagnostic(
                        Some(node.location.clone()),
                        format!("{project_path}: {error}"),
                    )),
                }
            }
            Some("style") => {
                let Some((start, end)) = node.raw_text_range else {
                    continue;
                };
                if end <= start {
                    continue;
                }
                let src = mask_except_range(&dom.src, start, end);
                context.scan_one_text(
                    &mut out,
                    &dom.site_path,
                    &dom.path,
                    src,
                    sha256(dom.src[start..end].as_bytes()),
                    0,
                    Some(owner_evidence(node)),
                );
            }
            _ => {}
        }
    }
    out.faces.sort_by(|a, b| a.id.cmp(&b.id));
    out.external_stylesheets.sort();
    out.external_stylesheets.dedup();
    for imports in out.imports.values_mut() {
        imports.sort();
        imports.dedup();
    }
    out
}

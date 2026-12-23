//! Stylesheet links of the generated HTML documents.

use super::source::{normalize_local_path, percent_decode_path};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// A document stylesheet link in first-seen document order. `key` is the absolute external
/// URL or the resolved project-relative local stylesheet path.
#[derive(Clone)]
pub(crate) struct OrderedStylesheetLink {
    pub key: String,
    pub external: bool,
    /// Zero-based position among the document's stylesheet owner nodes.
    pub position: u32,
}

#[derive(Clone)]
pub(crate) struct DocumentResources {
    pub external_stylesheets: Vec<String>,
    pub ordered_stylesheets: Vec<OrderedStylesheetLink>,
    pub stylesheet_links: BTreeMap<String, m::Location>,
    pub local_stylesheets: Vec<(String, m::Location)>,
    pub stylesheet_evidence: BTreeMap<String, m::FontFaceScreenEvidence>,
    pub failed_stylesheets: Vec<(String, m::Location, String)>,
    pub unreadable_stylesheets: Vec<(String, m::Location, String)>,
    pub html_file: Option<m::SourceFile>,
}

pub(crate) fn attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = &rest[..at];
        if before
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
        {
            rest = &rest[at + name.len()..];
            continue;
        }
        rest = &rest[at + name.len()..];
        let rest_trim = rest.trim_start();
        let Some(raw) = rest_trim.strip_prefix('=') else {
            continue;
        };
        let raw = raw.trim_start();
        for mark in ['"', '\''] {
            if let Some(quoted) = raw.strip_prefix(mark)
                && let Some(end) = quoted.find(mark)
            {
                return Some(&quoted[..end]);
            }
        }
        return raw.split_ascii_whitespace().next();
    }
    None
}

pub(super) fn imported_evidence(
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

pub(crate) fn line_column(src: &str, byte: usize) -> (u32, u32) {
    let before = &src[..byte.min(src.len())];
    let line = before.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
    let column = before.rsplit('\n').next().unwrap_or(before).chars().count() as u32 + 1;
    (line, column)
}

pub(crate) fn html_location(path: &str, src: &str, start: usize, end: usize) -> m::Location {
    let (line, column) = line_column(src, start);
    m::Location {
        file: path.into(),
        line,
        column,
        start: start as u32,
        end: end as u32,
    }
}

fn document_html(
    project: &Path,
    artifact: Option<&Path>,
    discovered: &[PathBuf],
) -> Vec<(String, PathBuf)> {
    // Keep the long-standing entry-document lane authoritative when it exists. Nested generated
    // documents are additional evidence only for build outputs that have no such entry document.
    let mut out = Vec::new();
    if artifact.is_some_and(|artifact| artifact.starts_with("dist/")) {
        let path = project.join("dist/index.html");
        if path.is_file() {
            out.push(("dist/index.html".into(), path));
        }
    }
    if out.is_empty() {
        let path = project.join("index.html");
        if path.is_file() {
            out.push(("index.html".into(), path));
        }
    }
    if !out.is_empty() {
        return out;
    }
    let mut seen = BTreeSet::new();
    for path in discovered {
        let full = project.join(path);
        if !full.is_file() {
            continue;
        }
        let text = path.to_string_lossy().replace('\\', "/");
        if seen.insert(text.clone()) {
            out.push((text, full));
        }
    }
    out
}

fn normalize_generated_document_path(
    project: &Path,
    output_root: Option<&Path>,
    html_path: &str,
    url: &str,
) -> Option<String> {
    if let Some(path) = normalize_local_path(html_path, url) {
        return Some(path);
    }
    let clean = percent_decode_path(url.split(['?', '#']).next()?)?;
    if clean.is_empty() || !clean.starts_with('/') {
        return None;
    }
    let stripped = clean.trim_start_matches('/');
    let mut candidates = vec![stripped.to_owned()];
    if let Some(root) = output_root {
        let root = root.to_string_lossy().replace('\\', "/");
        if !root.is_empty() {
            candidates.push(format!("{root}/{stripped}"));
            if let Some((_, mounted)) = stripped.split_once('/') {
                candidates.push(format!("{root}/{mounted}"));
            }
        }
    }
    for candidate in candidates {
        let as_root_url = format!("/{candidate}");
        if let Some(path) = normalize_local_path("index.html", &as_root_url)
            && project.join(&path).is_file()
        {
            return Some(path);
        }
    }
    None
}

fn merge_stylesheet_evidence(
    evidence_by_sheet: &mut BTreeMap<String, m::FontFaceScreenEvidence>,
    path: &str,
    evidence: &m::FontFaceScreenEvidence,
) {
    match evidence_by_sheet.get(path) {
        None => {
            evidence_by_sheet.insert(path.to_owned(), evidence.clone());
        }
        Some(existing) if existing == evidence => {}
        Some(_) => {
            evidence_by_sheet.insert(
                path.to_owned(),
                m::FontFaceScreenEvidence {
                    status: m::FontFaceScreenApplicability::Unknown,
                    media: None,
                    owner_has_event_handler: None,
                    reason: Some(
                        "generated documents link this stylesheet with conflicting screen applicability evidence"
                            .to_owned(),
                    ),
                },
            );
        }
    }
}

/// Read stylesheet links declared by generated project HTML without executing it. External URLs
/// keep exact byte provenance in the HTML file; relative links are font-tracing inputs only.
/// Every discovered generated document contributes evidence. Repeated equal links deduplicate;
/// conflicting owner facts become unknown rather than a guess.
pub(crate) fn document_resources(
    project: &Path,
    artifact: Option<&Path>,
    output_root: Option<&Path>,
    discovered_html: &[PathBuf],
) -> DocumentResources {
    let mut out = DocumentResources {
        external_stylesheets: vec![],
        ordered_stylesheets: vec![],
        stylesheet_links: BTreeMap::new(),
        local_stylesheets: vec![],
        stylesheet_evidence: BTreeMap::new(),
        failed_stylesheets: vec![],
        unreadable_stylesheets: vec![],
        html_file: None,
    };
    let has_entry_document = (artifact.is_some_and(|artifact| artifact.starts_with("dist/"))
        && project.join("dist/index.html").is_file())
        || project.join("index.html").is_file();
    let generated_html: BTreeSet<String> = if has_entry_document {
        BTreeSet::new()
    } else {
        discovered_html
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect()
    };
    for (html_path, full) in document_html(project, artifact, discovered_html) {
        let Ok(src) = fs::read_to_string(&full) else {
            continue;
        };
        let parsed_html = dui_core::html_parser::parse(&src);
        let document_mode = parsed_html.document_mode;
        let mut sheet_position = 0u32;
        if out.html_file.is_none() {
            out.html_file = Some(m::SourceFile {
                path: html_path.clone(),
                language: m::Language::Html,
                sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
                imports: vec![],
            });
        }
        for node in &parsed_html.nodes {
            let dui_core::html_parser::HtmlNodeKind::Element {
                tag,
                attrs,
                start_tag_start,
                start_tag_end,
                ..
            } = &node.kind
            else {
                continue;
            };
            let attr = |name: &str| {
                attrs
                    .iter()
                    .find(|attr| attr.qualified_name().eq_ignore_ascii_case(name))
                    .and_then(|attr| attr.value.as_deref())
            };
            let rel = attr("rel").unwrap_or_default();
            let stylesheet_link = tag == "link"
                && rel
                    .split_ascii_whitespace()
                    .any(|v| v.eq_ignore_ascii_case("stylesheet"));
            let owner_position = if stylesheet_link || tag == "style" {
                let position = sheet_position;
                sheet_position = sheet_position.saturating_add(1);
                Some(position)
            } else {
                None
            };
            if tag != "link" {
                continue;
            }
            let href = attr("href").unwrap_or_default();
            if !stylesheet_link || href.is_empty() {
                continue;
            }
            let position = owner_position.unwrap_or(0);
            let location = html_location(&html_path, &src, *start_tag_start, *start_tag_end);
            let evidence = m::static_font_sheet_screen_evidence(
                attr("media"),
                attrs
                    .iter()
                    .any(|attr| attr.qualified_name().starts_with("on")),
            );
            if href.starts_with("https://") || href.starts_with("http://") || href.starts_with("//")
            {
                let absolute = if let Some(rest) = href.strip_prefix("//") {
                    format!("https://{rest}")
                } else {
                    href.to_owned()
                };
                if !out.external_stylesheets.iter().any(|v| v == &absolute) {
                    out.external_stylesheets.push(absolute.clone());
                }
                if !out
                    .ordered_stylesheets
                    .iter()
                    .any(|link| link.key == absolute)
                {
                    out.ordered_stylesheets.push(OrderedStylesheetLink {
                        key: absolute.clone(),
                        external: true,
                        position,
                    });
                }
                merge_stylesheet_evidence(&mut out.stylesheet_evidence, &absolute, &evidence);
                out.stylesheet_links.entry(absolute).or_insert(location);
            } else if let Some(path) =
                normalize_generated_document_path(project, output_root, &html_path, href)
            {
                if !out.ordered_stylesheets.iter().any(|link| link.key == path) {
                    out.ordered_stylesheets.push(OrderedStylesheetLink {
                        key: path.clone(),
                        external: false,
                        position,
                    });
                }
                use dui_core::served_content::StylesheetResponseDecision;
                match dui_core::served_content::stylesheet_response_decision(
                    &path,
                    href,
                    Some(document_mode),
                ) {
                    StylesheetResponseDecision::Accepted { .. } => {
                        merge_stylesheet_evidence(&mut out.stylesheet_evidence, &path, &evidence);
                        // Generated build artifacts prove which sheet the document applies, but they
                        // are not independent source owners. Compiler output is matched back to its
                        // source font rule by exact rule/asset evidence instead of duplicating the face.
                        if !generated_html.contains(&html_path)
                            && !out
                                .local_stylesheets
                                .iter()
                                .any(|(known, _)| known == &path)
                        {
                            out.local_stylesheets.push((path, location));
                        }
                    }
                    StylesheetResponseDecision::Refused { reason, .. } => {
                        if !out
                            .failed_stylesheets
                            .iter()
                            .any(|(known, _, known_reason)| {
                                known == href && known_reason == &reason
                            })
                        {
                            out.failed_stylesheets
                                .push((href.to_owned(), location, reason));
                        }
                    }
                    StylesheetResponseDecision::Unknown { reason, .. } => {
                        if !out
                            .unreadable_stylesheets
                            .iter()
                            .any(|(known, _, known_reason)| {
                                known == href && known_reason == &reason
                            })
                        {
                            out.unreadable_stylesheets
                                .push((href.to_owned(), location, reason));
                        }
                    }
                }
            }
        }
    }
    out
}

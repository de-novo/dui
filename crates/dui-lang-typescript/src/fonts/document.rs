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

#[derive(Clone, Default)]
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

/// One stylesheet `<link>` of a document.
struct StylesheetLink<'a> {
    href: &'a str,
    /// Its place among the `<link>` and `<style>` sheets of the document.
    position: u32,
    location: m::Location,
    evidence: m::FontFaceScreenEvidence,
}

fn stylesheet_links<'a>(
    html_path: &str,
    src: &str,
    nodes: &'a [dui_core::html_parser::HtmlNode],
) -> Vec<StylesheetLink<'a>> {
    let mut links = Vec::new();
    let mut position = 0u32;
    for node in nodes {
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
        let is_stylesheet_link = tag == "link"
            && attr("rel")
                .unwrap_or_default()
                .split_ascii_whitespace()
                .any(|value| value.eq_ignore_ascii_case("stylesheet"));
        if !is_stylesheet_link && tag != "style" {
            continue;
        }
        if is_stylesheet_link && let Some(href) = attr("href").filter(|href| !href.is_empty()) {
            links.push(StylesheetLink {
                href,
                position,
                location: html_location(html_path, src, *start_tag_start, *start_tag_end),
                evidence: m::static_font_sheet_screen_evidence(
                    attr("media"),
                    attrs
                        .iter()
                        .any(|attr| attr.qualified_name().starts_with("on")),
                ),
            });
        }
        position = position.saturating_add(1);
    }
    links
}

/// The absolute form of a link to another origin.
fn external_address(href: &str) -> Option<String> {
    if let Some(rest) = href.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    (href.starts_with("https://") || href.starts_with("http://")).then(|| href.to_owned())
}

fn push_refusal(
    refusals: &mut Vec<(String, m::Location, String)>,
    link: StylesheetLink<'_>,
    reason: String,
) {
    let known = refusals
        .iter()
        .any(|(href, _, known)| href == link.href && *known == reason);
    if !known {
        refusals.push((link.href.to_owned(), link.location, reason));
    }
}

impl DocumentResources {
    fn keep_order(&mut self, key: &str, external: bool, position: u32) {
        if !self.ordered_stylesheets.iter().any(|link| link.key == key) {
            self.ordered_stylesheets.push(OrderedStylesheetLink {
                key: key.to_owned(),
                external,
                position,
            });
        }
    }

    fn add_external(&mut self, address: String, link: StylesheetLink<'_>) {
        if !self.external_stylesheets.contains(&address) {
            self.external_stylesheets.push(address.clone());
        }
        self.keep_order(&address, true, link.position);
        merge_stylesheet_evidence(&mut self.stylesheet_evidence, &address, &link.evidence);
        self.stylesheet_links
            .entry(address)
            .or_insert(link.location);
    }

    /// Generated build artifacts prove which sheet the document applies, but they are not
    /// independent source owners. Compiler output is matched back to its source font rule by
    /// exact rule/asset evidence instead of duplicating the face.
    fn add_local(
        &mut self,
        path: String,
        link: StylesheetLink<'_>,
        document_mode: dui_core::html_parser::HtmlDocumentMode,
        generated: bool,
    ) {
        use dui_core::served_content::{StylesheetResponseDecision, stylesheet_response_decision};
        self.keep_order(&path, false, link.position);
        match stylesheet_response_decision(&path, link.href, Some(document_mode)) {
            StylesheetResponseDecision::Accepted { .. } => {
                merge_stylesheet_evidence(&mut self.stylesheet_evidence, &path, &link.evidence);
                if !generated
                    && !self
                        .local_stylesheets
                        .iter()
                        .any(|(known, _)| *known == path)
                {
                    self.local_stylesheets.push((path, link.location));
                }
            }
            StylesheetResponseDecision::Refused { reason, .. } => {
                push_refusal(&mut self.failed_stylesheets, link, reason);
            }
            StylesheetResponseDecision::Unknown { reason, .. } => {
                push_refusal(&mut self.unreadable_stylesheets, link, reason);
            }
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
        out.html_file.get_or_insert_with(|| m::SourceFile {
            path: html_path.clone(),
            language: m::Language::Html,
            sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
            imports: vec![],
        });
        let parsed = dui_core::html_parser::parse(&src);
        let generated = generated_html.contains(&html_path);
        for link in stylesheet_links(&html_path, &src, &parsed.nodes) {
            if let Some(address) = external_address(link.href) {
                out.add_external(address, link);
            } else if let Some(path) =
                normalize_generated_document_path(project, output_root, &html_path, link.href)
            {
                out.add_local(path, link, parsed.document_mode, generated);
            }
        }
    }
    out
}

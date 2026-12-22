//! Which stylesheets of a document were read, with their imports, and which were not.

use super::{
    dom::{Dom, DomNode},
    external_styles::{RemoteCssState, external_stylesheet_url},
    paths::{normalize_relative, project_relative, safe_project_path},
};
use dui_core::{
    html_parser,
    served_content::{StylesheetResponseDecision, stylesheet_response_decision},
    source_model as m,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(super) fn document_files(dom: &Dom) -> Vec<String> {
    let mut out = Vec::new();
    for node in &dom.nodes {
        if node.tag.as_deref() != Some("link") {
            continue;
        }
        let rel = node
            .attrs
            .get("rel")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if rel
            .split_ascii_whitespace()
            .any(|part| part == "stylesheet")
            && let Some(href) = node.attrs.get("href").and_then(Value::as_str)
            && let Some(path) = normalize_relative(&dom.site_path, href)
            && !out.contains(&path)
        {
            out.push(path);
        }
    }
    out
}

fn push_readable_stylesheet(
    readable: &mut Vec<m::ReadableStylesheet>,
    sheet: m::ReadableStylesheet,
) {
    if !readable
        .iter()
        .any(|existing| match (&existing.file, &sheet.file) {
            (Some(left), Some(right)) => {
                left == right
                    && existing.source_start == sheet.source_start
                    && existing.source_end == sheet.source_end
            }
            _ => existing.href == sheet.href && existing.cascade_file == sheet.cascade_file,
        })
    {
        readable.push(sheet);
    }
}

struct StylesheetImportEvidence<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    seen: &'a mut BTreeSet<String>,
    observed: &'a mut BTreeSet<m::StyleEvidenceKind>,
    unreadable: &'a mut Vec<m::UnreadableStylesheet>,
    readable: &'a mut Vec<m::ReadableStylesheet>,
}

impl StylesheetImportEvidence<'_> {
    fn scan(
        &mut self,
        base_site_path: &str,
        project_path: &str,
        sheet: m::ReadableStylesheet,
        src: &str,
        depth: usize,
    ) {
        if depth > 8 || self.seen.len() >= 32 {
            self.unreadable.push(m::UnreadableStylesheet {
                href: project_path.to_owned(),
                reason: "stylesheet import closure exceeds the bounded scan".into(),
            });
            return;
        }
        if !self.seen.insert(project_path.to_owned()) {
            return;
        }
        let file = match dui_css::StylesheetFile::parse(project_path.to_owned(), src.to_owned()) {
            Ok(file) => file,
            Err(_) => {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: project_path.to_owned(),
                    reason: "stylesheet rules could not be extracted".into(),
                });
                return;
            }
        };
        push_readable_stylesheet(self.readable, sheet);
        for import in dui_css::fonts::scan_fonts(&file).imports {
            self.observed.insert(m::StyleEvidenceKind::StylesheetImport);
            let url = import.url;
            if url.starts_with("//") || url.contains("://") {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "external stylesheet rules are unavailable without fetching".into(),
                });
                continue;
            }
            if url.starts_with("data:") {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "embedded stylesheet rules are not extracted".into(),
                });
                continue;
            }
            let Some(import_site) = normalize_relative(base_site_path, &url) else {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet reference escapes the served document root".into(),
                });
                continue;
            };
            let import_project = project_relative(self.site_prefix, &import_site);
            let Some(full) = safe_project_path(self.site_root, &import_site) else {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet is unavailable inside the served document root".into(),
                });
                continue;
            };
            match fs::read(full) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(import_src) => self.scan(
                        &import_site,
                        &import_project,
                        m::ReadableStylesheet {
                            href: Some(url.clone()),
                            file: Some(import_project.clone()),
                            cascade_file: None,
                            source_start: None,
                            source_end: None,
                        },
                        &import_src,
                        depth + 1,
                    ),
                    Err(_) => self.unreadable.push(m::UnreadableStylesheet {
                        href: url,
                        reason: "stylesheet is not UTF-8".into(),
                    }),
                },
                Err(_) => self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet could not be read".into(),
                }),
            }
        }
    }
}

/// The stylesheets of one document, as they are found.
struct DocumentEvidence<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    dom: &'a Dom,
    remotes: &'a BTreeMap<String, RemoteCssState>,
    diagnostics: &'a mut Vec<m::Diagnostic>,
    seen_imports: BTreeSet<String>,
    observed: BTreeSet<m::StyleEvidenceKind>,
    unreadable: Vec<m::UnreadableStylesheet>,
    readable: Vec<m::ReadableStylesheet>,
}

impl DocumentEvidence<'_> {
    fn unreadable(&mut self, href: &str, reason: impl Into<String>) {
        self.unreadable.push(m::UnreadableStylesheet {
            href: href.to_owned(),
            reason: reason.into(),
        });
    }

    fn load_failed(&mut self, href: &str, reason: &str) {
        let message = format!("{href}: {reason}");
        if !self.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed" && diagnostic.message == message
        }) {
            self.diagnostics.push(m::Diagnostic {
                code: "stylesheet-load-failed".into(),
                message,
                location: None,
            });
        }
    }

    /// Reads a sheet at `site_path` with what it imports.
    fn scan(&mut self, site_path: &str, sheet: Sheet<'_>, src: &str) {
        let Sheet {
            href,
            project_path,
            range,
        } = sheet;
        StylesheetImportEvidence {
            site_root: self.site_root,
            site_prefix: self.site_prefix,
            seen: &mut self.seen_imports,
            observed: &mut self.observed,
            unreadable: &mut self.unreadable,
            readable: &mut self.readable,
        }
        .scan(
            site_path,
            project_path,
            m::ReadableStylesheet {
                href: href.map(str::to_owned),
                file: Some(project_path.to_owned()),
                cascade_file: Some(project_path.to_owned()),
                source_start: range.and_then(|(start, _)| u32::try_from(start).ok()),
                source_end: range.and_then(|(_, end)| u32::try_from(end).ok()),
            },
            src,
            0,
        );
    }

    /// A sheet outside the site, whose rules are known only when it was fetched.
    fn remote_link(&mut self, href: &str) {
        let remotes = self.remotes;
        let Some(remote) = external_stylesheet_url(href).and_then(|url| remotes.get(&url)) else {
            self.unreadable(
                href,
                "external stylesheet rules are unavailable without fetching",
            );
            return;
        };
        if remote.readable
            && let Some(path) = &remote.cascade_path
        {
            push_readable_stylesheet(
                &mut self.readable,
                m::ReadableStylesheet {
                    href: Some(href.to_owned()),
                    file: Some(path.clone()),
                    cascade_file: Some(path.clone()),
                    source_start: None,
                    source_end: None,
                },
            );
        }
        if let Some(reason) = &remote.unknown_reason {
            self.unreadable(href, reason.clone());
        }
        if let Some(reason) = &remote.failed_reason {
            self.load_failed(href, reason);
        }
    }

    fn link(&mut self, href: &str) {
        let Some(site_path) = normalize_relative(&self.dom.site_path, href) else {
            self.remote_link(href);
            return;
        };
        match stylesheet_response_decision(&site_path, href, Some(self.dom.document_mode)) {
            StylesheetResponseDecision::Accepted { .. } => {}
            StylesheetResponseDecision::Refused { reason, .. } => {
                self.load_failed(href, &reason);
                return;
            }
            StylesheetResponseDecision::Unknown { reason, .. } => {
                self.unreadable(href, reason);
                return;
            }
        }
        let Some(full) = safe_project_path(self.site_root, &site_path) else {
            self.unreadable(
                href,
                "stylesheet is unavailable inside the served document root",
            );
            return;
        };
        let Ok(src) = fs::read_to_string(full) else {
            self.unreadable(href, "stylesheet could not be read as UTF-8");
            return;
        };
        let sheet = Sheet {
            href: Some(href),
            project_path: &project_relative(self.site_prefix, &site_path),
            range: None,
        };
        self.scan(&site_path, sheet, &src);
    }

    fn node(&mut self, node: &DomNode) {
        let dom = self.dom;
        if node.attrs.contains_key("class") {
            self.observed.insert(m::StyleEvidenceKind::ClassAttribute);
        }
        if node.attrs.contains_key("style") {
            self.observed.insert(m::StyleEvidenceKind::StyleAttribute);
        }
        let attribute = |name| node.attrs.get(name).and_then(Value::as_str);
        match node.tag.as_deref() {
            Some("link") => {
                if !attribute("rel")
                    .unwrap_or_default()
                    .split_ascii_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("stylesheet"))
                {
                    return;
                }
                self.observed.insert(m::StyleEvidenceKind::StylesheetLink);
                if let Some(href) = attribute("href") {
                    self.link(href);
                }
            }
            Some("style") => {
                self.observed.insert(m::StyleEvidenceKind::StyleElement);
                if let Some((start, end)) = node.raw_text_range
                    && end > start
                    && let Some(src) = dom.src.get(start..end)
                {
                    let sheet = Sheet {
                        href: None,
                        project_path: &dom.path,
                        range: Some((start, end)),
                    };
                    self.scan(&dom.site_path, sheet, src);
                }
            }
            _ => {}
        }
    }
}

/// Where a sheet is written: a linked file, or a range of a document.
struct Sheet<'a> {
    href: Option<&'a str>,
    project_path: &'a str,
    range: Option<(usize, usize)>,
}

pub(super) fn document_style_evidence(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    script_has_unproven_effects: bool,
    screen_ids: &[String],
    diagnostics: &mut Vec<m::Diagnostic>,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Vec<m::ScreenStyleEvidence> {
    let mut evidence = DocumentEvidence {
        site_root,
        site_prefix,
        dom,
        remotes,
        diagnostics,
        seen_imports: BTreeSet::new(),
        observed: BTreeSet::new(),
        unreadable: Vec::new(),
        readable: Vec::new(),
    };
    if dom.recovery == html_parser::HtmlRecovery::Incomplete {
        evidence
            .observed
            .insert(m::StyleEvidenceKind::IncompleteDocument);
    }
    if script_has_unproven_effects {
        evidence
            .observed
            .insert(m::StyleEvidenceKind::UnprovenScript);
    }
    for node in &dom.nodes {
        evidence.node(node);
    }
    if evidence.observed.is_empty() && evidence.unreadable.is_empty() {
        return Vec::new();
    }
    let observed: Vec<_> = evidence.observed.into_iter().collect();
    screen_ids
        .iter()
        .map(|screen| m::ScreenStyleEvidence {
            screen: screen.clone(),
            observed: observed.clone(),
            unreadable_stylesheets: evidence.unreadable.clone(),
            readable_stylesheets: evidence.readable.clone(),
        })
        .collect()
}

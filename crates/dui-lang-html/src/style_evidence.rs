//! Which stylesheets of a document were read, with their imports, and which were not.

use super::{
    dom::Dom,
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

pub(super) fn document_style_evidence(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    script_has_unproven_effects: bool,
    screen_ids: &[String],
    diagnostics: &mut Vec<m::Diagnostic>,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Vec<m::ScreenStyleEvidence> {
    let mut observed = BTreeSet::new();
    let mut unreadable = Vec::new();
    let mut readable = Vec::new();
    let mut seen_imports = BTreeSet::new();
    if dom.recovery == html_parser::HtmlRecovery::Incomplete {
        observed.insert(m::StyleEvidenceKind::IncompleteDocument);
    }
    if script_has_unproven_effects {
        observed.insert(m::StyleEvidenceKind::UnprovenScript);
    }
    for node in &dom.nodes {
        if node.attrs.contains_key("class") {
            observed.insert(m::StyleEvidenceKind::ClassAttribute);
        }
        if node.attrs.contains_key("style") {
            observed.insert(m::StyleEvidenceKind::StyleAttribute);
        }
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
                observed.insert(m::StyleEvidenceKind::StylesheetLink);
                let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                    continue;
                };
                let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                    if let Some(url) = external_stylesheet_url(href)
                        && let Some(remote) = remotes.get(&url)
                    {
                        if remote.readable
                            && let Some(path) = &remote.cascade_path
                        {
                            push_readable_stylesheet(
                                &mut readable,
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
                            unreadable.push(m::UnreadableStylesheet {
                                href: href.to_owned(),
                                reason: reason.clone(),
                            });
                        }
                        if let Some(reason) = &remote.failed_reason {
                            let message = format!("{href}: {reason}");
                            if !diagnostics.iter().any(|diagnostic| {
                                diagnostic.code == "stylesheet-load-failed"
                                    && diagnostic.message == message
                            }) {
                                diagnostics.push(m::Diagnostic {
                                    code: "stylesheet-load-failed".into(),
                                    message,
                                    location: None,
                                });
                            }
                        }
                    } else {
                        unreadable.push(m::UnreadableStylesheet {
                            href: href.to_owned(),
                            reason: "external stylesheet rules are unavailable without fetching"
                                .into(),
                        });
                    }
                    continue;
                };
                let project_path = project_relative(site_prefix, &site_path);
                let decision =
                    stylesheet_response_decision(&site_path, href, Some(dom.document_mode));
                match &decision {
                    StylesheetResponseDecision::Accepted { .. } => {}
                    StylesheetResponseDecision::Refused { reason, .. } => {
                        let message = format!("{href}: {reason}");
                        if !diagnostics.iter().any(|diagnostic| {
                            diagnostic.code == "stylesheet-load-failed"
                                && diagnostic.message == message
                        }) {
                            diagnostics.push(m::Diagnostic {
                                code: "stylesheet-load-failed".into(),
                                message,
                                location: None,
                            });
                        }
                        continue;
                    }
                    StylesheetResponseDecision::Unknown { reason, .. } => {
                        unreadable.push(m::UnreadableStylesheet {
                            href: href.to_owned(),
                            reason: reason.clone(),
                        });
                        continue;
                    }
                }
                let Some(full) = safe_project_path(site_root, &site_path) else {
                    unreadable.push(m::UnreadableStylesheet {
                        href: href.to_owned(),
                        reason: "stylesheet is unavailable inside the served document root".into(),
                    });
                    continue;
                };
                match fs::read_to_string(full) {
                    Ok(src) => StylesheetImportEvidence {
                        site_root,
                        site_prefix,
                        seen: &mut seen_imports,
                        observed: &mut observed,
                        unreadable: &mut unreadable,
                        readable: &mut readable,
                    }
                    .scan(
                        &site_path,
                        &project_path,
                        m::ReadableStylesheet {
                            href: Some(href.to_owned()),
                            file: Some(project_path.clone()),
                            cascade_file: Some(project_path.clone()),
                            source_start: None,
                            source_end: None,
                        },
                        &src,
                        0,
                    ),
                    Err(_) => unreadable.push(m::UnreadableStylesheet {
                        href: href.to_owned(),
                        reason: "stylesheet could not be read as UTF-8".into(),
                    }),
                }
            }
            Some("style") => {
                observed.insert(m::StyleEvidenceKind::StyleElement);
                if let Some((start, end)) = node.raw_text_range
                    && end > start
                    && let Some(src) = dom.src.get(start..end)
                {
                    let project_path = dom.path.clone();
                    StylesheetImportEvidence {
                        site_root,
                        site_prefix,
                        seen: &mut seen_imports,
                        observed: &mut observed,
                        unreadable: &mut unreadable,
                        readable: &mut readable,
                    }
                    .scan(
                        &dom.site_path,
                        &project_path,
                        m::ReadableStylesheet {
                            href: None,
                            file: Some(project_path.clone()),
                            cascade_file: Some(project_path.clone()),
                            source_start: u32::try_from(start).ok(),
                            source_end: u32::try_from(end).ok(),
                        },
                        src,
                        0,
                    );
                }
            }
            _ => {}
        }
    }
    if observed.is_empty() && unreadable.is_empty() {
        return Vec::new();
    }
    let observed: Vec<_> = observed.into_iter().collect();
    screen_ids
        .iter()
        .map(|screen| m::ScreenStyleEvidence {
            screen: screen.clone(),
            observed: observed.clone(),
            unreadable_stylesheets: unreadable.clone(),
            readable_stylesheets: readable.clone(),
        })
        .collect()
}

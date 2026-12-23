//! Font faces of a stylesheet and of everything it imports.

use super::document::imported_evidence;
use super::sheet::{CssSheet, MAX_CSS_BYTES, import_urls, unquote_css};
use super::source::{
    LocalFontBudget, fetch_public, font_diagnostic, local_font_source, normalize_local_path,
    remote_font_source,
};
use super::url::{Url, public_https_url};
use crate::syntax::children;
use dui_built_css::remote;
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const MAX_REMOTE_SHEETS: usize = 16;

#[allow(clippy::too_many_arguments)]
pub(super) fn intake_sheet(
    project: &Path,
    project_root: &Path,
    sheet: &CssSheet,
    depth: usize,
    evidence: Option<m::FontFaceScreenEvidence>,
    diagnostics: &mut Vec<m::Diagnostic>,
    faces: &mut Vec<m::FontFace>,
    extra_files: &mut Vec<m::SourceFile>,
    seen_sheets: &mut BTreeSet<String>,
    font_cache: &mut BTreeMap<String, Option<m::FontSource>>,
    total_bytes: &mut u64,
    bounded_sheets: &mut usize,
) {
    if depth > 4 || *bounded_sheets > MAX_REMOTE_SHEETS {
        font_diagnostic(
            diagnostics,
            &sheet.location(sheet.tree.root_node()),
            format!("{}: stylesheet import bound exceeded", sheet.id),
        );
        return;
    }
    let mut stack = vec![sheet.tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "at_rule"
            && children(node)
                .first()
                .is_some_and(|part| sheet.text(*part) == "@font-face")
        {
            let parts = children(node);
            let location = sheet.location(node);
            let mut family = None;
            let mut src = None;
            let mut descriptors: BTreeMap<String, String> = BTreeMap::new();
            for declaration in parts
                .iter()
                .flat_map(|part| children(*part))
                .filter(|part| part.kind() == "declaration")
            {
                let text = sheet.text(declaration);
                let Some((name, value)) = text.split_once(':') else {
                    continue;
                };
                let value = value.trim().trim_end_matches(';').trim();
                match name.trim() {
                    "font-family" => family = Some(unquote_css(value)),
                    "src" => src = Some(value.to_owned()),
                    "font-style" | "font-weight" | "font-stretch" | "font-display" => {
                        descriptors.insert(
                            name.trim().replace("font-", ""),
                            value.split_whitespace().collect::<Vec<_>>().join(" "),
                        );
                    }
                    "unicode-range"
                    | "size-adjust"
                    | "ascent-override"
                    | "descent-override"
                    | "line-gap-override"
                    | "font-feature-settings"
                    | "font-variation-settings" => {
                        descriptors.insert(
                            name.trim().to_owned(),
                            value.split_whitespace().collect::<Vec<_>>().join(" "),
                        );
                    }
                    _ => {}
                }
            }
            let (Some(family), Some(src)) = (family.filter(|v| !v.is_empty()), src) else {
                continue;
            };
            let mut sources = Vec::new();
            for entry in dui_css::fonts::parse_font_src(&src) {
                let (format, tech) = (entry.format, entry.tech);
                let Some(url) = entry.url else {
                    if let Some(name) = entry.local {
                        sources.push(m::FontSource::Local { name });
                    }
                    continue;
                };
                let count = sources.len();
                if url.starts_with("https://")
                    || url.starts_with("http://")
                    || url.starts_with("//")
                    || sheet.base_url.is_some() && Url::parse(&url).is_ok()
                {
                    sources.push(remote_font_source(
                        &url,
                        sheet.base_url.as_ref(),
                        format,
                        &location,
                        diagnostics,
                        font_cache,
                        total_bytes,
                    ));
                } else if url.starts_with("data:") {
                    font_diagnostic(
                        diagnostics,
                        &location,
                        format!("{family}: embedded data font URLs are not extracted"),
                    );
                } else if sheet.base_url.is_some() {
                    sources.push(remote_font_source(
                        &url,
                        sheet.base_url.as_ref(),
                        format,
                        &location,
                        diagnostics,
                        font_cache,
                        total_bytes,
                    ));
                } else if let Some(source) = local_font_source(
                    project,
                    project_root,
                    &sheet.id,
                    &url,
                    format,
                    &location,
                    LocalFontBudget {
                        diagnostics,
                        cache: font_cache,
                        total_bytes,
                    },
                ) && !sources.contains(&source)
                {
                    sources.push(source);
                }
                if let Some(source) = sources.get_mut(count..).and_then(<[_]>::first_mut) {
                    source.set_tech(tech);
                }
            }
            if sources.is_empty() {
                continue;
            }
            faces.push(m::FontFace {
                id: format!("{}#font-face-{}", sheet.id, node.start_byte()),
                order: u32::try_from(faces.len()).ok(),
                settings: m::FontFaceSettings::from_descriptors(|name| {
                    descriptors.get(name).cloned()
                }),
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
            });
            continue;
        }
        stack.extend(children(node));
    }

    for import in import_urls(sheet) {
        if import.starts_with("https://")
            || import.starts_with("http://")
            || import.starts_with("//")
            || sheet.base_url.is_some()
        {
            let url = match public_https_url(&import, sheet.base_url.as_ref()) {
                Ok(url) => url,
                Err(reason) => {
                    font_diagnostic(
                        diagnostics,
                        &sheet.location(sheet.tree.root_node()),
                        format!("{import}: {reason}"),
                    );
                    continue;
                }
            };
            let key = url.to_string();
            if !seen_sheets.insert(key.clone()) {
                continue;
            }
            *bounded_sheets += 1;
            match fetch_public(&url, MAX_CSS_BYTES, remote::RequestMode::NoCors) {
                Ok(resource) => match String::from_utf8(resource.bytes) {
                    Ok(src) => match CssSheet::parse(
                        key.clone(),
                        src,
                        Some(sheet.location(sheet.tree.root_node())),
                        Some(url),
                    ) {
                        Ok(imported) => intake_sheet(
                            project,
                            project_root,
                            &imported,
                            depth + 1,
                            imported_evidence(&evidence),
                            diagnostics,
                            faces,
                            extra_files,
                            seen_sheets,
                            font_cache,
                            total_bytes,
                            bounded_sheets,
                        ),
                        Err(reason) => font_diagnostic(
                            diagnostics,
                            &sheet.location(sheet.tree.root_node()),
                            format!("{key}: {reason}"),
                        ),
                    },
                    Err(_) => font_diagnostic(
                        diagnostics,
                        &sheet.location(sheet.tree.root_node()),
                        format!("{key}: stylesheet is not UTF-8"),
                    ),
                },
                Err(reason) => font_diagnostic(
                    diagnostics,
                    &sheet.location(sheet.tree.root_node()),
                    format!("{key}: {reason}"),
                ),
            }
        } else if sheet.base_url.is_none() {
            let mut declared_workspace = None;
            let resolved_path = match crate::css_source::resolve_css_import(
                project,
                &sheet.id,
                &import,
                &mut declared_workspace,
            ) {
                crate::css_source::CssImportResolution::Css(path) => Some(path),
                crate::css_source::CssImportResolution::UnresolvedBarePackage
                | crate::css_source::CssImportResolution::NonCss(_)
                | crate::css_source::CssImportResolution::Remote => continue,
                crate::css_source::CssImportResolution::MissingLocal => {
                    if let Some(path) = normalize_local_path(&sheet.id, &import) {
                        font_diagnostic(
                            diagnostics,
                            &sheet.location(sheet.tree.root_node()),
                            format!("{path}: imported stylesheet is unavailable"),
                        );
                    }
                    continue;
                }
            };
            let Some(path) = resolved_path else {
                continue;
            };
            if !seen_sheets.insert(path.clone()) {
                continue;
            }
            *bounded_sheets += 1;
            let full = project.join(&path);
            let Ok(full) = full.canonicalize() else {
                font_diagnostic(
                    diagnostics,
                    &sheet.location(sheet.tree.root_node()),
                    format!("{path}: imported stylesheet is unavailable"),
                );
                continue;
            };
            if !full.starts_with(project_root) || !full.is_file() {
                font_diagnostic(
                    diagnostics,
                    &sheet.location(sheet.tree.root_node()),
                    format!("{path}: imported stylesheet escapes the project"),
                );
                continue;
            }
            match fs::read_to_string(&full) {
                Ok(src) if src.len() as u64 <= MAX_CSS_BYTES => {
                    if !crate::css_source::unknown_at_rules(&path, &src).is_empty() {
                        continue;
                    }
                    extra_files.push(m::SourceFile {
                        path: path.clone(),
                        language: m::Language::Css,
                        sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
                        imports: vec![],
                    });
                    match CssSheet::parse(path.clone(), src, None, None) {
                        Ok(imported) => intake_sheet(
                            project,
                            project_root,
                            &imported,
                            depth + 1,
                            imported_evidence(&evidence),
                            diagnostics,
                            faces,
                            extra_files,
                            seen_sheets,
                            font_cache,
                            total_bytes,
                            bounded_sheets,
                        ),
                        Err(reason) => font_diagnostic(
                            diagnostics,
                            &sheet.location(sheet.tree.root_node()),
                            format!("{path}: {reason}"),
                        ),
                    }
                }
                Ok(_) => font_diagnostic(
                    diagnostics,
                    &sheet.location(sheet.tree.root_node()),
                    format!("{path}: stylesheet exceeds the byte bound"),
                ),
                Err(e) => font_diagnostic(
                    diagnostics,
                    &sheet.location(sheet.tree.root_node()),
                    format!("{path}: {e}"),
                ),
            }
        }
    }
}

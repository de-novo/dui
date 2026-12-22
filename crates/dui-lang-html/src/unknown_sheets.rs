//! Stylesheets of a document that could not be read, at their place in the cascade.

use super::{
    dom::Dom,
    external_styles::{RemoteCssState, external_stylesheet_url},
    paths::{normalize_relative, safe_project_path},
};
use dui_core::{
    served_content::{StylesheetResponseDecision, stylesheet_response_decision},
    source_model as m,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn push_unknown_sheet(
    sheets: &mut Vec<m::BuiltCssUnknownSheet>,
    seen: &mut BTreeSet<(String, String)>,
    position: u32,
    href: Option<String>,
    reason: String,
) {
    let key = (href.clone().unwrap_or_default(), reason.clone());
    if !seen.insert(key) {
        return;
    }
    sheets.push(m::BuiltCssUnknownSheet {
        position,
        href,
        reason,
        when: Vec::new(),
    });
}

/// Static document sheets whose rules extraction cannot prove. Positions count style
/// owners in extraction order, including refused sheets, matching the document-order
/// evidence available to the shared cascade. The media bound is deliberately empty for
/// linked sheets: as in the runtime model, a pending or failed network load cannot prove
/// that the settled media attribute bounds the unknown rules.
pub(super) fn scan_static_unknown_sheets(
    doms: &BTreeMap<String, Dom>,
    html_paths: &[String],
    site_root: &Path,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Vec<m::BuiltCssUnknownSheet> {
    let mut sheets = Vec::new();
    let mut seen = BTreeSet::new();
    let mut position = 0u32;
    for html_path in html_paths {
        let dom = &doms[html_path];
        for node in &dom.nodes {
            match node.tag.as_deref() {
                Some("style") => {
                    let current = position;
                    position = position.saturating_add(1);
                    let Some((start, end)) = node.raw_text_range else {
                        continue;
                    };
                    if end <= start {
                        continue;
                    }
                    let Some(src) = dom.src.get(start..end) else {
                        push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            None,
                            "inline stylesheet source range is unavailable".into(),
                        );
                        continue;
                    };
                    if dui_css::StylesheetFile::parse(dom.path.clone(), src.to_owned()).is_err() {
                        push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            None,
                            "inline stylesheet rules could not be extracted".into(),
                        );
                    }
                }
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
                    let current = position;
                    position = position.saturating_add(1);
                    let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                        if let Some(url) = external_stylesheet_url(href)
                            && let Some(remote) = remotes.get(&url)
                        {
                            if let Some(reason) = &remote.unknown_reason {
                                push_unknown_sheet(
                                    &mut sheets,
                                    &mut seen,
                                    current,
                                    Some(href.to_owned()),
                                    reason.clone(),
                                );
                            }
                        } else {
                            push_unknown_sheet(
                                &mut sheets,
                                &mut seen,
                                current,
                                Some(href.to_owned()),
                                "external stylesheet rules are unavailable without fetching".into(),
                            );
                        }
                        continue;
                    };
                    match stylesheet_response_decision(&site_path, href, Some(dom.document_mode)) {
                        StylesheetResponseDecision::Accepted { .. } => {
                            let unavailable = safe_project_path(site_root, &site_path)
                                .and_then(|full| fs::read_to_string(full).ok());
                            match unavailable {
                                None => push_unknown_sheet(
                                    &mut sheets,
                                    &mut seen,
                                    current,
                                    Some(href.to_owned()),
                                    "stylesheet could not be read as UTF-8".into(),
                                ),
                                Some(src) => {
                                    if dui_css::StylesheetFile::parse(site_path.clone(), src)
                                        .is_err()
                                    {
                                        push_unknown_sheet(
                                            &mut sheets,
                                            &mut seen,
                                            current,
                                            Some(href.to_owned()),
                                            "stylesheet rules could not be extracted".into(),
                                        );
                                    }
                                }
                            }
                        }
                        StylesheetResponseDecision::Refused { .. } => {}
                        StylesheetResponseDecision::Unknown { reason, .. } => push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            Some(href.to_owned()),
                            reason,
                        ),
                    }
                }
                _ => {}
            }
        }
    }
    sheets
}

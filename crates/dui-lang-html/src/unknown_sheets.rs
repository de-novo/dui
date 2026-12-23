//! Stylesheets of a document that could not be read, at their place in the cascade.

use super::{
    dom::{Dom, DomNode},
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
            let (href, reason) = match node.tag.as_deref() {
                Some("style") => (None, inline_sheet_gap(dom, node)),
                Some("link") if node.links_stylesheet() => {
                    let href = node.attrs.get("href").and_then(Value::as_str);
                    let reason =
                        href.and_then(|href| linked_sheet_gap(dom, href, site_root, remotes));
                    (href.map(str::to_owned), reason)
                }
                _ => continue,
            };
            let current = position;
            position = position.saturating_add(1);
            if let Some(reason) = reason
                && seen.insert((href.clone(), reason.clone()))
            {
                sheets.push(m::BuiltCssUnknownSheet {
                    position: current,
                    href,
                    reason,
                    when: Vec::new(),
                });
            }
        }
    }
    sheets
}

/// Why the rules of a `<style>` element are unknown, if they are.
fn inline_sheet_gap(dom: &Dom, node: &DomNode) -> Option<String> {
    let (start, end) = node.raw_text_range?;
    if end <= start {
        return None;
    }
    let Some(src) = dom.src.get(start..end) else {
        return Some("inline stylesheet source range is unavailable".into());
    };
    dui_css::StylesheetFile::parse(dom.path.clone(), src.to_owned())
        .is_err()
        .then(|| "inline stylesheet rules could not be extracted".into())
}

/// Why the rules of a linked stylesheet are unknown, if they are.
fn linked_sheet_gap(
    dom: &Dom,
    href: &str,
    site_root: &Path,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Option<String> {
    let Some(site_path) = normalize_relative(&dom.site_path, href) else {
        return match external_stylesheet_url(href).and_then(|url| remotes.get(&url)) {
            Some(remote) => remote.unknown_reason.clone(),
            None => Some("external stylesheet rules are unavailable without fetching".into()),
        };
    };
    match stylesheet_response_decision(&site_path, href, Some(dom.document_mode)) {
        StylesheetResponseDecision::Accepted { .. } => {
            let src = safe_project_path(site_root, &site_path)
                .and_then(|full| fs::read_to_string(full).ok());
            match src {
                None => Some("stylesheet could not be read as UTF-8".into()),
                Some(src) => dui_css::StylesheetFile::parse(site_path, src)
                    .is_err()
                    .then(|| "stylesheet rules could not be extracted".into()),
            }
        }
        StylesheetResponseDecision::Refused { .. } => None,
        StylesheetResponseDecision::Unknown { reason, .. } => Some(reason),
    }
}

//! Walk the parsed document in tree order. A template's own fragment is
//! outside this tree. A later base does not affect an earlier script.
use super::scripts::{Attributes, check_request_count, classic_script_url};
use crate::Result;
use dui_core::html_parser;
use url::Url;

pub(super) fn requests(
    text: &str,
    page: &Url,
    mut capture: impl FnMut(&Url) -> Result,
) -> Result<Vec<(Url, Attributes)>> {
    let document = html_parser::parse_without_scripting(text);
    let mut nodes = vec![(0, false)];
    let mut base = None;
    let mut external = Vec::new();
    while let Some((id, under_html)) = nodes.pop() {
        let node = &document.nodes[id];
        // A document frameset discards script tokens even after its end
        // tag. A stray frameset inside a body does not change insertion mode.
        if node.is_html_element("template") || (under_html && node.is_html_element("frameset")) {
            continue;
        }
        let html = node.is_html_element("html");
        nodes.extend(node.children.iter().rev().map(|&child| (child, html)));
        let Some(tag @ ("script" | "base")) = node.tag() else {
            continue;
        };
        let attributes: Attributes = node
            .attrs()
            .iter()
            .filter(|attr| attr.namespace.is_none())
            .map(|attr| (attr.name.clone(), attr.value.clone().unwrap_or_default()))
            .collect();
        if tag == "base" {
            if base.is_none()
                && let Some(href) = attributes.get("href")
            {
                base = Some(
                    page.join(href)
                        .ok()
                        .filter(|url| !matches!(url.scheme(), "data" | "javascript"))
                        .unwrap_or_else(|| page.clone()),
                );
            }
            continue;
        }
        if let Some(url) = classic_script_url(&attributes, base.as_ref().unwrap_or(page), page)? {
            check_request_count(external.len() + 1)?;
            capture(&url)?;
            external.push((url, attributes));
        }
    }
    Ok(external)
}

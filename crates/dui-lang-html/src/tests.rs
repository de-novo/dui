//! Extraction of whole pages, by topic. This file holds the helpers they share.

use super::media_assets::sha256;
use dui_core::source_model as m;
use std::{fs, path::Path};

mod page_fonts;
mod pages;
mod remote_stylesheets;
mod script_effects;
mod stylesheets;

fn font_bytes() -> Vec<u8> {
    let mut bytes = b"wOF2".to_vec();
    bytes.extend(std::iter::repeat_n(7u8, 32));
    bytes
}

fn write_font_page(root: &Path, css: &str) {
    fs::write(root.join("style.css"), css).expect("css");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"><title>font</title></head><body><main><p>Mark</p></main></body></html>"#,
    )
    .expect("html");
}

static REMOTE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
    // A font fetch is CORS-mode, so a font URL seeds the response to a request
    // carrying the document origin; offline replay finds it under the CORS cache key.
    let font_url = [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| url.ends_with(ext));
    dui_built_css::remote::store(
        cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some(content_type.to_owned()),
            access_control_allow_origin: Some("*".into()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: sha256(body),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        },
    )
    .expect("remote cache entry");
}

fn remote_env(cache: &Path) {
    // SAFETY: guarded by REMOTE_ENV_LOCK in every static remote stylesheet test.
    unsafe {
        std::env::set_var("DUI_REMOTE_CACHE", cache);
        std::env::set_var("DUI_OFFLINE", "1");
    }
}

fn clear_remote_env() {
    // SAFETY: paired with remote_env under REMOTE_ENV_LOCK.
    unsafe {
        std::env::remove_var("DUI_REMOTE_CACHE");
        std::env::remove_var("DUI_OFFLINE");
    }
}

fn find_element_by_id<'a>(node: &'a m::Node, id: &str) -> Option<&'a m::Element> {
    let m::Node::Element(element) = node else {
        return None;
    };
    if element.props.get("id").is_some_and(
        |expr| matches!(expr, m::Expr::Literal { value } if value.as_str() == Some(id)),
    ) {
        return Some(element);
    }
    element
        .children
        .iter()
        .find_map(|child| find_element_by_id(child, id))
}

pub(super) fn find_tag<'a>(node: &'a m::Node, tag: &str) -> Option<&'a m::Element> {
    let m::Node::Element(element) = node else {
        return None;
    };
    if element.tag == tag {
        return Some(element);
    }
    element
        .children
        .iter()
        .find_map(|child| find_tag(child, tag))
}

pub(super) fn find_class<'a>(node: &'a m::Node, class_name: &str) -> Option<&'a m::Element> {
    let m::Node::Element(element) = node else {
        return None;
    };
    if class_list(element).iter().any(|class| class == class_name) {
        return Some(element);
    }
    element
        .children
        .iter()
        .find_map(|child| find_class(child, class_name))
}

fn class_list(element: &m::Element) -> Vec<String> {
    let Some(m::Expr::Literal { value }) = element.props.get("class") else {
        return Vec::new();
    };
    value
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn literal_str(expr: &m::Expr) -> Option<&str> {
    let m::Expr::Literal { value } = expr else {
        return None;
    };
    value.as_str()
}

fn cascade_has_css_property(
    cascade: &m::BuiltCssCascade,
    selector: &str,
    css_property: &str,
) -> bool {
    cascade.rules.iter().any(|rule| {
        rule.selector == selector
            && rule.declarations.iter().any(|declaration| {
                declaration.css_property == css_property
                    || declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .any(|longhand| longhand.css_property == css_property)
            })
    })
}

/// Writes one page of a directory with this head and body.
pub(crate) fn page(root: &Path, path: &str, head: &str, body: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("directory");
    fs::write(file,format!("<!doctype html><html lang=en><head><title>Test</title>{head}</head><body>{body}</body></html>")).expect("page");
}

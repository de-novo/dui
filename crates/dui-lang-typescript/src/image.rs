//! Static raster image facts for project files named by proven image URLs.
//!
//! The reader only accepts a URL already present as a literal in the model. It never guesses a
//! runtime URL: remote, escaping, missing, oversized, or non-PNG/JPEG files contribute no fact.
use super::m;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

pub(crate) fn apply(project: &Path, model: &mut m::SourceModel) {
    for component in &mut model.components {
        let literal_slots: BTreeMap<String, String> = component
            .slots
            .iter()
            .filter_map(|slot| {
                let value = match &slot.initial {
                    Some(m::Expr::Literal {
                        value: Value::String(value),
                    }) => value.clone(),
                    _ => return None,
                };
                Some((slot.id.clone(), value))
            })
            .collect();
        apply_node(project, &literal_slots, &mut component.root);
    }
}

fn apply_node(project: &Path, slots: &BTreeMap<String, String>, node: &mut m::Node) {
    if let m::Node::Element(element) = node
        && element.tag == "img"
        && let Some(src) = element
            .props
            .get("src")
            .and_then(|expr| string_value(expr, slots))
        && let Some((width, height)) = project_image_dimensions(project, &src)
    {
        element
            .props
            .entry("intrinsicWidth".into())
            .or_insert(m::Expr::Literal {
                value: Value::from(width),
            });
        element
            .props
            .entry("intrinsicHeight".into())
            .or_insert(m::Expr::Literal {
                value: Value::from(height),
            });
    }
    for child in node.children_mut() {
        apply_node(project, slots, child);
    }
}

fn string_value(expr: &m::Expr, slots: &BTreeMap<String, String>) -> Option<String> {
    match expr {
        m::Expr::Literal {
            value: Value::String(value),
        } => Some(value.clone()),
        m::Expr::Slot { slot, path } if path.is_empty() => slots.get(slot).cloned(),
        _ => None,
    }
}

fn project_image_dimensions(project: &Path, url: &str) -> Option<(u32, u32)> {
    let path = url.split_once('#').map_or(url, |(path, _)| path);
    if path.starts_with("//")
        || path.contains(['?', '%'])
        || path.trim() != path
        || path.chars().any(|c| c.is_ascii_control())
        || path.split('/').next()?.contains(':')
    {
        return None;
    }
    let absolute = path.starts_with('/');
    let relative = path
        .strip_prefix('/')
        .unwrap_or(path)
        .trim_start_matches("./");
    if relative.is_empty()
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    local_image_dimensions(project, relative).or_else(|| {
        if absolute {
            local_image_dimensions(project, &format!("public/{relative}"))
        } else {
            None
        }
    })
}

fn local_image_dimensions(project: &Path, relative: &str) -> Option<(u32, u32)> {
    let full = project.join(relative);
    let canonical_project = project.canonicalize().ok()?;
    let canonical = full.canonicalize().ok()?;
    if !canonical.starts_with(&canonical_project) || !canonical.is_file() {
        return None;
    }
    let size = fs::metadata(&canonical).ok()?.len();
    if size == 0 || size > MAX_IMAGE_BYTES {
        return None;
    }
    let bytes = fs::read(&canonical).ok()?;
    png_dimensions(&bytes).or_else(|| jpeg_dimensions(&bytes))
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24
        || bytes[..8] != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        || &bytes[12..16] != b"IHDR"
    {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return None;
    }
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xff {
            at += 1;
            continue;
        }
        while at < bytes.len() && bytes[at] == 0xff {
            at += 1;
        }
        let marker = *bytes.get(at)?;
        at += 1;
        if marker == 0x01 || marker == 0xd8 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if marker == 0xda {
            return None;
        }
        let length = usize::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        if length < 2 || at + length > bytes.len() {
            return None;
        }
        let frame_header = matches!(
            marker,
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf
        );
        if frame_header && length >= 7 {
            let height = u32::from(u16::from_be_bytes(bytes[at + 3..at + 5].try_into().ok()?));
            let width = u32::from(u16::from_be_bytes(bytes[at + 5..at + 7].try_into().ok()?));
            return (width > 0 && height > 0).then_some((width, height));
        }
        at += length;
    }
    None
}

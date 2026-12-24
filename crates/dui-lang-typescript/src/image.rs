//! Static raster image facts for project files named by proven image URLs.
//!
//! The reader only accepts a URL already present as a literal in the model. It never guesses a
//! runtime URL: remote, escaping, missing, oversized, or non-PNG/JPEG files contribute no fact.
use dui_core::image_header::{NaturalSize, natural_size};
use dui_core::source_model as m;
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
        && let Some(size) = project_image_dimensions(project, &src)
    {
        element
            .props
            .entry("intrinsicWidth".into())
            .or_insert(m::Expr::Literal {
                value: Value::from(size.width),
            });
        element
            .props
            .entry("intrinsicHeight".into())
            .or_insert(m::Expr::Literal {
                value: Value::from(size.height),
            });
        if size.orientation != 1 {
            element
                .props
                .entry("intrinsicOrientation".into())
                .or_insert(m::Expr::Literal {
                    value: Value::from(size.orientation),
                });
        }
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

fn project_image_dimensions(project: &Path, url: &str) -> Option<NaturalSize> {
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

fn local_image_dimensions(project: &Path, relative: &str) -> Option<NaturalSize> {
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
    natural_size(&bytes)
}

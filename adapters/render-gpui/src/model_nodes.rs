//! Model node readers: text content, literal props, proven image paths, drawn children and select
//! options.

use crate::eval_expr;
use dui_core::source_model::ShadowRoot;
use serde::Deserialize;
use serde_json::Value;
#[cfg(not(target_family = "wasm"))]
use {crate::RenderEnv, std::path::PathBuf};

pub(crate) fn text_content(node: &Value) -> Result<String, String> {
    let mut out = String::new();
    let mut unresolved = Vec::new();
    for part in node
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match eval_expr(part) {
            Some(Value::String(text)) => out.push_str(&text),
            Some(Value::Number(number)) => out.push_str(&number.to_string()),
            Some(Value::Bool(value)) => out.push_str(if value { "true" } else { "false" }),
            _ => unresolved.push(
                part.get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
            ),
        }
    }
    if unresolved.is_empty() {
        Ok(out)
    } else {
        Err(format!("opaque text ({})", unresolved.join(", ")))
    }
}

pub(crate) fn string_prop(node: &Value, name: &str) -> Option<String> {
    match literal_prop(node, name)? {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

/// The image file a node names, proven to lie inside the asset folder. The browser viewer
/// reads no files.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn proven_image_path(node: &Value, env: &RenderEnv) -> Option<PathBuf> {
    const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
    let valid_file = |path: PathBuf| {
        let metadata = std::fs::metadata(&path).ok()?;
        (metadata.is_file() && metadata.len() <= MAX_IMAGE_BYTES).then_some(path)
    };
    if let Some(asset) = string_prop(node, "assetSrc")
        && asset.starts_with("asset-")
        && !asset.contains('/')
        && !asset.contains('\\')
        && let Some(dir) = &env.asset_dir
    {
        return valid_file(dir.join(asset));
    }
    let src = string_prop(node, "src")?;
    if let Some(file) = src.strip_prefix("file://") {
        return valid_file(PathBuf::from(file));
    }
    let path = PathBuf::from(&src);
    if path.is_absolute() {
        return valid_file(path);
    }
    None
}

/// The children an element shows: its own, or the content of its shadow tree when that is drawn in
/// their place, as `Node::attach_generated_boxes` puts it for the layout.
pub(crate) fn shown_children(node: &Value) -> impl Iterator<Item = &Value> {
    let shadow = node
        .get("shadowRoot")
        .filter(|root| ShadowRoot::deserialize(*root).is_ok_and(|root| root.is_drawn()));
    let children = shadow.unwrap_or(node).get("children");
    children.and_then(Value::as_array).into_iter().flatten()
}

/// The nodes an element draws inside itself, in order: its generated `before` box, its
/// children and its generated `after` box, then the `firstLetter` and `firstLine` style
/// boxes. Layout places the first letter inside the first line; the first line generates
/// no box. Both inherit from the element.
pub(crate) fn drawn_children(node: &Value) -> impl Iterator<Item = &Value> {
    // The content of these is a fallback that is never shown (HTML §4.10.13, §4.10.14).
    let fallback = node.get("tag").and_then(Value::as_str).is_some_and(|tag| {
        !matches!(tag, "select" | "textarea") && dui_core::source_model::shows_no_children(tag)
    });
    let generated = |side: &str| node.get("generatedBoxes").and_then(|boxes| boxes.get(side));
    generated("before")
        .into_iter()
        .chain(
            Some(shown_children(node))
                .into_iter()
                .filter(move |_| !fallback)
                .flatten(),
        )
        .chain(generated("after"))
        .chain(generated("firstLetter"))
        .chain(generated("firstLine"))
}

/// Whether a node or one under it declares a value for a property.
pub(crate) fn declares(node: &Value, property: &str) -> bool {
    let own = node.get("style").and_then(Value::as_array);
    own.into_iter()
        .flatten()
        .any(|declared| declared["property"] == property)
        || drawn_children(node).any(|child| declares(child, property))
}

pub(crate) fn literal_prop(node: &Value, name: &str) -> Option<Value> {
    eval_expr(node.get("props")?.get(name)?)
}

pub(crate) fn collect_select_options<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match child.get("tag").and_then(Value::as_str) {
            Some("option") => out.push(child),
            Some("optgroup") => collect_select_options(child, out),
            _ => {}
        }
    }
}

pub(crate) fn descendant_text(node: &Value) -> Result<String, String> {
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        return text_content(node);
    }
    let mut out = String::new();
    let mut errors = Vec::new();
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match descendant_text(child) {
            Ok(text) => out.push_str(&text),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors.join(", "))
    }
}

pub(crate) fn selected_option_text(select: &Value) -> Option<Result<String, String>> {
    let mut options = Vec::new();
    collect_select_options(select, &mut options);
    if options.is_empty() {
        return None;
    }
    let select_value = literal_prop(select, "value").and_then(|value| match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    });
    let option_value = |option: &Value| {
        literal_prop(option, "value").and_then(|value| match value {
            Value::String(text) => Some(text),
            Value::Number(number) => Some(number.to_string()),
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
        })
    };
    // An attribute without a value is the empty text.
    let set = |option: &Value, name: &str| {
        matches!(
            literal_prop(option, name),
            Some(Value::Bool(true) | Value::String(_))
        )
    };
    let selected = select_value
        .as_deref()
        .and_then(|wanted| {
            options.iter().copied().find(|option| {
                option_value(option).as_deref() == Some(wanted)
                    || descendant_text(option).ok().as_deref() == Some(wanted)
            })
        })
        // The last selected option wins, and without one the first that is not disabled
        // (HTML §4.10.7 "ask for a reset").
        .or_else(|| {
            options
                .iter()
                .copied()
                .rfind(|option| set(option, "selected"))
        })
        .or_else(|| {
            options
                .iter()
                .copied()
                .find(|option| !set(option, "disabled"))
        })
        .or_else(|| options.first().copied())?;
    if let Some(Value::String(label)) = literal_prop(selected, "label")
        && !label.is_empty()
    {
        return Some(Ok(label));
    }
    let text = descendant_text(selected);
    Some(text.map(|text| text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")))
}

#[cfg(test)]
mod tests;

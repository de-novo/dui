//! Keep scripts, execution inputs and private paths out of the published files.
use crate::{Result, files};
use regex::Regex;
use serde_json::Value;
use std::{fs, path::Path, sync::LazyLock};

const PAYLOAD: [&str; 5] = ["props", "propSources", "children", "attributes", "text"];

/// Object keys can themselves be private data. Only known structural fields are reported.
const PUBLIC_FIELDS: [&str; 15] = [
    "cells",
    "renderTree",
    "text",
    "attributes",
    "nodes",
    "components",
    "root",
    "children",
    "props",
    "propSources",
    "parts",
    "value",
    "tag",
    "location",
    "file",
];
const EXECUTION_FIELDS: [&str; 6] = [
    "executedDocument",
    "dangerouslySetInnerHTML",
    "__html",
    "bootstrapJs",
    "artifactRoot",
    "routeShells",
];

#[allow(clippy::expect_used)]
static PRIVATE_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:file:///|^/(?:private|tmp|var/folders)/)").expect("valid expression")
});
#[allow(clippy::expect_used)]
static SCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<script\b").expect("valid expression"));
#[allow(clippy::expect_used)]
static MODEL_ELEMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\$\.components\[\]\.root(?:\.children\[\])*$").expect("valid expression")
});

fn is_script(node: &Value) -> bool {
    node["tag"]
        .as_str()
        .is_some_and(|tag| tag.eq_ignore_ascii_case("script"))
}

/// Drops script content. Node identities stay for the model's references. Walks every branch,
/// including templates and expressions that are not direct children of a screen root.
pub(crate) fn prepare(value: &mut Value) {
    let script = is_script(value);
    match value {
        Value::Array(items) => items.iter_mut().for_each(prepare),
        Value::Object(node) => {
            if script {
                for key in PAYLOAD {
                    node.remove(key);
                }
            }
            for key in ["props", "propSources"] {
                if let Some(fields) = node.get_mut(key).and_then(Value::as_object_mut) {
                    fields.remove("dangerouslySetInnerHTML");
                }
            }
            node.values_mut().for_each(prepare);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// How far a value is inside a code example. A whole example may be one inert opening tag.
#[derive(Clone, Copy, PartialEq)]
enum Context {
    None,
    CodeText,
    CodePart,
    Token,
}

fn check(item: &Value, path: &str, context: Context, roots: &[&str]) -> Result {
    match item {
        Value::String(text) => {
            ensure!(
                !PRIVATE_PATH.is_match(text)
                    && (context == Context::Token || !SCRIPT.is_match(text))
                    && !roots.iter().any(|root| root.len() > 1 && text.contains(root)),
                "Private path or script in Pages model at {path}"
            );
        }
        Value::Array(items) => {
            for child in items {
                let context = if child.is_array() {
                    Context::None
                } else {
                    context
                };
                check(child, &format!("{path}[]"), context, roots)?;
            }
        }
        Value::Object(node) => {
            ensure!(
                !is_script(item) || !PAYLOAD.iter().any(|key| node.contains_key(*key)),
                "Script payload in Pages model at {path}"
            );
            for (key, child) in node {
                ensure!(
                    !EXECUTION_FIELDS.contains(&key.as_str()),
                    "Execution payload in Pages model at {path}.{key}"
                );
                let name = if PUBLIC_FIELDS.contains(&key.as_str()) {
                    key
                } else {
                    "*"
                };
                check(
                    child,
                    &format!("{path}.{name}"),
                    next(item, key, child, path, context),
                    roots,
                )?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

/// Never carries the permission into attributes, siblings or another text part.
fn next(node: &Value, key: &str, child: &Value, path: &str, context: Context) -> Context {
    if child.as_array().is_some_and(|items| items.len() == 1) {
        if key == "children"
            && node["kind"] == "element"
            && node["tag"] == "code"
            && MODEL_ELEMENT.is_match(path)
        {
            return Context::CodeText;
        }
        if key == "parts" && context == Context::CodeText && node["kind"] == "text" {
            return Context::CodePart;
        }
    }
    let captured = key == "text" && node["tag"] == "code" && path == "$.cells[].renderTree[]";
    let literal = key == "value"
        && node["kind"] == "literal"
        && context == Context::CodePart
        && path.ends_with(".parts[]");
    if child == "<script>" && (captured || literal) {
        return Context::Token;
    }
    Context::None
}

pub(crate) fn assert(value: &Value, private: &[&Path]) -> Result {
    let roots: Vec<_> = private.iter().map(|root| root.to_string_lossy()).collect();
    let roots: Vec<_> = roots.iter().map(AsRef::as_ref).collect();
    check(value, "$", Context::None, &roots)
}

/// Reusing a compiled viewer can leave files from an older Pages build.
pub(crate) fn write_runs(archive: &Path, runs: &[Value]) -> Result {
    ensure!(
        !runs.iter().any(|run| run["key"] == "locale-products"),
        "The bilingual regression fixture is local only"
    );
    let stale = archive.join("locale-products");
    if fs::symlink_metadata(&stale).is_ok() {
        fs::remove_dir_all(&stale)?;
    }
    fs::write(archive.join("runs.json"), files::pretty(&runs)?)?;
    Ok(())
}

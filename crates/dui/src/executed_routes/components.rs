//! Resolves an executed component, element or lazy module to the source component it renders.

use super::locations::{end_line, model_source, project_relative};
use dui_core::source_model as sm;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn component_for_export(
    model: &sm::SourceModel,
    module: &str,
    export: &str,
    source_root: &Path,
) -> Option<String> {
    let components: Vec<_> = model
        .components
        .iter()
        .filter(|component| component.location.file == module)
        .collect();
    if components.is_empty() {
        return None;
    }
    if export != "default" {
        let exact = format!("{module}#{export}");
        if components.iter().any(|component| component.id == exact) {
            return Some(exact);
        }
    }
    if export == "default"
        && let Ok(src) = fs::read_to_string(module_source_path(model, module, source_root)?)
    {
        for prefix in ["export default function ", "export default class "] {
            if let Some(at) = src.find(prefix) {
                let name: String = src[at + prefix.len()..]
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'))
                    .collect();
                let id = format!("{module}#{name}");
                if components.iter().any(|component| component.id == id) {
                    return Some(id);
                }
            }
        }
        if let Some(at) = src.find("export default ") {
            let name: String = src[at + "export default ".len()..]
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'))
                .collect();
            let id = format!("{module}#{name}");
            if components.iter().any(|component| component.id == id) {
                return Some(id);
            }
        }
    }
    if let [component] = components.as_slice() {
        return Some(component.id.clone());
    }
    None
}

fn module_source_path(
    model: &sm::SourceModel,
    module: &str,
    source_root: &Path,
) -> Option<PathBuf> {
    model
        .files
        .iter()
        .any(|file| file.path == module)
        .then(|| source_root.join(module))
}

fn component_at_original(
    model: &sm::SourceModel,
    project_root: &Path,
    value: &Value,
) -> Option<String> {
    let file = value.pointer("/original/file").and_then(Value::as_str)?;
    let relative = project_relative(project_root, file)?;
    let line = value.pointer("/original/line").and_then(Value::as_u64)? as u32;
    let source = model_source(model, &relative, project_root)?;
    let mut matches: Vec<_> = model
        .components
        .iter()
        .filter(|component| {
            component.location.file == relative
                && component.location.line <= line
                && end_line(&source, component.location.end).is_some_and(|end| line <= end)
        })
        .collect();
    matches.sort_by_key(|component| component.location.end - component.location.start);
    matches.first().map(|component| component.id.clone())
}

pub(super) fn component_use(
    type_ref: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<Option<String>, String> {
    match type_ref.get("kind").and_then(Value::as_str) {
        Some("component") => {
            let module = type_ref
                .get("module")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let export = type_ref
                .get("export")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if export.is_empty() {
                return Err(format!("component export in {module} is not proven"));
            }
            component_for_export(model, module, export, project_root)
                .or_else(|| component_at_original(model, project_root, type_ref))
                .or_else(|| {
                    type_ref
                        .get("type")
                        .or_else(|| type_ref.get("render"))
                        .and_then(|inner| component_use(inner, model, project_root).ok().flatten())
                })
                .map(Some)
                .ok_or_else(|| {
                    format!("executed component {module}#{export} is not in the source model")
                })
        }
        Some("function") => component_at_original(model, project_root, type_ref)
            .map(Some)
            .ok_or_else(|| {
                let name = type_ref
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("anonymous");
                format!("executed function {name} could not be mapped to a source component")
            }),
        Some("lazy") => {
            if let Some(error) = type_ref.get("error").and_then(Value::as_str) {
                return Err(format!(
                    "lazy route component could not be resolved: {error}"
                ));
            }
            let component = type_ref.get("component").cloned().unwrap_or(Value::Null);
            if component.is_null() {
                return Err("lazy route component did not expose one proven component".into());
            }
            component_use(&component, model, project_root)
        }
        Some("memo") | Some("forwardRef") => {
            let inner = type_ref.get("type").or_else(|| type_ref.get("render"));
            match inner {
                Some(inner) => component_use(inner, model, project_root),
                None => Err("component wrapper did not expose its render function".into()),
            }
        }
        Some("library") => Ok(None),
        Some("intrinsic") | Some("symbol") => Ok(None),
        Some(other) => Err(format!(
            "route element type {other} is not a project component"
        )),
        None => Err("route element type is missing".into()),
    }
}

type AnalyzedRouteElement = (Option<String>, Vec<String>, Option<String>);

pub(super) fn analyze_element(
    element: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<AnalyzedRouteElement, String> {
    let type_ref = element.get("type").cloned().unwrap_or(Value::Null);
    let is_redirect = type_ref.get("kind").and_then(Value::as_str) == Some("library")
        && type_ref
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| {
                crate::stacks::route_execution_stacks()
                    .any(|(_, exec)| exec.redirect_component == name)
            });
    if is_redirect {
        let target = element
            .get("props")
            .and_then(|props| props.get("to"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Ok((None, Vec::new(), Some(target.unwrap_or_default())));
    }
    let (own, own_error) = match component_use(&type_ref, model, project_root) {
        Ok(own) => (own, None),
        Err(error) => (None, Some(error)),
    };
    let children = element
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut child_results = Vec::new();
    let mut child_errors = Vec::new();
    for child in &children {
        if child.get("kind").and_then(Value::as_str) != Some("react-element") {
            continue;
        }
        match analyze_element(child, model, project_root) {
            Ok(result) if result.0.is_some() || result.2.is_some() => child_results.push(result),
            Ok(_) => {}
            Err(error) => child_errors.push(error),
        }
    }
    if child_results.len() > 1 {
        return Err(
            "route element has more than one component child; the routed component is ambiguous"
                .into(),
        );
    }
    if let Some((child, child_wrappers, redirect)) = child_results.into_iter().next() {
        let mut wrappers = Vec::new();
        if let Some(own) = own {
            wrappers.push(own);
        }
        wrappers.extend(child_wrappers);
        return Ok((child, wrappers, redirect));
    }
    if let Some(error) = child_errors.into_iter().next() {
        return Err(error);
    }
    if let Some(error) = own_error {
        return Err(error);
    }
    Ok((own, Vec::new(), None))
}

pub(super) fn lazy_component(
    lazy: &Value,
    model: &sm::SourceModel,
    project_root: &Path,
) -> Result<Option<String>, String> {
    if let Some(error) = lazy.get("error").and_then(Value::as_str) {
        return Err(format!("lazy route module could not be resolved: {error}"));
    }
    let component = lazy.get("component").cloned().unwrap_or(Value::Null);
    if component.is_null() {
        return Err("lazy route module did not expose one proven component".into());
    }
    component_use(&component, model, project_root)
}

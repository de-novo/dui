//! Maps files and stack frames of the executed route table to locations in the source model.

use dui_core::source_model as sm;
use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn project_relative(project_root: &Path, file: &str) -> Option<String> {
    let path = Path::new(file);
    let canonical = path
        .canonicalize()
        .ok()
        .unwrap_or_else(|| path.to_path_buf());
    let root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    canonical
        .strip_prefix(root)
        .ok()
        .and_then(|path| path.to_str())
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

pub(super) fn end_line(
    model: &sm::SourceModel,
    component: &sm::Component,
    source_root: &Path,
) -> u32 {
    let Some(src) = model
        .files
        .iter()
        .any(|file| file.path == component.location.file)
        .then(|| component.location.file.clone())
        .and_then(|path| fs::read_to_string(source_root.join(path)).ok())
    else {
        return component.location.line + 1;
    };
    src[..component.location.end as usize]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count() as u32
        + 1
}

pub(super) fn fallback_location(model: &sm::SourceModel) -> sm::Location {
    if let Some(file) = model.files.first() {
        sm::Location {
            file: file.path.clone(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    } else {
        sm::Location {
            file: "unknown.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        }
    }
}

pub(super) fn route_location(
    model: &sm::SourceModel,
    capture: &Value,
    source_root: &Path,
) -> sm::Location {
    if let Some(frames) = capture.get("frames").and_then(Value::as_array) {
        for frame in frames {
            let original = frame.get("original").cloned().unwrap_or(Value::Null);
            let Some(file) = original.get("file").and_then(Value::as_str) else {
                continue;
            };
            let Some(file) = project_relative(source_root, file) else {
                continue;
            };
            if !model.files.iter().any(|model_file| model_file.path == file) {
                continue;
            }
            return sm::Location {
                file,
                line: original.get("line").and_then(Value::as_u64).unwrap_or(1) as u32,
                column: original.get("column").and_then(Value::as_u64).unwrap_or(1) as u32,
                start: 0,
                end: 0,
            };
        }
    }
    fallback_location(model)
}

pub(super) fn component_location<'a>(
    model: &'a sm::SourceModel,
    component: &str,
) -> Option<&'a sm::Location> {
    model
        .component(component)
        .map(|component| &component.location)
}

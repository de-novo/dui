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

/// A save can invalidate even offsets that still fall on character boundaries.
pub(super) fn model_source(
    model: &sm::SourceModel,
    relative: &str,
    root: &Path,
) -> Option<String> {
    let file = model.files.iter().find(|file| file.path == relative)?;
    let source = fs::read_to_string(root.join(relative)).ok()?;
    (crate::served_inputs::digest(source.as_bytes()) == file.sha256).then_some(source)
}

pub(super) fn end_line(source: &str, end: u32) -> Option<u32> {
    let prefix = source.get(..end as usize)?;
    Some(prefix.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executed_routes::merge::merge_executed_routes;

    #[test]
    fn a_save_invalidates_old_offsets_but_keeps_the_new_route() {
        let dir = tempfile::tempdir().expect("project");
        let entry = Path::new("Home.tsx");
        let path = dir.path().join(entry);
        let source = "export function Home() {\n  return <main />;\n}";
        fs::write(&path, source).expect("initial source");
        let model = dui_lang_typescript::extract(dir.path(), entry).expect("model");
        let home = model
            .components
            .iter()
            .find(|c| c.name == "Home")
            .expect("Home");
        let end = home.location.end as usize;
        assert_eq!(end_line(source, home.location.end), Some(3));
        let probe = serde_json::json!({"result":{"captures":[{"routes":[{
            "path": "/new",
            "Component": {"kind": "function", "name": "Home",
                          "original": {"file": path, "line": 2}}
        }]}]}});
        let added = |map: &sm::SourceModel| {
            let mut screens = map.screens.iter();
            let screen = screens.find(|s| s.route.as_deref() == Some("/new"));
            screen.expect("new route").component.clone()
        };
        let mut current = model.clone();
        merge_executed_routes(&probe, &mut current, dir.path()).expect("current routes");
        assert_eq!(added(&current), home.id);

        let split = format!("{}é", " ".repeat(end - 1));
        assert_eq!(end_line(&split, home.location.end), None);
        for saved in [String::new(), split, source.replace("main", "body")] {
            fs::write(&path, saved).expect("save");
            let mut stale = model.clone();
            merge_executed_routes(&probe, &mut stale, dir.path()).expect("routes after save");
            assert_ne!(added(&stale), home.id);
            let mut notes = stale.diagnostics.iter();
            assert!(notes.any(|d| d.code == "unresolved-route"));
        }
    }
}

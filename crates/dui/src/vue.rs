//! Vue CSR discovery, syntax-only source extraction and archive integration.
mod bindings;
mod compiler;
mod discovery;
mod expressions;
mod model;
mod routes;
mod table;
mod template;
#[cfg(test)]
mod tests;

use crate::{Reply, analysis, failure, replay::io};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn package_has_vue(package: &Value) -> bool {
    crate::stacks::by_adapter("vue")
        .any(|stack| crate::stacks::package_declares_any(package, &stack.packages, false))
}

fn configured_root(profile: &Value) -> Result<&str, String> {
    match &profile["appRoot"] {
        Value::Null => Ok("."),
        Value::String(path) => Ok(path),
        _ => Err("appRoot must be a string".into()),
    }
}

fn app_root(project: &Path) -> std::path::PathBuf {
    let profile: Value = fs::read(project.join("dui.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| json!({}));
    profile["appRoot"].as_str().map_or_else(
        || project.to_path_buf(),
        |rel| discovery::resolve(project, rel),
    )
}

pub(crate) fn is_vue_project(project: &Path) -> bool {
    let app = app_root(project);
    let package: Value = fs::read(app.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    if package_has_vue(&package) {
        return true;
    }
    crate::stacks::by_adapter("vue").any(|stack| {
        stack.detection.as_ref().is_some_and(|detection| {
            detection.route_dirs.iter().any(|dir| {
                let pages = app.join(dir);
                pages.is_dir()
                    && fs::read_dir(pages)
                        .map(|entries| {
                            entries.flatten().any(|entry| {
                                entry
                                    .path()
                                    .extension()
                                    .and_then(|extension| extension.to_str())
                                    .is_some_and(|ext| {
                                        detection
                                            .route_file_extensions
                                            .iter()
                                            .any(|allowed| allowed == ext)
                                    })
                            })
                        })
                        .unwrap_or(false)
            })
        })
    })
}

pub(crate) fn discover(project: &Path) -> Reply {
    let root = project.canonicalize().map_err(io)?;
    discovery::discover(&root, |paths| {
        if paths.len() < 2 {
            return Ok(paths.into_iter().map(str::to_owned).collect());
        }
        let mut host = compiler::Host::start(&root, true)?;
        let ordered = host.call(json!({"op":"locale","paths":paths}))?;
        serde_json::from_value(ordered).map_err(|e| e.to_string())
    })
    .map_err(|message| failure(3, &message))
}

pub(crate) fn extract_source_model(project: &Path) -> Result<SourceModel, (u8, Value)> {
    let project = project
        .canonicalize()
        .map_err(|_| failure(2, "invalid project"))?;
    let project = project.as_path();
    let profile = project.join("dui.json");
    if profile.exists() {
        let parsed = serde_json::from_slice::<Value>(&fs::read(profile).map_err(io)?)
            .map_err(|e| failure(3, &format!("Vue source extraction failed: {e}")))?;
        configured_root(&parsed).map_err(|e| failure(3, &e))?;
    }
    let text = model::extract(&app_root(project))
        .map_err(|e| failure(3, &format!("Vue source extraction failed: {e}")))?
        .to_string();
    let mut model = SourceModel::from_json(&text).map_err(|errors| {
        failure(
            3,
            &format!(
                "Vue source extraction produced an invalid model: {}",
                errors
                    .iter()
                    .take(8)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    })?;
    if let Some(evidence) = dui_built_css::cascade_model(&app_root(project))
        .map_err(|message| failure(3, &format!("built CSS evidence failed: {message}")))?
    {
        model.built_css_cascade = Some(evidence.cascade);
        let mut known: std::collections::BTreeSet<_> =
            model.files.iter().map(|file| file.path.clone()).collect();
        for file in evidence.files {
            if known.insert(file.path.clone()) {
                model.files.push(file);
            }
        }
        model
            .files
            .sort_by(|left, right| left.path.cmp(&right.path));
        model.diagnostics.extend(evidence.diagnostics);
        dui_core::source_model::validate(&model).map_err(|errors| {
            failure(
                3,
                &format!(
                    "Vue built CSS evidence produced an invalid model: {}",
                    errors
                        .iter()
                        .take(8)
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            )
        })?;
    }
    Ok(model)
}

/// Attach neutral screen components produced by the Vue adapter to the browserless Vite map.
pub(crate) fn integrate_source_model(project: &Path, out: &Path, report: &mut Value) -> Reply {
    if !is_vue_project(project) {
        return Ok(json!({"vueSourceModel": false}));
    }
    let model = extract_source_model(project)?;
    analysis::store_serialized(&out.join("source-model.json"), &model)?;
    let source_inputs = crate::source_inputs::configured(project, &model)?;
    if let Some(inputs) = &source_inputs {
        crate::source_inputs::store_archive(&out.join(crate::source_inputs::ARCHIVE_FILE), inputs)?;
    }

    let graph_path = out.join("graph.json");
    let mut graph: Value = serde_json::from_slice(&fs::read(&graph_path).map_err(io)?)
        .map_err(|e| failure(3, &e.to_string()))?;
    let screens: std::collections::BTreeMap<_, _> = model
        .screens
        .iter()
        .map(|screen| (screen.id.as_str(), screen))
        .collect();
    let mut attached = 0usize;
    if let Some(nodes) = graph["nodes"].as_array_mut() {
        for node in nodes {
            if let Some(screen) = node["id"].as_str().and_then(|id| screens.get(id)) {
                node["component"] = json!(screen.component);
                node["name"] = json!(screen.name);
                node["location"] = serde_json::to_value(&screen.location)
                    .map_err(|e| failure(3, &e.to_string()))?;
                attached += 1;
            }
        }
    }
    let source_entries: serde_json::Map<_, _> = model
        .screens
        .iter()
        .filter_map(|screen| {
            screen
                .route
                .as_ref()
                .map(|route| (route.clone(), json!(screen.location.file)))
        })
        .collect();
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntries"] = json!(source_entries);
    graph["screenDiscovery"] = report["screenDiscovery"].clone();
    if source_inputs.is_some() {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    report["sourceModel"] = json!("source-model.json");
    report["sourceEntries"] = json!(source_entries);
    if source_inputs.is_some() {
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    crate::expanded_archive::attach_to_archive(
        out,
        &model,
        source_inputs.as_ref(),
        &mut graph,
        report,
    )?;
    analysis::store(&graph_path, &graph)?;
    report["vueSourceModel"] = json!({
        "extractor": model.extractor.name,
        "extractorVersion": model.extractor.version,
        "screens": model.screens.len(),
        "components": model.components.len(),
        "attachedScreens": attached,
        "diagnostics": model.diagnostics.len(),
    });
    if let Some(discovery) = report["screenDiscovery"].as_object_mut() {
        discovery.insert(
            "sourceModel".into(),
            json!({
                "screens": model.screens.len(),
                "components": model.components.len(),
                "attachedScreens": attached,
                "diagnostics": model.diagnostics,
            }),
        );
    }
    analysis::store(&out.join("report.json"), report)?;
    Ok(json!({"vueSourceModel": true, "screens": model.screens.len()}))
}

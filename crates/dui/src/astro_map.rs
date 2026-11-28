//! Astro static-site source models. The default path reads source files and the static build;
//! it never starts a browser, application server, or even the static loopback file server.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::SourceModel;
use dui_ports::SurfaceAdapter;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn package_has_astro(project: &Path) -> bool {
    let Ok(bytes) = fs::read(project.join("package.json")) else {
        return false;
    };
    serde_json::from_slice::<Value>(&bytes).is_ok_and(|pkg| {
        ["dependencies", "devDependencies", "peerDependencies"]
            .iter()
            .any(|key| pkg[*key].get("astro").is_some())
    })
}

pub(crate) fn is_astro_project(project: &Path) -> bool {
    (package_has_astro(project)
        || ["ts", "mts", "js", "mjs"]
            .iter()
            .any(|ext| project.join(format!("astro.config.{ext}")).is_file()))
        && project.join("src/pages").is_dir()
}

pub(crate) struct AstroExtraction {
    pub(crate) model: SourceModel,
    routes: Vec<Value>,
    pub(crate) source_state: Value,
}

pub(crate) fn extract(
    project: &Path,
    source_state: Option<&Value>,
) -> Result<AstroExtraction, (u8, Value)> {
    let work = tempfile::tempdir().map_err(io)?;
    let script = work.path().join("astro-model.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/vite/astro-model.mjs")),
    )
    .map_err(io)?;
    let state_path = source_state
        .map(|state| {
            let path = work.path().join("source-state.json");
            fs::write(&path, serde_json::to_vec(state).map_err(io)?).map_err(io)?;
            Ok::<PathBuf, (u8, Value)>(path)
        })
        .transpose()?;
    let mut command = Command::new("node");
    command.arg(&script).arg(project);
    if let Some(path) = state_path {
        command.arg(path);
    }
    let output = command.output().map_err(io)?;
    if !output.status.success() {
        return Err(failure(3, &String::from_utf8_lossy(&output.stderr)));
    }
    let extracted: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
    let model_json = extracted
        .get("model")
        .cloned()
        .ok_or_else(|| failure(3, "Astro extraction did not produce a source model"))?;
    let model_text = serde_json::to_string_pretty(&model_json).map_err(io)?;
    let model = SourceModel::from_json(&model_text).map_err(|errors| {
        failure(
            3,
            &format!(
                "invalid Astro source model: {}",
                errors
                    .iter()
                    .map(|error| format!("{}: {}", error.pointer, error.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    })?;
    let routes = extracted["routes"]
        .as_array()
        .cloned()
        .ok_or_else(|| failure(3, "Astro extraction did not produce routes"))?;
    if routes.is_empty() {
        return Err(failure(3, "Astro static build contains no HTML routes"));
    }
    let source_state = extracted
        .get("sourceState")
        .cloned()
        .filter(|state| state.is_object())
        .ok_or_else(|| {
            failure(
                3,
                "Astro extraction did not produce source invalidation state",
            )
        })?;
    Ok(AstroExtraction {
        model,
        routes,
        source_state,
    })
}

fn screen(route: &str) -> Value {
    json!({
        "path": route,
        "readySelector": "main *, [role=main] *, h1, nav a[href], article",
        "hasScreenAssertion": false,
    })
}

fn manifest(extraction: &AstroExtraction, capture: bool) -> Value {
    let routes = &extraction.routes;
    let entry = routes
        .iter()
        .find(|route| route["route"] == "/")
        .or_else(|| routes.first())
        .cloned()
        .unwrap_or_else(|| json!({"route":"/"}));
    let entry_path = entry["route"].as_str().unwrap_or("/");
    let mut sources = serde_json::Map::new();
    for route in routes {
        if let Some(path) = route["route"].as_str() {
            sources.insert(
                path.to_owned(),
                json!({
                    "kind": "astro-static",
                    "file": route["source"],
                    "build": route["html"],
                }),
            );
        }
    }
    let mut spec = json!({
        "surface": "universal-web",
        "host": "static",
        "root": "dist",
        "path": entry_path,
        "widths": [390, 1440],
        "capture": capture,
        "htmlSnapshots": capture,
        "discoverOverlays": false,
        "scenarios": routes.iter().filter_map(|route| {
            let path = route["route"].as_str()?;
            (path != entry_path).then(|| screen(path))
        }).collect::<Vec<_>>(),
        "screenDiscovery": {
            "mode": "astro-static",
            "sources": sources,
            "limitations": [
                "Astro route content is materialized from the static build output; client-only behavior is not executed.",
                "Utility-class styles, framework components with no HTML representation, images and vector artwork remain placeholders or unresolved in the approximate model.",
                "Dynamic routes are correlated with file-based Astro page sources by pattern score; generated content remains evidenced by the static HTML file."
            ]
        }
    });
    spec.as_object_mut().map(|fields| {
        if let Some(first) = screen(entry_path).as_object() {
            for (key, value) in first {
                fields.insert(key.clone(), value.clone());
            }
        }
    });
    spec
}

fn attach_model(
    out: &Path,
    extraction: &AstroExtraction,
    report: &mut Value,
) -> Result<(), (u8, Value)> {
    fs::write(
        out.join("source-model.json"),
        extraction.model.to_json().map_err(io)?,
    )
    .map_err(io)?;
    fs::write(
        out.join("astro-source-state.json"),
        serde_json::to_vec_pretty(&extraction.source_state).map_err(io)?,
    )
    .map_err(io)?;
    let graph_path = out.join("graph.json");
    let mut graph: Value =
        serde_json::from_slice(&fs::read(&graph_path).map_err(io)?).map_err(io)?;
    let by_route: BTreeMap<&str, &Value> = extraction
        .routes
        .iter()
        .filter_map(|route| route["route"].as_str().map(|path| (path, route)))
        .collect();
    if let Some(nodes) = graph["nodes"].as_array_mut() {
        for node in nodes {
            if node["kind"] != "screen" {
                continue;
            }
            let Some(route) = node["label"].as_str().and_then(|path| by_route.get(path)) else {
                continue;
            };
            let path = route["route"].as_str().unwrap_or_default();
            node["component"] = json!(format!("astro:{path}"));
            node["name"] = json!(path);
            node["location"] = json!({"file": route["source"], "line": 1, "column": 1});
        }
    }
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntry"] = json!("dist/index.html");
    graph["screenDiscovery"]["kind"] = json!("astro-static");
    graph["screenDiscovery"]["limitations"] = json!([
        "Astro route content is materialized from the static build output; client-only behavior is not executed.",
        "Utility-class styles, framework components with no HTML representation, images and vector artwork remain placeholders or unresolved in the approximate model.",
        "Dynamic routes are correlated with file-based Astro page sources by pattern score; generated content remains evidenced by the static HTML file."
    ]);

    let route_ids: BTreeSet<String> = extraction
        .routes
        .iter()
        .filter_map(|route| route["route"].as_str().map(|path| format!("route:{path}")))
        .collect();
    let mut existing = BTreeSet::new();
    if let Some(edges) = graph["edges"].as_array() {
        for edge in edges {
            if edge["kind"] == "linksTo" {
                existing.insert(format!("{}->{}", edge["source"], edge["target"]));
            }
        }
    }
    let mut additions = Vec::new();
    for route in &extraction.routes {
        let Some(source) = route["route"].as_str() else {
            continue;
        };
        for target in route["links"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let source_id = format!("route:{source}");
            let target_id = format!("route:{target}");
            if source_id == target_id || !route_ids.contains(&target_id) {
                continue;
            }
            let key = format!("{source_id}->{target_id}");
            if existing.insert(key) {
                additions.push(json!({
                    "source": source_id,
                    "target": target_id,
                    "kind": "linksTo",
                    "origin": "syntax",
                    "provenance": "extracted",
                    "replayVerified": false,
                }));
            }
        }
    }
    if let Some(edges) = graph["edges"].as_array_mut() {
        edges.extend(additions);
    }
    analysis::store(&graph_path, &graph)?;

    report["sourceModel"] = json!("source-model.json");
    report["sourceEntry"] = json!("dist/index.html");
    report["screenDiscovery"]["mode"] = json!("astro-static");
    report["screenDiscovery"]["kind"] = json!("astro-static");
    report["sourceFiles"] = json!(
        extraction
            .model
            .files
            .iter()
            .map(|file| &file.path)
            .collect::<Vec<_>>()
    );
    report["astroStatic"] = json!({
        "routes": extraction.routes.len(),
        "contentModel": true,
    });
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
}

pub(crate) fn capture(project: &Path, capture: bool) -> Reply {
    let extraction = extract(project, None)?;
    let work = tempfile::tempdir().map_err(io)?;
    let manifest_path = work.path().join("astro-map.json");
    let spec = manifest(&extraction, capture);
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&spec).map_err(io)?,
    )
    .map_err(io)?;
    archive::publish(archive::provenance(project)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        let mut report = if capture {
            // Explicit pixel verification may use the bounded static host and browser. The bare
            // default below uses neither.
            crate::universal_web::UniversalWebSurface.run(project, &manifest_path, out, false)?
        } else {
            let facts = analysis::analyze_with_oracle(
                &crate::surface::NoopOracle,
                project,
                &manifest_path,
            )?;
            let mut links = crate::html_map::HtmlLinks::new(Box::new(|| Ok(None)));
            analysis::exercise_with_renderer(
                Some(&mut links),
                facts,
                &manifest_path,
                Some(project),
                out,
                None,
                false,
            )?
        };
        attach_model(out, &extraction, &mut report)?;
        Ok(report)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astro_detection_uses_package_or_config_and_pages() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(!is_astro_project(dir.path()));
        fs::create_dir_all(dir.path().join("src/pages")).expect("pages");
        fs::write(
            dir.path().join("package.json"),
            r#"{"dependencies":{"astro":"^7.0.0"}}"#,
        )
        .expect("package");
        assert!(is_astro_project(dir.path()));
    }
}

//! Browserless framework route-inventory archives. Framework-specific extraction lives in
//! the TypeScript adapter; this shell validates the neutral model and publishes it.
use crate::browserless_execution::{execute_browserless_probe, node_program, run_bounded};
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};

const PROBE_GLOBAL: &str = "__duiFrameworkRouteProbe";

fn run_inventory_step(
    script: &Path,
    project: &Path,
    work: &Path,
    mode: &str,
) -> Result<Value, (u8, Value)> {
    let mut command = Command::new(node_program());
    command
        .arg("--max-old-space-size=512")
        .arg(script)
        .arg(mode)
        .arg(project)
        .arg(work)
        .current_dir(work)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", work);
    let output = run_bounded(
        &mut command,
        Duration::from_secs(30),
        "framework route inventory",
    )
    .map_err(|e| failure(3, &e))?;
    if !output.status.success() {
        return Err(failure(
            3,
            &format!(
                "framework route inventory failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))
}

fn checked_body(body: Value) -> Result<Value, (u8, Value)> {
    if body["status"] == "error" {
        let message = body["message"]
            .as_str()
            .unwrap_or("unknown extraction error");
        return Err(failure(
            3,
            &format!("framework route inventory failed: {message}"),
        ));
    }
    if body["status"] != "ok" {
        return Err(failure(
            3,
            "framework route inventory returned an unknown status",
        ));
    }
    Ok(body)
}

fn write_json(path: &Path, value: &Value) -> Result<(), (u8, Value)> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| failure(3, &e.to_string()))?;
    fs::write(path, bytes).map_err(io)
}

fn package_declares_framework(project: &Path) -> bool {
    let Ok(text) = fs::read_to_string(project.join("package.json")) else {
        return false;
    };
    let Ok(package) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    ["dependencies", "devDependencies", "peerDependencies"]
        .iter()
        .any(|group| {
            package[group]["@sveltejs/kit"].is_string()
                || package[group]["@angular/router"].is_string()
        })
}

fn extract(project: &Path) -> Result<Option<(SourceModel, Value)>, (u8, Value)> {
    // Unrelated projects must not need a Node installation merely to answer `unsupported`.
    // Framework projects repeat the exact detection in the adapter; this static prefilter only
    // avoids spawning that tooling for projects that cannot match its package evidence.
    if !package_declares_framework(project) {
        return Ok(None);
    }
    let work = tempfile::tempdir().map_err(io)?;
    let script = work.path().join("inventory.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
    )
    .map_err(io)?;

    let prepared = run_inventory_step(&script, project, work.path(), "prepare")?;
    if prepared["status"] == "unsupported" {
        return Ok(None);
    }
    let prepared = checked_body(prepared)?;
    let preparation = prepared.get("preparation").cloned().unwrap_or(Value::Null);
    let artifact_root = preparation
        .get("artifactRoot")
        .and_then(Value::as_str)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            failure(
                3,
                "framework route inventory did not prepare an artifact root",
            )
        })?;
    let module = preparation
        .get("module")
        .and_then(Value::as_str)
        .unwrap_or("/probe-entry.js")
        .to_owned();
    let html = work.path().join("index.html");
    fs::write(&html, "<!doctype html><html><body></body></html>").map_err(io)?;

    let execution = execute_browserless_probe(
        artifact_root,
        html,
        Some(module),
        Some(project.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        Duration::from_secs(10),
    )
    .map_err(|error| {
        failure(
            3,
            &format!("framework route inventory execution failed: {error}"),
        )
    })?;
    let probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    write_json(&work.path().join("probe.json"), &probe)?;
    let execution_evidence = json!({
        "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
        "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
        "modules": execution.output.get("modules").cloned().unwrap_or(Value::Null),
        "network": execution.output.get("network").cloned().unwrap_or(Value::Null),
    });
    write_json(
        &work.path().join("execution-evidence.json"),
        &execution_evidence,
    )?;

    let body = checked_body(run_inventory_step(
        &script,
        project,
        work.path(),
        "finalize",
    )?)?;
    let text = serde_json::to_string(&body["model"]).map_err(|e| failure(3, &e.to_string()))?;
    let model = SourceModel::from_json(&text).map_err(|errors| {
        failure(
            3,
            &format!(
                "framework route inventory produced an invalid model: {}",
                errors
                    .iter()
                    .take(8)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    })?;
    Ok(Some((model, body["discovery"].clone())))
}

fn execution_object_mut<'a>(
    inputs: &'a mut Value,
) -> Option<&'a mut serde_json::Map<String, Value>> {
    let default_state = inputs
        .get("defaultState")
        .and_then(Value::as_str)?
        .to_owned();
    let state = inputs
        .get_mut("states")?
        .as_object_mut()?
        .get_mut(&default_state)?
        .as_object_mut()?;
    if !state.contains_key("execution") {
        state.insert("execution".into(), json!({}));
    }
    state.get_mut("execution")?.as_object_mut()
}

fn js_regex_literal_at(text: &str, start: usize) -> Option<(String, String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'/') {
        return None;
    }
    let mut escaped = false;
    let mut in_class = false;
    for index in start + 1..bytes.len() {
        let byte = bytes[index];
        if escaped {
            escaped = false;
            continue;
        }
        match byte {
            b'\\' => escaped = true,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'/' if !in_class => {
                let mut end = index + 1;
                while bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
                    end += 1;
                }
                return Some((
                    text[start + 1..index].to_owned(),
                    text[index + 1..end].to_owned(),
                    end,
                ));
            }
            b'\n' => return None,
            _ => {}
        }
    }
    None
}

fn balanced_literal(text: &str, start: usize, open: u8, close: u8) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&open) {
        return None;
    }
    let mut depth = 0usize;
    let mut escaped = false;
    let mut quote = None;
    for index in start..bytes.len() {
        let byte = bytes[index];
        if let Some(mark) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == mark {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'"' | b'`' => quote = Some(byte),
            _ if byte == open => depth += 1,
            _ if byte == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((text[start..=index].to_owned(), index + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn sveltekit_manifest_matchers(manifest: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut search = 0usize;
    while let Some(relative) = manifest[search..].find("pattern:") {
        let key = search + relative;
        let mut cursor = key + "pattern:".len();
        cursor += manifest[cursor..].len() - manifest[cursor..].trim_start().len();
        let Some((regex, flags, end)) = js_regex_literal_at(manifest, cursor) else {
            search = key + 8;
            continue;
        };
        let next = manifest[end..]
            .find("pattern:")
            .map(|index| end + index)
            .unwrap_or(manifest.len());
        let object = &manifest[end..next];
        let params = object
            .find("params:")
            .and_then(|index| {
                let offset = end + index + "params:".len();
                let offset =
                    offset + manifest[offset..].len() - manifest[offset..].trim_start().len();
                balanced_literal(manifest, offset, b'[', b']').map(|(raw, _)| {
                    serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| Value::String(raw))
                })
            })
            .unwrap_or(Value::Null);
        out.push(json!({"regex": regex, "flags": flags, "params": params}));
        search = end;
    }
    out
}

fn sveltekit_route_matcher(matchers: &[Value], route: &str) -> Option<Value> {
    matchers.iter().find_map(|matcher| {
        let regex = matcher.get("regex").and_then(Value::as_str)?;
        if regex::Regex::new(regex).ok()?.is_match(route) {
            Some(json!({
                "page": route,
                "regex": regex,
                "params": matcher.get("params").cloned().unwrap_or(Value::Null),
            }))
        } else {
            None
        }
    })
}

fn attach_sveltekit_execution_inputs(
    app: &Path,
    model: &SourceModel,
    inputs: &mut Value,
) -> Result<(), (u8, Value)> {
    let output = app.join(".svelte-kit/output");
    if !output.join("server/manifest.js").is_file() {
        return Ok(());
    }
    let server_entry = output.join("server/index.js");
    let client = output.join("client");
    let matchers = fs::read_to_string(output.join("server/manifest.js"))
        .map(|text| sveltekit_manifest_matchers(&text))
        .unwrap_or_default();
    let mut shells = serde_json::Map::new();
    for screen in &model.screens {
        let Some(route) = screen.route.as_deref() else {
            continue;
        };
        let mut entry = serde_json::Map::new();
        if !server_entry.is_file() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no SvelteKit server entry was emitted at .svelte-kit/output/server/index.js"
                )),
            );
        } else if !client.is_dir() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no SvelteKit client output was emitted at .svelte-kit/output/client"
                )),
            );
        } else {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no prerendered HTML document was emitted by the SvelteKit build"
                )),
            );
            entry.insert(
                "server".into(),
                json!({
                    "buildOutput": ".svelte-kit/output",
                    "entry": ".svelte-kit/output/server/index.js",
                    "dependencyRoots": ["node_modules"],
                    "route": route,
                    "matcher": sveltekit_route_matcher(&matchers, route).unwrap_or(Value::Null),
                }),
            );
        }
        shells.insert(route.to_owned(), Value::Object(entry));
    }
    let Some(execution) = execution_object_mut(inputs) else {
        return Err(failure(
            3,
            "cannot record SvelteKit execution evidence in the default sourceInputs state",
        ));
    };
    execution.insert("artifactRoot".into(), json!(".svelte-kit/output/client"));
    execution.insert("routeShells".into(), Value::Object(shells));
    Ok(())
}

fn projection(model: &SourceModel, mut discovery: Value) -> (Vec<Value>, Value) {
    let nodes: Vec<_> = model
        .screens
        .iter()
        .map(|screen| {
            let mut node = json!({
                "id":screen.id,
                "kind":"screen",
                "label":screen
                    .route
                    .as_ref()
                    .or(screen.route_template.as_ref())
                    .unwrap_or(&screen.name),
                "name":screen.name,
                "component":screen.component,
                "location":screen.location,
                "sourceModel":true,
            });
            if let Some(template) = &screen.route_template {
                node["routeTemplate"] = json!(template);
            }
            if !screen.layout_chain.is_empty() {
                node["layoutChain"] = json!(screen.layout_chain);
            }
            node
        })
        .collect();
    if discovery.is_null() {
        discovery = json!({"kind":"framework-route-inventory"});
    }
    discovery["declared"] = json!(nodes.len());
    discovery["diagnostics"] = json!(model.diagnostics);
    (nodes, discovery)
}

/// Publish a source-model archive for a framework whose router inventory is exposed by
/// generated build evidence or executable route configuration. Unsupported projects return
/// `None`; recognized projects with unavailable or invalid evidence fail explicitly.
pub(crate) fn publish_if_supported(project: &Path) -> Result<Option<Reply>, (u8, Value)> {
    let profile = crate::surface::read_project_profile(project)?;
    let source_selection_only = profile
        .as_object()
        .is_some_and(|fields| fields.keys().all(|key| key == "appRoot"));
    if !source_selection_only {
        return Ok(None);
    }
    let app = match profile["appRoot"].as_str() {
        Some(relative) => {
            let candidate = project.join(relative).canonicalize().map_err(io)?;
            if !candidate.starts_with(project) || !candidate.is_dir() {
                return Err(failure(
                    2,
                    "appRoot must name a directory inside the project",
                ));
            }
            candidate
        }
        None => project.to_path_buf(),
    };
    let Some((model, discovery)) = extract(&app)? else {
        return Ok(None);
    };
    let (nodes, discovery) = projection(&model, discovery);
    let graph = json!({
        "nodes":nodes,
        "edges":[],
        "cells":[],
        "overview":[],
        "screenDiscovery":discovery,
        "sourceModel":"source-model.json",
    });
    let mut report = json!({
        "screenDiscovery":discovery,
        "sourceModel":"source-model.json",
        "browser":null,
        "sourceFiles":model.files.iter().map(|file| &file.path).collect::<Vec<_>>(),
        "cells":[],
        "coverage":crate::coverage::base(&[]),
    });
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    let result = archive::publish(archive::provenance(&app)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        let mut inputs = crate::source_inputs::configured(&app, &model)?;
        if let Some(inputs) = inputs.as_mut() {
            attach_sveltekit_execution_inputs(&app, &model, inputs)?;
            crate::source_inputs::store_archive(
                &out.join(crate::source_inputs::ARCHIVE_FILE),
                inputs,
            )?;
        }
        Ok(report)
    });
    Ok(Some(result))
}

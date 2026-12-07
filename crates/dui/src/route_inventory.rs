//! Browserless framework route-inventory archives. Framework-specific extraction lives in
//! the TypeScript adapter; this shell validates the neutral model and publishes it.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::io::Read as _;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn node_program() -> String {
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            for name in ["node", "node.exe"] {
                let candidate = directory.join(name);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
            }
        }
    }
    "node".into()
}

fn run_bounded(command: &mut Command, timeout: Duration) -> Result<std::process::Output, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut out);
        }
        out
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "framework route inventory timed out after {} ms",
                timeout.as_millis()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(std::process::Output {
        status,
        stdout: stdout_reader.join().unwrap_or_default(),
        stderr: stderr_reader.join().unwrap_or_default(),
    })
}

fn extract(project: &Path) -> Result<Option<(SourceModel, Value)>, (u8, Value)> {
    let work = tempfile::tempdir().map_err(io)?;
    let script = work.path().join("inventory.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
    )
    .map_err(io)?;
    let mut command = Command::new(node_program());
    command
        .arg("--max-old-space-size=512")
        .arg(script)
        .arg(project)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", work.path());
    let output = run_bounded(&mut command, Duration::from_secs(30)).map_err(|e| failure(3, &e))?;
    if !output.status.success() {
        return Err(failure(
            3,
            &format!(
                "framework route inventory failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    let body: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))?;
    if body["status"] == "unsupported" {
        return Ok(None);
    }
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
        Ok(report)
    });
    Ok(Some(result))
}

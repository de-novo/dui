//! Fixtures shared by the unit tests of these modules.

use dui_core::model::ProjectId;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn write_sample_disk_run(
    projects_dir: &Path,
    project_root: &str,
    project_name: &str,
    branch: Option<&str>,
    run_id: &str,
    ts: i64,
) -> PathBuf {
    let pid = ProjectId::from_primary_root_bytes(project_root.as_bytes());
    let project_dir = projects_dir.join(pid.as_str());
    let run_dir = project_dir.join("runs").join(run_id);
    fs::create_dir_all(&run_dir).unwrap();
    fs::write(
        project_dir.join("project.json"),
        json!({"name": project_name}).to_string(),
    )
    .unwrap();
    let mut png = vec![
        0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0, 0, 13,
    ];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&1280u32.to_be_bytes());
    png.extend_from_slice(&720u32.to_be_bytes());
    png.extend_from_slice(run_id.as_bytes());
    fs::write(run_dir.join("screen.png"), &png).unwrap();
    fs::write(
        run_dir.join("snapshot.json"),
        json!({
            "id": run_id,
            "projectId": pid.as_str(),
            "projectName": project_name,
            "projectRoot": project_root,
            "worktree": project_root,
            "app": "",
            "branch": branch,
            "commit": "abcdef123456",
            "dirty": false,
            "timestampMs": ts
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        run_dir.join("report.json"),
        json!({
            "os": "macos",
            "compiler": "7.0.2",
            "cells": [{
                "path": "/",
                "scenario": "default",
                "state": "state-0",
                "width": 1280,
                "planIndex": 0,
                "status": "verified",
                "image": "screen.png",
                "observation": {"path": "/", "width": 1280, "ready": true, "settled": true, "slots": {}, "hits": []}
            }]
        })
        .to_string(),
    )
    .unwrap();
    run_dir
}

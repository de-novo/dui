//! Prepare once, run the explicitly requested browser reference and then
//! exercise only the ordinary, offline product commands in an isolated home.
mod path;
mod viewers;
use super::{COMPONENT, Case, Manifest, Result, digest, fs, json, list, read, write};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

fn output(command: &mut Command) -> Result<String> {
    let data = command.output()?;
    if !data.status.success() {
        return Err(format!(
            "{} failed ({})",
            command.get_program().to_string_lossy(),
            data.status
        )
        .into());
    }
    Ok(String::from_utf8(data.stdout)?.trim().into())
}

pub(super) fn validate(spec: &Manifest, project: &Path) -> Result {
    let revision = output(
        Command::new("git")
            .current_dir(project)
            .args(["rev-parse", "HEAD"]),
    )?;
    if revision != spec.dashboard.revision
        || digest(project.join("pnpm-lock.yaml"))? != spec.dashboard.lock_sha256
        || !project.join("dist/index.html").is_file()
        || !output(
            Command::new("git")
                .current_dir(project)
                .args(["status", "--porcelain"]),
        )?
        .is_empty()
    {
        return Err("expected the clean pinned project, lockfile and built dist directory".into());
    }
    Ok(())
}

fn build(out: &Path) -> Result<PathBuf> {
    let lines = output(Command::new("cargo").args([
        "build",
        "--locked",
        "-p",
        "dui",
        "--message-format=json-render-diagnostics",
    ]))?;
    let executable = lines
        .lines()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .find(|entry| entry["target"]["name"] == "dui" && entry["executable"].is_string())
        .ok_or("missing shipped CLI")?;
    let client = out.join("catalog");
    fs::create_dir(&client)?;
    for file in ["index.html", "catalog.built.css"] {
        fs::copy(
            Path::new("fixtures/state-replay").join(file),
            client.join(file),
        )?;
    }
    output(
        Command::new("node")
            .args([
                "node_modules/typescript/bin/tsc",
                "--ignoreConfig",
                "--target",
                "es2022",
                "--module",
                "esnext",
                "--skipLibCheck",
                "--outDir",
            ])
            .arg(client)
            .arg("fixtures/state-replay/client.ts"),
    )?;
    Ok(PathBuf::from(
        executable["executable"]
            .as_str()
            .ok_or("invalid CLI path")?,
    ))
}

struct Runner<'a> {
    binary: &'a Path,
    home: PathBuf,
    cache: PathBuf,
}

impl Runner<'_> {
    fn cli(&self, action: &str) -> Command {
        let mut cmd = Command::new(self.binary);
        cmd.env("HOME", &self.home)
            .env("DUI_REMOTE_CACHE", &self.cache)
            .args(["--offline", action]);
        cmd
    }

    fn map(&self, root: &Path) -> Result<PathBuf> {
        let value: Value = serde_json::from_str(&output(self.cli("map").arg(root))?)?;
        let archive =
            Path::new(value["output"].as_str().ok_or("missing map output")?).canonicalize()?;
        if !archive.starts_with(&self.home) {
            return Err("project map escaped the isolated archive".into());
        }
        Ok(archive.join("source-model.json"))
    }
}

fn references(out: &Path, dashboard: &Path) -> Result {
    let native = Command::new("cargo")
        .env("DUI_REFERENCE_DIR", out)
        .env("DUI_DASHBOARD_BUILD", dashboard)
        .env("DUI_CATALOG_BUILD", out.join("catalog"))
        .args([
            "test",
            "--locked",
            "-p",
            "dui",
            "--bin",
            "dui",
            "--",
            "--exact",
            "chromium::replay_project_reference",
            "--ignored",
            "--nocapture",
        ])
        .status()?;
    if !native.success()
        || !out.join("reference-390.json").is_file()
        || !out.join("reference-1440.json").is_file()
    {
        return Err("the native browser reference is missing".into());
    }
    Ok(())
}

pub(super) fn artifact_set(build: &Path) -> Result<Value> {
    let mut pending = vec![build.to_path_buf()];
    let mut files = serde_json::Map::new();
    while let Some(directory) = pending.pop() {
        for item in fs::read_dir(directory)? {
            let item = item?;
            let path = item.path();
            let kind = item.file_type()?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                let name = path
                    .strip_prefix(build)?
                    .to_str()
                    .ok_or("invalid built filename")?;
                files.insert(name.to_owned(), json!(digest(&path)?));
            } else {
                return Err("expected ordinary built files".into());
            }
        }
    }
    Ok(Value::Object(files))
}

pub(super) fn record(spec: &Manifest, project: &Path, out: &Path) -> Result {
    let mut viewers = viewers::Viewers::new()?;
    let binary = build(out)?;
    let dashboard = project.join("dist");
    let before = artifact_set(&dashboard)?;
    let client = out.join("catalog");
    write(
        out.join("inputs.json"),
        &json!({
            "specSha256":digest(super::SPEC)?,"viewers":viewers.inputs(),
            "binarySha256":digest(&binary)?, "fixtures":super::proof::fixtures()?,
            "catalog":artifact_set(&client)?,
            "dashboard":before, "revision":spec.dashboard.revision,
            "packageManager":spec.dashboard.package_manager,
            "rust":output(Command::new("rustc").arg("--version"))?,
            "node":output(Command::new("node").arg("--version"))?,
        }),
    )?;
    references(out, &dashboard)?;
    for case in &spec.cases {
        for size in spec.viewports {
            let directory = out.join(case.key(size));
            fs::create_dir(&directory)?;
            let runner = Runner {
                binary: &binary,
                home: directory.join("home"),
                cache: out.join("controlled-cache"),
            };
            fs::create_dir(&runner.home)?;
            let app = if case.tabs() { &dashboard } else { &client };
            let start = Instant::now();
            let source = runner.map(app)?;
            let map_ms = start.elapsed().as_millis();
            let job = path::Job {
                runner: &runner,
                case,
                size,
                app,
                source: &source,
                root: &directory,
            };
            let clean = job.record(map_ms)?;
            viewers.add(&job, &clean)?;
        }
    }
    viewers.finish(&binary, out)?;
    if artifact_set(&dashboard)? != before {
        return Err("the external build changed while recording".into());
    }
    Ok(())
}

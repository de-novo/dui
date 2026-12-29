//! Keep the two captures isolated and give the base CLI both recorded archives.
use super::{isolated, prepare};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufReader, Read, Seek},
    path::{Path, PathBuf},
    process::Command,
};

pub(super) struct Verifier {
    pub binary: PathBuf,
    pub host: PathBuf,
    pub home: PathBuf,
}

struct Captured {
    archive: PathBuf,
    rendered: bool,
}

// Capture output also contains full render trees. Deserialize only fields needed
// for this gate, and send stdout directly to disk instead of a bounded pipe.
#[derive(Deserialize)]
struct Capture {
    output: Option<PathBuf>,
    error: Option<Value>,
    reason: Option<Value>,
    #[serde(default)]
    cells: Vec<Cell>,
}

#[derive(Deserialize)]
struct Cell {
    image: Option<String>,
}

#[derive(Deserialize)]
struct Diagnostics {
    diagnostics: Option<Vec<Value>>,
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let input = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_reader(BufReader::new(input)).map_err(|e| format!("{}: {e}", path.display()))
}

fn explain(error: Option<&Value>, fallback: &str) -> String {
    let message = match error {
        Some(Value::String(message)) => message.to_owned(),
        Some(value) => value.to_string(),
        None => fallback.to_owned(),
    };
    message.chars().take(600).collect()
}

fn verify(capture: Capture, stage: &Path, app: &str, sha: &str) -> Result<Captured, String> {
    let output = capture.output.ok_or("Capture produced no archive")?;
    let archive = output.canonicalize().map_err(|e| e.to_string())?;
    if !archive.starts_with(stage.join(".dui")) {
        return Err("Archive is outside the current capture".into());
    }
    let snapshot: Value = read(&archive.join("snapshot.json"))?;
    let expected = if app == "." { "" } else { app };
    if snapshot["commit"] != sha || snapshot["app"] != expected || snapshot["dirty"] != false {
        return Err("Archive provenance does not match the clean requested app and commit".into());
    }
    let report: Diagnostics = read(&archive.join("report.json"))?;
    if let Some(mut diagnostics) = report.diagnostics
        && !diagnostics.is_empty()
    {
        diagnostics.truncate(20);
        println!(
            "Compiler diagnostics {app} {sha} {}",
            Value::Array(diagnostics)
        );
    }
    let rendered = capture
        .cells
        .iter()
        .any(|c| c.image.as_ref().is_some_and(|s| !s.is_empty()));
    Ok(Captured { archive, rendered })
}

impl Verifier {
    fn capture(&self, root: &Path, app: &str, sha: &str, stage: &Path) -> Result<Captured, String> {
        println!("Capturing {app} at {sha}");
        let project = root.join(app);
        let profile = prepare::prepare(&project, app, stage, &self.host)?;
        let file = stage.join("capture.json");
        let status = isolated(&self.binary, stage)
            .current_dir(root)
            .arg("run")
            .arg(&project)
            .args(profile)
            .stdout(File::create_new(&file).map_err(|e| e.to_string())?)
            .status()
            .map_err(|e| e.to_string())?;
        let payload: Capture = read(&file)?;
        if !matches!(status.code(), Some(0 | 5)) {
            let message = explain(payload.error.or(payload.reason).as_ref(), "no archive");
            let code = status
                .code()
                .map_or_else(|| status.to_string(), |n| n.to_string());
            return Err(format!("Capture at {sha} exited with {code}: {message}"));
        }
        verify(payload, stage, app, sha)
    }

    pub(super) fn pair(
        &self,
        app: &str,
        base: &Path,
        base_sha: &str,
        head: &Path,
        head_sha: &str,
    ) -> Result<(u8, String), String> {
        let stage = |name| {
            tempfile::Builder::new()
                .prefix(name)
                .tempdir_in(&self.home)
                .map_err(|e| e.to_string())
        };
        let left = stage("base-")?;
        let right = stage("head-")?;
        let before = self.capture(base, app, base_sha, left.path())?;
        let after = self.capture(head, app, head_sha, right.path())?;
        if !before.rendered && !after.rendered {
            return Err("Neither commit produced a rendered cell".into());
        }
        let mut command = isolated(&self.binary, &self.home);
        command
            .arg("diff")
            .arg(before.archive)
            .arg(after.archive)
            .arg("--regressions-only");
        let (code, data) = diff(&mut command, &self.home)?;
        let result: Value = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        detail(code, &result, || {
            diff(command.arg("--markdown"), &self.home)
        })
    }
}

fn diff(command: &mut Command, home: &Path) -> Result<(i32, String), String> {
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut out = tempfile::tempfile_in(home).map_err(|e| e.to_string())?;
    let status = command
        .stdout(out.try_clone().map_err(|e| e.to_string())?)
        .status()
        .map_err(|e| e.to_string())?;
    let code = status
        .code()
        .ok_or_else(|| format!("Archive comparison failed: {status}"))?;
    if out.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("Archive comparison exceeded 64 MiB".into());
    }
    out.rewind().map_err(|e| e.to_string())?;
    let mut data = String::new();
    out.take(LIMIT)
        .read_to_string(&mut data)
        .map_err(|e| e.to_string())?;
    Ok((code, data))
}

fn detail(
    code: i32,
    result: &Value,
    markdown: impl FnOnce() -> Result<(i32, String), String>,
) -> Result<(u8, String), String> {
    if !matches!(code, 0 | 2 | 5) || !result["verification"].is_object() {
        let reason = explain(result.get("error"), &code.to_string());
        return Err(format!("Archive comparison failed: {reason}"));
    }
    if code == 5 {
        // A formatter failure cannot undo the regression already established by diff.
        let detail = match markdown() {
            Ok((5, text)) if !text.trim().is_empty() => text.trim().into(),
            _ => "Inconclusive — <code>Error: Unable to format verification regressions</code>"
                .into(),
        };
        return Ok((5, detail));
    }
    let count = |name: &str| {
        result["verification"][name]
            .as_u64()
            .ok_or_else(|| format!("Missing verification count: {name}"))
    };
    Ok((
        code as u8,
        format!(
            "{} regressed cells across {} compared checks. {} base and {} head cells were unmatched.",
            count("regressedCells")?,
            count("comparedChecks")?,
            count("unmatchedBaseCells")?,
            count("unmatchedHeadCells")?,
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::{detail, verify};
    use serde_json::json;
    use std::fs;

    #[test]
    fn the_current_run_needs_the_requested_clean_application() {
        let dir = tempfile::tempdir().expect("home");
        let stage = dir.path().canonicalize().expect("directory");
        let run = stage.join(".dui/run");
        fs::create_dir_all(&run).expect("archive");
        fs::write(run.join("report.json"), r#"{"diagnostics":[]}"#).expect("report");
        let proof = |path: &std::path::Path, app: &str, image: &str| {
            let payload = json!({"output":path, "cells":[{},{"image":image}]});
            verify(
                serde_json::from_value(payload).expect("payload"),
                &stage,
                app,
                "A",
            )
        };
        let save = |snapshot: serde_json::Value| {
            fs::write(run.join("snapshot.json"), snapshot.to_string()).expect("snapshot")
        };
        save(json!({"commit":"A","app":"","dirty":false}));
        assert!(proof(&run, ".", "image.png").expect("root").rendered);
        assert!(!proof(&run, ".", "").expect("unrendered").rendered);
        assert!(proof(&run, "other", "x").is_err());
        assert!(proof(&stage, ".", "x").is_err());
        for snapshot in [
            json!({"commit":"B","app":"","dirty":false}),
            json!({"commit":"A","app":"","dirty":true}),
            json!({"commit":"A","app":""}),
        ] {
            save(snapshot);
            assert!(proof(&run, ".", "x").is_err());
        }
        save(json!({"commit":"A","app":"foo","dirty":false}));
        assert!(proof(&run, "foo", "x").is_ok());
        fs::write(run.join("report.json"), "{").expect("malformed report");
        assert!(proof(&run, "foo", "x").is_err());
    }

    #[test]
    fn failed_formatting_preserves_a_regression_and_counts_are_required() {
        let valid = json!({"verification":{"regressedCells":0,"comparedChecks":12,
            "unmatchedBaseCells":0,"unmatchedHeadCells":1}});
        let unexpected = || panic!("formatter is only for regressions");
        assert_eq!(
            detail(2, &valid, unexpected).expect("partial").1,
            "0 regressed cells across 12 compared checks. 0 base and 1 head cells were unmatched."
        );
        assert!(detail(0, &json!({"verification":{}}), unexpected).is_err());
        assert!(detail(3, &valid, unexpected).is_err());
        assert_eq!(
            detail(5, &valid, || Ok((5, "  evidence\n".into()))).expect("regression"),
            (5, "evidence".into())
        );
        assert_eq!(
            detail(5, &valid, || Err("formatter failed".into()))
                .expect("still a regression")
                .0,
            5
        );
    }
}

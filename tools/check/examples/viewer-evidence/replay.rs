//! Offline evidence for a viewer flow. Never write to the project or its map.
use crate::{
    Result,
    cache::Snapshot,
    causes::{execution_cause, script_blockers},
    files::{self, join, parent, selected_inputs},
    json::{self, Json, obj},
    process::{self, End},
};
use std::{
    env, fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub struct Job {
    pub component: String,
    pub route: String,
    pub locale: String,
    pub width: u64,
    pub height: u64,
    pub time_ms: Option<u64>,
}

impl Job {
    pub fn json(&self) -> Json {
        obj! {
            "component" => self.component.as_str(),
            "route" => self.route.as_str(),
            "locale" => self.locale.as_str(),
            "width" => self.width,
            "height" => self.height,
            "timeMs" => self.time_ms,
        }
    }

    pub fn state(&self) -> String {
        self.time_ms
            .map_or_else(|| "combined".into(), |time| format!("time:{time}"))
    }
}

#[derive(Clone, Copy, Default)]
pub struct Environment<'a> {
    pub stylesheet_cache: Option<&'a Snapshot>,
    pub origin: Option<&'a str>,
    pub inputs: Option<&'a Path>,
    pub asset_prefix: Option<&'a str>,
    pub site_prefix: Option<&'a str>,
}

/// One case to run: the CLI, the archived model, the job and an explicit build.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub binary: &'a Path,
    pub model: &'a Path,
    pub job: &'a Job,
    pub root: Option<&'a Path>,
    pub environment: Environment<'a>,
}

pub fn arguments(request: &Request) -> Vec<String> {
    let Request {
        model,
        job,
        root,
        environment,
        ..
    } = request;
    let path = |path: &Path| path.to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![
        "expand".into(),
        path(model),
        "--component".into(),
        job.component.clone(),
        "--width".into(),
        job.width.to_string(),
        "--height".into(),
        job.height.to_string(),
        "--language".into(),
        job.locale.clone(),
        "--execute".into(),
    ];
    for (name, value) in [
        ("--execute-root", root.map(path)),
        (
            "--execute-site-prefix",
            environment.site_prefix.map(String::from),
        ),
        (
            "--execute-asset-prefix",
            environment.asset_prefix.map(String::from),
        ),
        (
            "--execute-base-url",
            environment
                .origin
                .map(|origin| format!("{origin}{}", job.route)),
        ),
        ("--inputs", environment.inputs.map(path)),
        ("--execute-route", Some(job.route.clone())),
        (
            "--execute-time-ms",
            job.time_ms.map(|time| time.to_string()),
        ),
    ] {
        if let Some(value) = value {
            args.extend([name.into(), value]);
        }
    }
    args
}

/// Expansion can materialize a newly discovered asset beside its model. Give each job
/// private files, including on timeout and parallel replays.
fn isolate(request: &Request, home: &Path) -> Result<Command> {
    let archive = parent(request.model);
    let model = home.join("source-model.json");
    fs::copy(request.model, &model)?;
    for (name, kind) in files::list(archive)? {
        if name != "snapshot.json" && !name.starts_with("asset-") {
            continue;
        }
        if !kind.is_file() {
            return Err("Expected regular archive files".into());
        }
        fs::copy(archive.join(&name), home.join(&name))?;
    }
    let inputs = selected_inputs(request.model, request.environment.inputs);
    let artifact = match request.root {
        Some(root) => root.into(),
        None => {
            // Archived route shells use paths relative to the model directory. Keep the
            // build as the same read-only input used by --execute-root.
            let artifact = join(archive, "browserless-next");
            symlink(&artifact, home.join("browserless-next"))?;
            artifact
        }
    };
    let mut command = Command::new(request.binary);
    command
        .args(arguments(&Request {
            model: &model,
            root: Some(&artifact),
            environment: Environment {
                inputs: inputs.as_deref(),
                ..request.environment
            },
            ..*request
        }))
        .arg("--execution-report")
        .arg(home.join("details.json"))
        .arg("--out")
        .arg(home.join("expanded.json"))
        .args(["--omit-expansion-report", "--omit-static-fallback"])
        .env_clear()
        .env("HOME", home)
        .env("DUI_OFFLINE", "1");
    for name in ["PATH", "RUST_MIN_STACK"] {
        if let Some(value) = env::var_os(name) {
            command.env(name, value);
        }
    }
    if let Some(cache) = request.environment.stylesheet_cache {
        command.env("DUI_REMOTE_CACHE", cache.stage(home)?);
    }
    Ok(command)
}

/// The leading failure code the CLI owns, before any payload.
fn failure_code(reason: &Json) -> Option<&str> {
    let (code, _) = reason.str()?.split_once(':')?;
    let named = !code.is_empty() && code.bytes().all(|c| c.is_ascii_lowercase() || c == b'-');
    named.then_some(code)
}

fn finished(request: &Request, home: &Path, stdout: &[u8], elapsed: Duration) -> Result<Json> {
    let summary = json::parse(stdout)?;
    let execution = &summary["execution"];
    let limit = &execution["resourceLimit"];
    let failure = if limit.is_none() {
        failure_code(&execution["reason"]).into()
    } else {
        limit.clone()
    };
    let evidence = &execution["evidence"];
    let mut out = obj! {
        "job" => request.job.json(),
        "elapsedMs" => milliseconds(elapsed),
        "failure" => failure,
    };
    if execution["status"].is("execution-failed")
        && !limit.truthy()
        && let Some(cause) = execution_cause(&execution["reason"], evidence)
    {
        out.set("executionCause", cause);
        out.set(
            "scriptBlockers",
            script_blockers(cause, &evidence["scriptBlockers"]),
        );
    }
    let expanded = fs::metadata(home.join("expanded.json"));
    let report: PathBuf = home.join("details.json");
    out.extend(obj! {
        "component" => &summary["component"],
        "unknownSheetCount" => &summary["unknownSheetCount"],
        "status" => execution["status"].or(&"unknown".into()),
        "verification" => &execution["verification"]["reason"],
        "expanded" => expanded.is_ok_and(|info| info.len() > 0),
        "details" => if report.exists() { files::read(&report)? } else { Json::Null },
    });
    Ok(out)
}

fn milliseconds(elapsed: Duration) -> f64 {
    (elapsed.as_secs_f64() * 1000.0).round()
}

fn attempt(request: &Request, home: &Path, started: Instant) -> Result<Json> {
    let mut command = isolate(request, home)?;
    let output = process::run(&mut command, Duration::from_secs(120), 64 * 1024 * 1024)?;
    match output.end {
        End::Exited(status) if status.success() => {
            finished(request, home, &output.stdout, started.elapsed())
        }
        End::Exited(_) | End::TooLarge => Ok(stopped(request, started, "failed")),
        End::TimedOut => Ok(stopped(request, started, "timeout")),
    }
}

fn stopped(request: &Request, started: Instant, status: &str) -> Json {
    obj! {
        "job" => request.job.json(),
        "elapsedMs" => milliseconds(started.elapsed()),
        "status" => status,
        "details" => Json::Null,
    }
}

/// A case that cannot run is still a result. Its row names the reason.
pub fn replay(request: &Request) -> Result<Json> {
    let home = tempfile::Builder::new().prefix("dui-viewer-").tempdir()?;
    let started = Instant::now();
    let row = attempt(request, home.path(), started).unwrap_or_else(|error| {
        let missing = error
            .downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::NotFound);
        let status = if missing {
            "missing-dependency"
        } else {
            "failed"
        };
        stopped(request, started, status)
    });
    home.close()?;
    Ok(row)
}

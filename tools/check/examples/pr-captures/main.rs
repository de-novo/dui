//! Compare only fresh captures of the two requested Git revisions.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod capture;
mod host;
#[cfg(test)]
mod policy;
mod prepare;
mod projects;
mod report;
#[path = "../../../../crates/dui/src/universal_web/static_files.rs"]
mod static_files;

#[cfg(test)]
mod tests;

use report::Report;
use std::{
    env,
    ffi::{OsStr, OsString},
    fs::OpenOptions,
    io::Write,
    path::Path,
    process::{Command, ExitCode, Stdio},
};

fn isolated(program: impl AsRef<OsStr>, home: &Path) -> Command {
    let mut child = Command::new(program);
    child.env("HOME", home).stdin(Stdio::null());
    for key in [
        "GITHUB_ENV",
        "GITHUB_PATH",
        "GITHUB_OUTPUT",
        "GITHUB_STATE",
        "GITHUB_STEP_SUMMARY",
    ] {
        child.env_remove(key);
    }
    child
}

fn compare(args: &[OsString]) -> Result<Report, String> {
    let [binary, base, head, base_sha, head_sha] = args else {
        return Err("Expected DUI BASE_DIR HEAD_DIR BASE_SHA HEAD_SHA".into());
    };
    let sha = |value: &OsString| {
        value
            .clone()
            .into_string()
            .map_err(|_| "Invalid Git revision")
    };
    let base_sha = sha(base_sha)?;
    let head_sha = sha(head_sha)?;
    let base = std::path::absolute(base).map_err(|e| e.to_string())?;
    let head = std::path::absolute(head).map_err(|e| e.to_string())?;
    let base_apps = projects::projects(&base, &base_sha)?;
    let head_apps = projects::projects(&head, &head_sha)?;
    let stage = tempfile::Builder::new()
        .prefix("dui-pr-captures-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let verifier = capture::Verifier {
        binary: std::path::absolute(binary).map_err(|e| e.to_string())?,
        host: env::current_exe().map_err(|e| e.to_string())?,
        home: stage.path().canonicalize().map_err(|e| e.to_string())?,
    };
    Ok(report::compare(
        &base_apps,
        &head_apps,
        &base_sha,
        &head_sha,
        |app| {
            println!("Comparing {app}");
            verifier
                .pair(app, &base, &base_sha, &head, &head_sha)
                .map_err(|e| format!("Error: {e}"))
        },
    ))
}

fn publish(report: Report, summary: Option<OsString>, actions: bool) -> u8 {
    println!("{}", report.markdown);
    let mut code = report.code;
    let mut evidence = "job summary";
    if let Some(file) = summary.filter(|s| !s.is_empty())
        && let Err(error) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .and_then(|mut file| file.write_all(report::visible(&report.markdown).as_bytes()))
    {
        eprintln!("Cannot append PR summary: {error}");
        code = code.max(2);
        evidence = "job log";
    }
    if code != 0 && actions {
        println!(
            "::error title=dui PR verification::{}. See the {evidence} for evidence.",
            report::verdict(code)
        );
    }
    code
}

fn run(args: &[OsString]) -> Result<u8, String> {
    if let [flag, copy] = args
        && flag == "--serve"
    {
        let port = env::var("PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or("Expected PORT")?;
        host::serve(Path::new(copy), port)?;
        return Ok(0);
    }
    Ok(publish(
        compare(args).unwrap_or_else(|error| report::failed(&format!("Error: {error}"))),
        env::var_os("GITHUB_STEP_SUMMARY"),
        env::var_os("GITHUB_ACTIONS").is_some_and(|s| !s.is_empty()),
    ))
}

fn main() -> ExitCode {
    match run(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

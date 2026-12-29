//! The complete replays that prove lengths in units no host has (`--metric-lengths`). Each has
//! its own checker; only the one of Compose draws its pictures with the comparison here.
use super::{Result, compose};
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf, absolute},
    process::{Command, ExitCode},
};

const OPTIONS: [&str; 7] = [
    "--metric-lengths",
    "--filter",
    "--host",
    "--proofs",
    "--host-data",
    "--tool",
    "--out",
];

/// An option that is given, and what stands after it unless that is another option.
pub fn given<'a>(args: &'a [OsString], name: &str) -> Option<Option<&'a OsStr>> {
    let at = args.iter().position(|arg| arg == name)?;
    let value = args.get(at + 1).map(OsString::as_os_str);
    Some(value.filter(|value| !value.to_string_lossy().starts_with("--")))
}

pub fn path(args: &[OsString], name: &str, usual: PathBuf) -> Result<PathBuf> {
    match given(args, name) {
        None => Ok(absolute(usual)?),
        Some(Some(value)) => Ok(absolute(value)?),
        Some(None) => Err(format!("expected a path after {name}").into()),
    }
}

/// A folder of its own for one replay, in the one that is asked for.
pub fn fresh(base: &Path, prefix: &str) -> Result<PathBuf> {
    fs::create_dir_all(base)?;
    let folder = tempfile::Builder::new().prefix(prefix).tempdir_in(base)?;
    Ok(folder.keep())
}

/// The file that a run writes its proofs to: the committed one unless another is named.
pub fn proofs(repo: &Path, args: &[OsString]) -> Result<Option<PathBuf>> {
    let committed = || repo.join("adapters/render-gpui/fixtures/platform-verdicts.json");
    let file = given(args, "--proofs").map(|file| file.map_or_else(|| Ok(committed()), absolute));
    Ok(file.transpose()?)
}

pub fn draw_tool(repo: &Path, args: &[OsString]) -> Result<PathBuf> {
    let usual = repo.join("adapters/render-gpui/target/debug/draw-models");
    path(args, "--tool", usual)
}

fn example(repo: &Path, name: &str) -> Command {
    let mut command = Command::new("cargo");
    command
        .args(["run", "--locked", "--quiet", "--manifest-path"])
        .arg(repo.join("tools/check/Cargo.toml"))
        .args(["--example", name, "--"]);
    command
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<ExitCode> {
    let host = match given(args, "--host") {
        None => "flutter-styles",
        Some(host) => host.and_then(OsStr::to_str).ok_or("missing metric host")?,
    };
    if host == "compose-styles" {
        compose::run(repo, args)?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut command = if host.starts_with("flutter-") {
        let mut command = example(repo, "flutter-replay");
        if given(args, "--host").is_none() {
            command.args(["--host", host]);
        }
        command.args(args);
        command
    } else {
        checked(repo, args, host)?
    };
    Ok(if command.status()?.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn checked(repo: &Path, args: &[OsString], host: &str) -> Result<Command> {
    let filter = given(args, "--filter");
    if filter == Some(None) {
        return Err("missing metric picture".into());
    }
    if filter.is_some() && given(args, "--proofs").is_some() {
        return Err("cannot publish a filtered run".into());
    }
    for arg in args.iter().map(|arg| arg.to_string_lossy()) {
        if arg.starts_with("--") && !OPTIONS.contains(&&*arg) {
            return Err(format!("unknown metric option {arg}").into());
        }
    }
    match host {
        "android-lengths" => {
            let mut command = example(repo, "android-controls");
            command.arg("check").args(args);
            Ok(command)
        }
        "appkit-values" | "mac-catalyst-attributed-text" => {
            let out = fresh(
                &path(args, "--out", "target/metric-checks".into())?,
                "proof-",
            )?;
            println!("Metric proof directory {}", out.display());
            let mut command = example(repo, "apple-proofs");
            command
                .args(["metrics", host])
                .arg(out)
                .arg(draw_tool(repo, args)?)
                .arg(filter.flatten().unwrap_or_default())
                .arg(proofs(repo, args)?.unwrap_or_default())
                .arg("node")
                .args(given(args, "--host-data").map(|_| "--host-data"));
            Ok(command)
        }
        _ => Err(format!("unknown metric host {host}").into()),
    }
}

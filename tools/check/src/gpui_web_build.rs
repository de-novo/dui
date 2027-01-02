//! Build the GPUI WebAssembly viewer and record its build metrics.

use crate::Result;
use flate2::{Compression, write::GzEncoder};
use serde::Serialize;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    time::Instant,
};

const TRUNK: &str = "0.22.2";
const WASM_BINDGEN: &str = "0.2.130";
const BUILD_ARGS: &[&str] = &[
    "build",
    "--release",
    "--locked",
    "--cargo-profile",
    "release-wasm",
    "--public-url",
    "./",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    command: String,
    elapsed_seconds: serde_json::Number,
    wasm: Wasm,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wasm {
    file: PathBuf,
    bytes: usize,
    gzip_bytes: usize,
}

struct ToolOutput {
    status: i32,
    stdout: String,
    stderr: String,
}

fn invoke(root: &Path, command: &str, args: &[&str]) -> ToolOutput {
    match Command::new(command)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
    {
        Ok(output) => ToolOutput {
            status: output.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        Err(error) => ToolOutput {
            status: 1,
            stdout: String::new(),
            stderr: error.to_string(),
        },
    }
}

fn check_tools(root: &Path) {
    let trunk = invoke(root, "trunk", &["--version"]);
    let version = trunk.stdout.trim();
    if trunk.status != 0 || version.split_whitespace().last() != Some(TRUNK) {
        let found = if version.is_empty() {
            trunk.stderr.trim()
        } else {
            version
        };
        eprintln!("trunk {TRUNK} is required; found: {found}");
        eprintln!("install with: cargo install trunk --version {TRUNK} --locked");
        process::exit(2);
    }

    let bindgen = invoke(root, "wasm-bindgen", &["--version"]);
    let version = bindgen.stdout.trim();
    if bindgen.status == 0 && version.split_whitespace().last() != Some(WASM_BINDGEN) {
        eprintln!("wasm-bindgen {WASM_BINDGEN} is required; found: {version}");
        process::exit(2);
    }
}

fn gzip(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(9));
    encoder.write_all(bytes)?;
    encoder.finish()
}

fn elapsed_number(seconds: f64) -> Result<serde_json::Number> {
    let rounded = format!("{seconds:.2}");
    let decimal = rounded.trim_end_matches('0').trim_end_matches('.');
    Ok(decimal.parse()?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Output {
    Report,
    Pages,
    Viewer,
}

fn options(args: &[String], cargo_offline: Option<&str>) -> Result<(Output, Vec<&'static str>)> {
    let mut output = Output::Report;
    let mut offline = false;
    for arg in args {
        match arg.as_str() {
            "--pages" if output == Output::Report => output = Output::Pages,
            "--viewer" if output == Output::Report => output = Output::Viewer,
            "--offline" if !offline => offline = true,
            _ => return Err("usage: gpui-web-build [--pages | --viewer] [--offline]".into()),
        }
    }
    let mut flags = BUILD_ARGS.to_vec();
    if offline || cargo_offline == Some("true") {
        flags.push("--offline");
    }
    Ok((output, flags))
}

mod assets;
mod prepare;
mod wasm;
use assets::viewer;

#[cfg(test)]
mod sample;

fn publish(root: &Path, stage: &Path, output: Output, flags: &[&str], elapsed: f64) -> Result {
    let fresh = stage.join("web");
    let (name, bytes) = viewer(&fresh)?;
    if output == Output::Pages {
        let checkout = root
            .parent()
            .and_then(Path::parent)
            .ok_or("missing repository root")?;
        let site = checkout.join("site");
        if !site.symlink_metadata()?.is_dir() {
            return Err("expected the repository site directory".into());
        }
        return install(stage, &site.join("demo"), None);
    }
    let dist = root.join("target/web");
    if output == Output::Viewer {
        return install(stage, &dist, None);
    }
    let report = Report {
        command: format!(
            "trunk {} (trunk {TRUNK}, wasm-bindgen {WASM_BINDGEN}, wasm-opt version_131)",
            flags.join(" ")
        ),
        elapsed_seconds: elapsed_number(elapsed)?,
        wasm: Wasm {
            file: dist.join(name),
            bytes: bytes.len(),
            gzip_bytes: gzip(&bytes)?.len(),
        },
    };
    let evidence = root.join("evidence/web-build.json");
    fs::create_dir_all(root.join("evidence"))?;
    let pending = stage.join("report.json");
    let mut pretty = serde_json::to_vec_pretty(&report)?;
    pretty.push(b'\n');
    fs::write(&pending, pretty)?;
    install(stage, &dist, Some(&evidence))?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}

fn install(stage: &Path, dist: &Path, evidence: Option<&Path>) -> Result {
    let fresh = stage.join("web");
    let previous = stage.join("previous");
    let had_viewer = match dist.symlink_metadata() {
        Ok(meta) if meta.is_dir() => true,
        Ok(_) => return Err(format!("expected viewer directory {}", dist.display()).into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    if had_viewer {
        fs::rename(dist, &previous)?;
    }
    let install = fs::rename(&fresh, dist).and_then(|()| {
        let Some(evidence) = evidence else {
            return Ok(());
        };
        fs::rename(stage.join("report.json"), evidence).or_else(|error| {
            fs::rename(dist, &fresh)?;
            Err(error)
        })
    });
    if let Err(error) = install {
        if had_viewer {
            fs::rename(&previous, dist).map_err(|restore| {
                format!(
                    "install failed ({error}), restore failed ({restore}), previous viewer at {}",
                    previous.display()
                )
            })?;
        }
        return Err(error.into());
    }
    Ok(())
}

pub(crate) fn run(args: &[String]) -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../adapters/render-gpui")
        .canonicalize()?;
    if let [flag, directory] = args
        && flag == "--prepare-viewer"
    {
        return prepare::tools(&root, Path::new(directory));
    }
    run_at(&root, args)
}

fn run_at(root: &Path, args: &[String]) -> Result {
    let (output, flags) = options(args, std::env::var("CARGO_NET_OFFLINE").ok().as_deref())?;
    let started = Instant::now();
    check_tools(root);
    let stage = root.join(format!("target/.web-build-{}", process::id()));
    fs::create_dir_all(root.join("target"))?;
    fs::create_dir(&stage)?;
    let mut cmd = Command::new("trunk");
    cmd.current_dir(root)
        .args(&flags)
        .arg("--dist")
        .arg(stage.join("web"))
        .stdin(Stdio::null());
    if flags.contains(&"--offline") {
        cmd.env("CARGO_NET_OFFLINE", "true");
    }
    let mut failed_status = None;
    let result = match cmd.status() {
        Ok(status) if status.success() => publish(
            root,
            &stage,
            output,
            &flags,
            started.elapsed().as_secs_f64(),
        ),
        Ok(status) => {
            failed_status = Some(status.code().unwrap_or(1));
            Err(format!("trunk build failed: {status}").into())
        }
        Err(error) => Err(format!("cannot run trunk build: {error}").into()),
    };
    if (result.is_ok() || !stage.join("previous").exists())
        && let Err(error) = fs::remove_dir_all(&stage)
    {
        eprintln!("cannot clean {}: {error}", stage.display());
    }
    if let Some(code) = failed_status {
        process::exit(code);
    }
    result
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod cli_tests;

//! Check real GPUI Kit rendering and live editing through the shared CLI contract.
//! Needs a machine that can draw GPUI offscreen. No browser is started.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod capture;
mod live;
#[cfg(test)]
mod tests;

use serde_json::Value;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T = ()> = std::result::Result<T, Error>;

const USAGE: &str = "usage: gpui-kit capture|live [DUI]";

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

/// The CLI under test.
trait Dui {
    fn call(&self, args: &[&str], env: &[(&str, &str)], input: &str) -> Result<Output>;

    /// Run a command that prints one JSON document, whatever its exit code.
    fn json(&self, args: &[&str], env: &[(&str, &str)]) -> Result<(i32, Value)> {
        let output = self.call(args, env, "")?;
        let text = output.stdout.trim();
        let name = args.join(" ");
        ensure(!text.is_empty(), || {
            format!("Empty stdout for {name}: {}", output.stderr)
        })?;
        let body = serde_json::from_str(text).map_err(|error| format!("{name}: {error}"))?;
        Ok((output.code, body))
    }
}

/// The built CLI with a home of its own. It still builds the fixture with the caller's
/// Rust toolchain and package cache.
struct Cli {
    binary: PathBuf,
    env: Vec<(&'static str, PathBuf)>,
}

impl Cli {
    /// `known` says which variables the caller already sets.
    fn new(binary: PathBuf, home: PathBuf, known: impl Fn(&str) -> bool) -> Self {
        let mut env = vec![("HOME", home)];
        if let Some(user) = env::home_dir() {
            for (name, folder) in [("RUSTUP_HOME", ".rustup"), ("CARGO_HOME", ".cargo")] {
                if !known(name) {
                    env.push((name, user.join(folder)));
                }
            }
        }
        Self { binary, env }
    }
}

impl Dui for Cli {
    fn call(&self, args: &[&str], env: &[(&str, &str)], input: &str) -> Result<Output> {
        let mut child = Command::new(&self.binary)
            .args(args)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{}: {error}", self.binary.display()))?;
        if let Some(mut stdin) = child.stdin.take() {
            // A command that reads no input may end first. Its result says what happened.
            let _ = stdin.write_all(input.as_bytes());
        }
        let output = child.wait_with_output()?;
        Ok(Output {
            code: output.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> Result {
    if condition {
        Ok(())
    } else {
        Err(message().into())
    }
}

/// `path` names nested fields, separated by dots.
fn field<'a>(value: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(value, |value, name| {
        name.parse::<usize>()
            .map_or_else(|_| &value[name], |index| &value[index])
    })
}

/// Numbers compare by value, so 1 and 1.0 are the same.
fn expect(value: &Value, path: &str, expected: impl Into<Value>) -> Result {
    let (found, expected) = (field(value, path), expected.into());
    let same = found == &expected
        || matches!((found.as_f64(), expected.as_f64()), (Some(a), Some(b)) if a == b);
    ensure(same, || {
        format!("Expected {path} to be {expected}, got {found} in {value}")
    })
}

fn text<'a>(value: &'a Value, path: &str) -> Result<&'a str> {
    let found = field(value, path).as_str().filter(|text| !text.is_empty());
    found.ok_or_else(|| format!("Expected text in {path}: {value}").into())
}

fn list<'a>(value: &'a Value, path: &str) -> Result<&'a [Value]> {
    let found = field(value, path).as_array();
    let found = found.ok_or_else(|| format!("Expected a list in {path}: {value}"))?;
    Ok(found)
}

fn png(path: &Path) -> Result {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    ensure(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), || {
        format!("Not a PNG: {}", path.display())
    })
}

fn fixture() -> Result<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gpui-kit");
    Ok(path.canonicalize()?)
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| "Expected a UTF-8 path".into())
}

/// Beside the running example, wherever Cargo builds.
fn built() -> Result<PathBuf> {
    let example = env::current_exe()?;
    let folder = example.ancestors().nth(2).ok_or("Expected a Cargo path")?;
    Ok(folder.join(format!("dui{}", env::consts::EXE_SUFFIX)))
}

fn run(args: &[String]) -> Result<Value> {
    let (name, binary) = match args {
        [name] => (name, built()?),
        [name, binary] => (name, std::path::absolute(binary)?),
        _ => return Err(USAGE.into()),
    };
    let check = match name.as_str() {
        "capture" => capture::check,
        "live" => live::check,
        _ => return Err(USAGE.into()),
    };
    let stage = tempfile::Builder::new().prefix("dui-gpui-").tempdir()?;
    let known = |name: &str| env::var_os(name).is_some();
    let cli = Cli::new(binary, stage.path().join("home"), known);
    let summary = check(&cli, &fixture()?)?;
    stage.close()?;
    Ok(summary)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

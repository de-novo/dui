//! Real CLI cache and recheck regressions with isolated projects and archives.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
mod cache;
mod recheck;
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Case {
    binary: PathBuf,
    dir: tempfile::TempDir,
    home: PathBuf,
}
fn path(p: &Path) -> &str {
    p.to_str().expect("UTF-8 fixture directory")
}
fn string(v: &Value) -> &str {
    v.as_str().expect("string field")
}
fn array(v: &Value) -> &[Value] {
    v.as_array().expect("array field")
}
impl Case {
    fn run(
        &self,
        cwd: &Path,
        args: &[&str],
        code: i32,
        extra: &[(&str, &str)],
        input: Option<Value>,
    ) -> Result<Value> {
        let mut child = Command::new(&self.binary)
            .current_dir(cwd)
            .args(args)
            .env("HOME", &self.home)
            .envs(extra.iter().copied())
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(msg) = input {
            writeln!(child.stdin.take().ok_or("command stdin")?, "{msg}")?;
        }
        let out = child.wait_with_output()?;
        if out.status.code() != Some(code) {
            return Err(format!(
                "{args:?} expected exit {code}, received {}\n{}\n{}",
                out.status,
                String::from_utf8_lossy(&out.stderr),
                String::from_utf8_lossy(&out.stdout)
            )
            .into());
        }
        Ok(serde_json::from_slice(&out.stdout)?)
    }
}
fn main() -> Result {
    let mut args = env::args_os().skip(1);
    let name = args.next().ok_or("expected cache or recheck")?;
    let binary = match args.next().or_else(|| env::var_os("DUI_BIN")) {
        Some(p) => PathBuf::from(p),
        None => env::current_exe()?
            .parent()
            .and_then(Path::parent)
            .ok_or("expected Cargo example")?
            .join(format!("dui{}", env::consts::EXE_SUFFIX)),
    }
    .canonicalize()?;
    let dir = tempfile::tempdir()?;
    let home = dir.path().join("home");
    let case = Case { binary, dir, home };
    match name.to_str() {
        Some("cache") => cache::check(&case),
        Some("recheck") => recheck::check(&case),
        _ => Err(format!("unknown check {name:?}").into()),
    }
}

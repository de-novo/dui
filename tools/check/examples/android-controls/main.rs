//! Opt-in Android layoutlib and GPUI verification. Run from the repository root.
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Inputs = BTreeMap<String, (V, String)>;
type Docs = BTreeMap<String, V>;
type Screen = (u32, u32, u32);
const GPUI: &str = "adapters/render-gpui";
const RES: &str = "scripts/platforms/android-host/app/res";
const ARCHIVE: &str = ".github/pr-evidence/android-lengths";
const LEDGER: &str = "adapters/render-gpui/fixtures/platform-verdicts.json";
const UNITS: [&str; 10] = [
    "ch", "ex", "cap", "ic", "lh", "rch", "rex", "rcap", "ric", "rlh",
];
const WINDOWS: [Screen; 4] = [(390, 844, 1), (390, 844, 2), (1440, 920, 1), (1440, 920, 2)];
macro_rules! ensure {
    ($ok:expr, $($arg:tt)+) => {
        if !($ok) {
            return Err(format!($($arg)+).into());
        }
    };
}
mod ledger;
mod lengths;
mod model;
mod placement;
mod registration;
mod render;
mod resources;
mod shapes;
mod sizing;
mod tables;
#[cfg(test)]
mod tests;
mod variants;
mod wire;
use model::*;
use render::*;
use resources::*;
use variants::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn key((w, h, z): Screen) -> String {
    format!("{w}x{h}/{z}")
}

fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn exclusive(path: &Path, data: &[u8]) -> Result<()> {
    fs::File::create_new(path)?.write_all(data)?;
    Ok(())
}

fn read(path: impl AsRef<Path>) -> Result<V> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn save(path: impl AsRef<Path>, v: &impl serde::Serialize) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(v)?))?;
    Ok(())
}

fn list(v: &V) -> Result<&Vec<V>> {
    v.as_array().ok_or_else(|| "expected array".into())
}

fn word(v: &V) -> Result<&str> {
    v.as_str().ok_or_else(|| "expected string".into())
}

fn number(v: &V) -> Result<f64> {
    v.as_f64().ok_or_else(|| "expected number".into())
}

fn numeric(n: f64) -> V {
    if n.fract() == 0.0 && n.abs() < 9007199254740992.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

fn positive(v: &V) -> Result<f64> {
    let n = number(v)?;
    if n <= 0. {
        return Err("expected positive number".into());
    }
    Ok(n)
}

fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.status()?;
    ensure!(
        status.success(),
        "{:?} exited with {status}",
        cmd.get_program()
    );
    Ok(())
}

fn platform() -> PathBuf {
    env::var_os("DUI_ANDROID_HOST")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/android-host"))
}

fn capture(out: &Path, mode: &str) -> Result<()> {
    let java =
        PathBuf::from(env::var_os("JAVA_HOME").ok_or("JAVA_HOME must name a JDK 21")?).join("bin");
    let res = out.join("res");
    match mode {
        "lengths-host" => lengths()?.write(&res)?,
        "sizing-host" => sizing()?.write(&res)?,
        "placement-host" => placement::controls::write(&res)?,
        "shapes-host" | "shapes-reset-host" => shapes::resources(out, mode == "shapes-reset-host")?,
        _ => return Err("unknown Android capture".into()),
    }
    let files = |dir: PathBuf| -> Result<Vec<PathBuf>> {
        let mut paths = fs::read_dir(dir)?
            .map(|r| r.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        paths.sort();
        Ok(paths)
    };
    let mut jars = files(platform().join("jars"))?;
    jars.retain(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            n.ends_with(".jar") && !n.contains("-resources-") && !n.contains("-runtime-")
        })
    });
    let classes = tempfile::tempdir()?;
    run(Command::new(java.join("javac"))
        .args(["-nowarn", "-XDsuppressNotes", "-d"])
        .arg(classes.path())
        .arg("-cp")
        .arg(env::join_paths(&jars)?)
        .args(files(
            root().join("scripts/platforms/android-host/src/dui/host"),
        )?))?;
    jars.insert(0, classes.path().into());
    let mut cmd = Command::new(java.join("java"));
    cmd.args(["-Djava.awt.headless=true", "-Xmx2g", "-cp"])
        .arg(env::join_paths(jars)?)
        .arg("dui.host.LengthWindows")
        .arg(platform().join("platform"))
        .arg(res)
        .arg(out.join("sdk"));
    if mode.starts_with("shapes-") {
        cmd.arg("--shapes");
    } else if mode == "sizing-host" {
        cmd.arg("--metrics");
    }
    run(&mut cmd)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let usage = "expected check [options], registration, lengths-host|sizing-host OUT, \
        direct SOURCE OUT [ORIGINALS], replay SOURCE OUT, compare|steps|dashes|positions DIR, \
        tables DIR OUT or reuse SAVED FRESH";
    if args.first().is_some_and(|mode| mode == "check") {
        return lengths::check(&args[1..]);
    }
    let mut renderer = Renderer::default();
    let args = match args.as_slice() {
        [args @ .., flag, tool] if flag == "--tool" => {
            renderer.tool = Some(std::path::absolute(tool)?);
            args
        }
        args => args,
    };
    match args {
        [mode] if mode == "registration" => registration::audit(),
        [mode, out] if mode.ends_with("-host") => capture(&std::path::absolute(out)?, mode),
        [mode, dir] if mode.starts_with("shapes-") => shapes::run(mode, Path::new(dir), &renderer),
        [mode, dir] if mode.starts_with("placement-") => {
            placement::run(mode, Path::new(dir), &renderer)
        }
        [mode, source, out, extra @ ..] if mode == "direct" && extra.len() <= 1 => {
            lengths::direct(
                &renderer,
                Path::new(source),
                Path::new(out),
                extra.first().map(Path::new),
            )?;
            Ok(())
        }
        [mode, source, out] if mode == "replay" => {
            let rows = read(Path::new(out).join("direct.json"))?;
            lengths::replay(&renderer, Path::new(source), Path::new(out), list(&rows)?)?;
            Ok(())
        }
        [mode, dir] if matches!(mode.as_str(), "compare" | "steps" | "dashes" | "positions") => {
            sizing::measure(&renderer, mode, Path::new(dir))
        }
        [mode, dir, out] if mode == "tables" => tables::write(Path::new(dir), Path::new(out)),
        [mode, saved, fresh] if mode == "reuse" => {
            sizing::reuse(Path::new(saved), Path::new(fresh))
        }
        _ => Err(usage.into()),
    }
}

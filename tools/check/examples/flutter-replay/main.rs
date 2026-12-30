//! Explicit SDK replay only. Draw from converted facts, never SDK pixels or geometry.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
macro_rules! require {
    ($test:expr,$msg:expr) => {{
        let passed = $test;
        if !passed {
            return Err(($msg).into());
        }
    }};
}
mod blend;
mod caret;
mod focus;
mod ledger;
mod lengths;
mod metrics;
mod model;
mod output;
mod pixels;
mod probes;
mod struts;
#[cfg(test)]
mod tests;
use metrics::*;
use model::*;
use pixels::*;
const SIZES: [(usize, usize); 2] = [(390, 844), (1440, 920)];
#[derive(Clone, Copy)]
struct View {
    w: usize,
    h: usize,
    z: usize,
}
fn views() -> impl Iterator<Item = View> {
    SIZES
        .into_iter()
        .flat_map(|(w, h)| [1, 2].map(|z| View { w, h, z }))
}
impl View {
    fn size(self) -> String {
        format!("{}x{}", self.w, self.h)
    }
    fn key(self) -> PathBuf {
        PathBuf::from(self.size()).join(self.z.to_string())
    }
    fn image(self, path: PathBuf) -> Result<Image> {
        let image = png(&path)?;
        require!(
            (image.w, image.h) == (self.w * self.z, self.h * self.z),
            format!("wrong dimensions {}", path.display())
        );
        Ok(image)
    }
}
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn archive(name: &str) -> PathBuf {
    root().join(".github/pr-evidence").join(name)
}
fn read(path: impl AsRef<Path>) -> Result<V> {
    let path = path.as_ref();
    serde_json::from_slice(&fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
        .map_err(|e| format!("{}: {e}", path.display()).into())
}
fn save(path: impl AsRef<Path>, data: &V) -> Result {
    fs::write(path, format!("{data:#}\n"))?;
    Ok(())
}
fn digest(path: impl AsRef<Path>) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
fn arr(v: &V) -> Result<&[V]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "expected array".into())
}
fn string(v: &V) -> Result<&str> {
    v.as_str().ok_or_else(|| "expected string".into())
}
fn number(v: &V) -> Result<f64> {
    v.as_f64().ok_or_else(|| "expected number".into())
}
fn single<'a>(mut items: impl Iterator<Item = &'a V>, msg: &str) -> Result<&'a V> {
    let v = items.next().ok_or_else(|| msg.to_owned())?;
    require!(items.next().is_none(), msg.to_owned());
    Ok(v)
}
fn file(dir: &Path, name: &str, ext: &str) -> PathBuf {
    dir.join(format!("{name}.{ext}"))
}
fn report(dir: &Path, name: &str) -> Result<V> {
    read(file(dir, name, "png.json"))
}
struct Run {
    source: PathBuf,
    out: PathBuf,
    tool: PathBuf,
    fonts: PathBuf,
    proofs: Option<PathBuf>,
    filter: Option<String>,
}
impl Run {
    fn draw(&self, list: PathBuf, jobs: Vec<String>) -> Result {
        require!(!jobs.is_empty(), "no drawing jobs");
        fs::write(&list, jobs.join("\n") + "\n")?;
        let status = Command::new(&self.tool)
            .arg(&list)
            .env("DUI_DRAW_FONTS", &self.fonts)
            .env("DUI_DRAW_BOXES", "1")
            .env("DUI_DRAW_FONT_UNITS", "1")
            .status()?;
        require!(
            status.success(),
            format!("draw failed for {}", list.display())
        );
        Ok(())
    }
}
fn job(input: &Path, png: &Path, v: View, font: usize) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{font}",
        input.display(),
        png.display(),
        v.w,
        v.h,
        v.z
    )
}
fn expand(pairs: Vec<PathBuf>, prior: Option<&Path>) -> Result {
    let mut cmd = Command::new(root().join("target/debug/examples/expand_controls"));
    if let Some(old) = prior {
        cmd.arg("--looks").arg(old);
    }
    require!(
        cmd.args(pairs).status()?.success(),
        "expand_controls failed"
    );
    Ok(())
}
fn main() -> Result {
    let args: Vec<_> = env::args().skip(1).collect();
    if let Some(mode @ ("strut-models" | "strut-verify")) = args.first().map(String::as_str) {
        return struts::run(mode, &args[1..]);
    }
    let opt = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .map(|i| args.get(i + 1).filter(|s| !s.starts_with("--")))
    };
    let path = |k: &str, default: PathBuf| -> Result<PathBuf> {
        match opt(k) {
            None => Ok(default),
            Some(Some(s)) => Ok(std::path::absolute(s)?),
            Some(None) => Err(format!("expected a path after {k}").into()),
        }
    };
    let tool = path(
        "--tool",
        root().join("adapters/render-gpui/target/debug/draw-models"),
    )?;
    let fonts = root().join("adapters/render-gpui/fonts");
    if let Some(host) = opt("--host").flatten() {
        if host == "flutter-layers" {
            return blend::run(&args, tool);
        }
        for flag in args.iter().filter(|arg| arg.starts_with("--")) {
            require!(
                matches!(
                    flag.as_str(),
                    "--metric-lengths"
                        | "--filter"
                        | "--host"
                        | "--proofs"
                        | "--host-data"
                        | "--tool"
                        | "--out"
                ),
                format!("unknown metric option {flag}")
            );
        }
        let (folder, default, out) = match host.as_str() {
            "flutter-styles" => ("flutter-metric-lengths", "", "target/metric-checks"),
            "flutter-caret" => ("flutter-caret-proof", "sdk", "target/flutter-caret"),
            "flutter-focus" => ("flutter-focus-controls", "", "target/focus-checks"),
            _ => return Err("unknown Flutter host".into()),
        };
        let filter = match opt("--filter") {
            Some(Some(f)) => Some(f.clone()),
            Some(None) => return Err("missing metric picture".into()),
            None => None,
        };
        let proofs =
            opt("--proofs").map(|p| p.map(PathBuf::from).unwrap_or_else(ledger::proofs_path));
        require!(
            filter.is_none() || proofs.is_none(),
            "cannot publish a filtered run"
        );
        let source = path("--host-data", archive(folder).join(default))?;
        let base = path("--out", out.into())?;
        fs::create_dir_all(&base)?;
        let out = tempfile::Builder::new()
            .prefix("proof-")
            .tempdir_in(base)?
            .keep();
        println!("{host} proof directory {}", out.display());
        let run = Run {
            source,
            out,
            tool,
            fonts,
            proofs,
            filter,
        };
        if host == "flutter-styles" {
            return lengths::run(&run);
        }
        return ledger::replay(host, &run);
    }
    let [mode, input, output, rest @ ..] = args.as_slice() else {
        return Err(
            "expected compare|editable|other|corners|layers SDK output folder [previous looks]"
                .into(),
        );
    };
    let run = Run {
        source: std::path::absolute(input)?,
        out: std::path::absolute(output)?,
        tool,
        fonts: env::var_os("DUI_DRAW_FONTS")
            .map(PathBuf::from)
            .unwrap_or(fonts),
        proofs: None,
        filter: None,
    };
    match mode.as_str() {
        "compare" => caret::compare(
            &run,
            Path::new(rest.first().ok_or("expected previous looks")?),
        ),
        "editable" => probes::editable(&run),
        "other" => probes::other(&run),
        "corners" => probes::corners(&run),
        "layers" => probes::layers(&run),
        _ => Err("unknown Flutter replay".into()),
    }
}

#[path = "../gpui-pictures/platform/shared.rs"]
pub mod platform;

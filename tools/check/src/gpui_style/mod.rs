//! Evidence for one value from the official GPUI Style host. Recording needs
//! a Linux or macOS GPU. Column and matrix checks only read the recorded artifacts.
mod binding;
mod pixels;
mod record;

use crate::Result;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

pub const HOST: &str = "gpui-style";
pub const CELL: &str = "style.foregroundLayers=border";
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Platform {
    Linux,
    MacOS,
}

impl Platform {
    pub(crate) fn source(self) -> String {
        let os = match self {
            Self::Linux => "Linux",
            Self::MacOS => "macOS",
        };
        format!("GPUI 0.3.0 Style on {os} at 1x, 390x844 and 1440x920")
    }
}

pub const FINDING: &str = "shown in overlap (frame above child, below later sibling)";
pub const FIXTURE: &str = "rules/controls/measured/gpui-style.v1.json";
const ARCHIVE: &str = "rules/controls/measured/gpui-style";
const TOOL: &str = "adapters/render-gpui/tools/draw-models";
const SIZES: [(usize, usize); 2] = [(390, 844), (1440, 920)];

type Hashes = BTreeMap<String, String>;
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn inputs() -> Result<Hashes> {
    let mut hashes = Hashes::new();
    for name in ["main", "scene", "overlap", "native", "model", "score"] {
        let file = format!("{TOOL}/examples/gpui-style/{name}.rs");
        hashes.insert(file.clone(), digest(&fs::read(file)?));
    }
    for file in [
        format!("{TOOL}/Cargo.lock"),
        format!("{TOOL}/src/main.rs"),
        "adapters/render-gpui/src/shared/foreground.rs".into(),
        "adapters/render-gpui/src/shared/box_paint.rs".into(),
        "adapters/render-gpui/src/paint_order.rs".into(),
    ] {
        hashes.insert(file.clone(), digest(&fs::read(file)?));
    }
    let rules: Value = serde_json::from_slice(&fs::read("rules/input/native.v1.json")?)?;
    let gpui: Vec<_> = rules["entries"]
        .as_array()
        .ok_or("missing native rules")?
        .iter()
        .filter(|r| {
            r["input"]
                .as_str()
                .is_some_and(|s| s.starts_with("GPUI/Style."))
        })
        .collect();
    if !gpui.iter().any(|r| {
        r["input"] == "GPUI/Style.border_widths"
            && r["writes"].as_array().is_some_and(|writes| {
                writes.iter().any(|w| {
                    w["property"] == "foregroundLayers"
                        && w["kind"] == "constant"
                        && w["constant"] == "border"
                })
            })
    }) {
        return Err("GPUI Style no longer maps border widths to foreground order".into());
    }
    hashes.insert("GPUI/Style.*".into(), digest(&serde_json::to_vec(&gpui)?));
    Ok(hashes)
}

#[derive(Default)]
struct Archive {
    hashes: Hashes,
    counts: BTreeMap<String, Value>,
}
impl Archive {
    fn read(&mut self, root: &Path, path: &str) -> Result<Vec<u8>> {
        let file = root.join(path);
        let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.hashes.insert(path.into(), digest(&bytes));
        Ok(bytes)
    }
    fn suite(&mut self, root: &Path, folder: &str, expected: usize) -> Result {
        let bytes = self.read(root, &format!("{folder}/scores.tsv"))?;
        let mut rows = BTreeMap::new();
        let mut layout = 0;
        let mut lines = std::str::from_utf8(&bytes)?.lines();
        if lines.next()
            != Some(concat!(
                "case\tissues\tlayoutChanged\tprepaintChanged\trgb\talpha\trgbOver2\t",
                "alphaOver2\tmaxRGB\tmaxAlpha\tnativeEffect\tduiEffect"
            ))
        {
            return Err(format!("unexpected GPUI score columns in {folder}").into());
        }
        for line in lines {
            let (name, counts) = line.split_once('\t').ok_or("bad score row")?;
            let numbers = counts
                .split('\t')
                .map(str::parse::<usize>)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let [
                issues,
                pre,
                snapped,
                _,
                _,
                rgb,
                alpha,
                max_rgb,
                max_alpha,
                native,
                model,
            ] = numbers[..]
            else {
                return Err("incomplete GPUI Style score".into());
            };
            if issues != 0
                || snapped != 0
                || rgb != 0
                || alpha != 0
                || max_rgb > 2
                || max_alpha > 2
                || (name == "base" && (native != 0 || model != 0))
                || (name != "base" && (!name.starts_with("omit-") || native == 0 || model == 0))
                || rows.insert(name, pre).is_some()
            {
                return Err(format!("{folder}: bad comparison {line}").into());
            }
            layout += pre;
        }
        let required: &[&str] = if folder.starts_with("ordinary/") {
            &[
                "base",
                "omit-reverse-border_widths",
                "omit-reverse-border_color",
            ]
        } else {
            &[
                "base",
                "omit-frame-border_widths",
                "omit-frame-border_color",
                "omit-later-background",
            ]
        };
        if rows.len() != expected || required.iter().any(|name| !rows.contains_key(name)) {
            return Err(format!("{folder}: expected base and {} removals", expected - 1).into());
        }
        self.counts.insert(
            folder.into(),
            json!({"pairs":expected,"preSnapBoxesChanged":layout,"prepaintBoxesChanged":0}),
        );
        Ok(())
    }

    fn scene(&mut self, root: &Path, suite: &str, w: usize, h: usize) -> Result {
        let dir = format!("{suite}/{w}x{h}");
        let mut read = |path: &str| self.read(root, &format!("{dir}/{path}"));
        let source = read("style.json")?;
        let model: Value = serde_json::from_slice(&read("base.json")?)?;
        let base: Value = serde_json::from_slice(&read("dui/base.png.json")?)?;
        let bounds: Value = serde_json::from_slice(&read("native/base.json")?)?;
        let mut pair = |name: &str| -> Result<(Vec<u8>, Vec<u8>)> {
            let native = pixels::decode(&read(&format!("native/{name}.png"))?, w, h)?;
            let dui = pixels::decode(&read(&format!("dui/{name}.png"))?, w, h)?;
            pixels::compare(&native, &dui)?;
            Ok((native, dui))
        };
        let (native, rendered) = pair("base")?;
        let node = if suite == "ordinary" {
            "reverse"
        } else {
            "frame"
        };
        let (clear, model_clear) = pair(&format!("omit-{node}-border_color"))?;
        let (widths, model_widths) = pair(&format!("omit-{node}-border_widths"))?;
        for (original, ink, size) in [
            (&native, &clear, &widths),
            (&rendered, &model_clear, &model_widths),
        ] {
            if original == ink || original == size || ink == size {
                return Err(format!("indistinguishable native field removals in {dir}").into());
            }
        }
        if suite == "ordinary" {
            binding::remove_order(model, &source, node)?;
            return binding::geometry(&bounds, &base, &base);
        }
        let (earlier, model_earlier) = pair("omit-later-background")?;
        let expected = binding::remove_order(model, &source, node)?;
        let control: Value = serde_json::from_slice(&read("without-order.json")?)?;
        if expected != control {
            return Err("order control must remove only frame.foregroundLayers".into());
        }
        let omitted: Value = serde_json::from_slice(&read("dui/without-order.png.json")?)?;
        binding::geometry(&bounds, &base, &omitted)?;
        let without = pixels::decode(&read("dui/without-order.png")?, w, h)?;
        pixels::order(w, &native, &without, &clear, &earlier)?;
        pixels::order(w, &rendered, &without, &model_clear, &model_earlier)
    }
}

fn measure(root: &Path, platform: Platform) -> Result<Value> {
    let mut archive = Archive::default();
    for (w, h) in SIZES {
        archive.suite(root, &format!("ordinary/{w}x{h}"), 18)?;
        archive.suite(root, &format!("overlap/{w}x{h}"), 20)?;
        archive.scene(root, "ordinary", w, h)?;
        archive.scene(root, "overlap", w, h)?;
    }
    Ok(
        json!({"schemaVersion":1,"platform":platform,"host":HOST,"cell":CELL,"inputs":inputs()?,
        "comparisons":archive.counts,"files":archive.hashes}),
    )
}

pub(crate) fn check() -> Result<Platform> {
    let expected: Value = serde_json::from_slice(&fs::read(FIXTURE)?)?;
    // The archive can be checked on a different OS from the capture host.
    let platform = serde_json::from_value(expected["platform"].clone())?;
    if measure(Path::new(ARCHIVE), platform)? != expected {
        return Err("stale GPUI Style proof. Re-run the native Style recorder".into());
    }
    Ok(platform)
}

pub fn run(record: bool) -> Result {
    if record {
        record::capture()?;
    } else {
        crate::column::style_ledger(false)?;
    }
    println!(
        "{HOST} {CELL}: 76 native pairs, 204 exposed and 576 overlapping border pixels per viewport"
    );
    Ok(())
}

#[cfg(test)]
mod tests;

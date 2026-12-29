//! Only the explicit command launches the offscreen SDK hosts. Retain their
//! full windows, models and diagnostics for inspection, including on failure.
use super::{Path, Result, UNITS, VIEWS, android, basis, fs, mac};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{env, io::Cursor, path::PathBuf, process::Command};

fn execute(command: &mut Command) -> Result {
    if !command.status()?.success() {
        return Err(format!("failed {command:?}").into());
    }
    Ok(())
}

fn same(out: &Path, archive: &Path, file: &str) -> Result {
    if fs::read(out.join(file))? != fs::read(archive.join(file))? {
        return Err(format!("replay differs from {}", archive.join(file).display()).into());
    }
    Ok(())
}

// Read what the renderer received, independently of the tabulated basis.
// Android keeps a px default underneath the winning dash declaration.
pub(super) fn model(doc: &Value, property: &str, unit: &str, amount: f64, android: bool) -> Result {
    let root = &doc["components"][0]["root"];
    let first = &root["children"][0];
    let target = if android {
        &first["children"][0]
    } else {
        first
    };
    let style = target["style"].as_array().ok_or("missing style")?;
    let mut values = style.iter().filter(|d| d["property"] == property);
    let value = &values.next_back().ok_or("missing declaration")?["value"];
    let expected = if unit == "dp" {
        amount
    } else {
        amount / basis(unit, android).ok_or("unknown metric")?
    };
    let dash = android && property != super::RADIUS;
    let default = values.next();
    if value["kind"] != "length"
        || value["unit"] != unit
        || value["value"]
            .as_f64()
            .is_none_or(|n| (n - expected).abs() > 1e-12)
        || default.is_some() != dash
        || default.is_some_and(|d| {
            d["value"] != serde_json::json!({"kind":"length","unit":"px","value":0})
        })
        || values.next().is_some()
    {
        return Err(format!("wrong model for {property} {unit} at {amount}").into());
    }
    Ok(())
}

fn source(path: &Path, property: &str, unit: &str, amount: f64, android: bool) -> Result {
    let doc = serde_json::from_slice(&fs::read(path)?)?;
    model(&doc, property, unit, amount, android)
        .map_err(|e| format!("{}: {e}", path.display()).into())
}

fn apple(out: &Path, tool: &Path, lines: bool) -> Result {
    let (name, prefix, property, amounts, table) = if lines {
        (
            "apple-lines",
            "lines",
            "fontLeading",
            [8., 16.],
            "scores.tsv",
        )
    } else {
        (
            "apple-treatments",
            "tiles",
            super::RADIUS,
            [40., 88.],
            "forms.tsv",
        )
    };
    let archive = Path::new(".github/pr-evidence").join(name);
    let dir = out.join(name);
    fs::create_dir(&dir)?;
    execute(Command::new("bash").arg(archive.join("hosts.sh")).arg(&dir))?;
    if !lines {
        fs::copy("target/debug/examples/expand_controls", dir.join("expand"))?;
    }
    execute(
        Command::new("node")
            .arg(archive.join("check.mts"))
            .arg(tool)
            .arg(&dir),
    )?;
    mac::read(&dir, lines)?;
    same(&dir, &archive, table)?;
    // The table binds the two originals and the omission to their archived
    // SDK hashes. Also require the exact archived source rows for each arm.
    let archived = fs::read_to_string(archive.join("sources.tsv"))?;
    let fresh = fs::read_to_string(dir.join("sources.tsv"))?;
    for row in archived.lines().filter(|r| {
        r.split('\t')
            .nth(1)
            .is_some_and(|id| id.starts_with(prefix))
    }) {
        if !fresh.lines().any(|s| s == row) {
            return Err(format!("changed {name} source {row}").into());
        }
    }
    for view in VIEWS {
        for (arm, n) in ["given", "other"].into_iter().zip(amounts) {
            let base = dir.join(view);
            let stem = format!("{prefix}-{arm}");
            source(
                &base.join(format!("{stem}.model")),
                property,
                "dp",
                n,
                false,
            )?;
            for unit in UNITS {
                let tag = if lines { "" } else { "length-" };
                source(
                    &base.join(format!("{stem}-{tag}{unit}.model")),
                    property,
                    unit,
                    n,
                    false,
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn picture(path: &Path, size: (u32, u32)) -> Result<Vec<u8>> {
    let mut reader = png::Decoder::new(Cursor::new(fs::read(path)?)).read_info()?;
    let header = reader.info();
    if header.size() != size
        || header.bit_depth != png::BitDepth::Eight
        || header.animation_control.is_some()
    {
        return Err(format!("wrong window {}", path.display()).into());
    }
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("invalid buffer")?];
    let info = reader.next_frame(&mut bytes)?;
    if info.buffer_size() != bytes.len() {
        return Err(format!("partial window {}", path.display()).into());
    }
    opaque_rgb(info.color_type, bytes)
}

pub(super) fn opaque_rgb(color: png::ColorType, bytes: Vec<u8>) -> Result<Vec<u8>> {
    match color {
        png::ColorType::Rgb if bytes.len().is_multiple_of(3) => Ok(bytes),
        png::ColorType::Rgba => {
            let (pixels, []) = bytes.as_chunks::<4>() else {
                return Err("incomplete RGBA pixel".into());
            };
            if pixels.iter().any(|p| p[3] != 255) {
                return Err("expected opaque color picture".into());
            }
            Ok(pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect())
        }
        png::ColorType::Rgb
        | png::ColorType::Indexed
        | png::ColorType::Grayscale
        | png::ColorType::GrayscaleAlpha => Err("expected complete RGB or RGBA pixels".into()),
    }
}

pub(super) fn visible(a: &[u8], b: &[u8]) -> bool {
    let ((left, []), (right, [])) = (a.as_chunks::<3>(), b.as_chunks::<3>()) else {
        return false;
    };
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .filter(|(p, q)| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 24))
            .take(9)
            .count()
            > 8
}

fn windows(dir: &Path, view: &str, kind: &str) -> Result {
    let (screen, z) = view.split_once('/').ok_or("bad scale")?;
    let (w, h) = screen.split_once('x').ok_or("bad size")?;
    let scale = z.parse::<u32>()?;
    let size = (w.parse::<u32>()? * scale, h.parse::<u32>()? * scale);
    let mut references: Vec<Vec<u8>> = vec![];
    for phase in ["one", "two", "omitted"] {
        let file = format!("{kind}_{phase}.png");
        let sdk = picture(&dir.join("sdk").join(view).join(&file), size)?;
        let model = picture(&dir.join("dui").join(view).join(&file), size)?;
        if sdk != model || references.iter().any(|other| !visible(&sdk, other)) {
            return Err(format!("ineffective or unequal whole window {view} {file}").into());
        }
        references.push(sdk);
    }
    Ok(())
}

fn android(out: &Path, tool: &Path) -> Result {
    let dir = out.join("shapes");
    let resets = out.join("resets");
    fs::create_dir(&dir)?;
    fs::create_dir(&resets)?;
    for (name, base, draw) in [
        ("host", &dir, false),
        ("compare", &dir, true),
        ("replay", &dir, true),
        ("reset-host", &resets, false),
        ("reset-compare", &resets, true),
        ("findings", &dir, false),
    ] {
        if name == "findings" {
            fs::copy(resets.join("resets.json"), dir.join("resets.json"))?;
        }
        let mut replay = Command::new("cargo");
        replay
            .args([
                "run",
                "--locked",
                "--quiet",
                "-p",
                "dui-check",
                "--example",
                "android-controls",
                "--",
            ])
            .arg(format!("shapes-{name}"))
            .arg(base);
        if draw {
            replay
                .arg("--tool")
                .arg(tool)
                .env("DUI_DRAW_BOXES", "1")
                .env("DUI_DRAW_FONT_UNITS", "1");
        }
        execute(&mut replay)?;
    }
    android::read(&dir)?;
    for file in [
        "results.json",
        "variants.json",
        "resets.json",
        "candidates.tsv",
        "reset-controls.tsv",
        "findings.json",
        "host.tsv",
    ] {
        same(&dir, Path::new(".github/pr-evidence/android-shapes"), file)?;
    }
    for view in VIEWS.map(|s| s.replace('-', "/")) {
        for (kind, property, amounts) in android::GROUPS {
            windows(&dir, &view, kind)?;
            if matches!(kind, "clip" | "round") {
                windows(&resets, &view, &format!("{kind}_2"))?;
            }
            for (arm, n) in ["one", "two"].into_iter().zip(amounts) {
                let name = format!("{kind}_{arm}");
                source(
                    &dir.join("dui").join(&view).join(format!("{name}.json")),
                    property,
                    "dp",
                    n as f64,
                    true,
                )?;
                if kind == "round" {
                    continue;
                }
                for unit in UNITS {
                    let path = dir
                        .join("variants")
                        .join(&view)
                        .join(&name)
                        .join(format!("length:{unit}.json"));
                    source(&path, property, unit, n as f64, true)?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn run() -> Result {
    let tool = PathBuf::from(
        env::var_os("DUI_DRAW_MODELS")
            .unwrap_or_else(|| "adapters/render-gpui/target/debug/draw-models".into()),
    )
    .canonicalize()?;
    let sdk = PathBuf::from(
        env::var_os("DUI_ANDROID_HOST").unwrap_or_else(|| "target/android-host".into()),
    );
    let jar = fs::read(sdk.join("jars/layoutlib-17.1.1.jar"))?;
    if format!("{:x}", Sha256::digest(jar))
        != "2b1b06df7dba7d448023305afcef7a97652a17dc3e0f531d61f01e652ce50bb1"
        || env::var_os("DUI_DRAW_FONTS").is_none()
    {
        return Err("expected layoutlib 17.1.1 and DUI_DRAW_FONTS".into());
    }
    let version = crate::output(Command::new("sw_vers").arg("-productVersion"))?;
    if version.trim() != "26.5" {
        return Err(format!("expected macOS 26.5, got {version}").into());
    }
    let out = env::temp_dir().join(format!("dui-shapes-{}", std::process::id()));
    fs::create_dir(&out)?;
    eprintln!("Offscreen SDK replay retained at {}", out.display());
    let time = crate::output(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?;
    let sample = format!(
        "{} macOS {} Android layoutlib 17.1.1",
        time.trim(),
        version.trim()
    );
    eprintln!("{sample}");
    fs::write(out.join("sample.txt"), sample)?;
    apple(&out, &tool, false)?;
    apple(&out, &tool, true)?;
    android(&out, &tool)
}

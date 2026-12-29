//! Only a fresh paired capture can update the recorded files. Ordinary repository
//! checks neither build the example nor open a graphics device.
use super::{ARCHIVE, FIXTURE, TOOL, measure};
use crate::{Result, column};
use std::{fs, path::Path, process::Command};

fn run(command: &mut Command) -> Result {
    println!("{command:?}");
    if !command.status()?.success() {
        return Err(format!("failed: {command:?}").into());
    }
    Ok(())
}

pub(super) fn capture() -> Result {
    let platform = match std::env::consts::OS {
        "linux" => super::Platform::Linux,
        "macos" => super::Platform::MacOS,
        _ => return Err("record GPUI Style on Linux or macOS".into()),
    };
    run(Command::new("npm").args(["run", "build:native-map"]))?;
    run(Command::new("cargo").args([
        "build",
        "--locked",
        "--manifest-path",
        &format!("{TOOL}/Cargo.toml"),
        "--target-dir",
        "adapters/render-gpui/target",
        "--bin",
        "draw-models",
        "--example",
        "gpui-style",
    ]))?;
    // The example creates the directory exclusively. It never picks up a
    // model, score, or picture left over from another run.
    let output = format!("target/gpui-style-proof-{}", std::process::id());
    run(
        Command::new("adapters/render-gpui/target/debug/examples/gpui-style")
            .args(["--proof", &output]),
    )?;
    let root = Path::new(&output);
    removals(root)?;
    let measured = measure(root, platform)?;
    for name in measured["files"]
        .as_object()
        .ok_or("no captured files")?
        .keys()
    {
        let to = Path::new(ARCHIVE).join(name);
        fs::create_dir_all(to.parent().ok_or("no evidence folder")?)?;
        fs::copy(root.join(name), to)?;
    }
    fs::write(
        FIXTURE,
        format!("{}\n", serde_json::to_string_pretty(&measured)?),
    )?;
    println!("Verified GPUI Style: {}", measured["comparisons"]);
    column::style_ledger(true)
}

/// A source omission can remove several declarations from a single fact. The
/// single-value control checked in measure() is deliberately stricter.
fn removals(root: &Path) -> Result {
    for (w, h) in super::SIZES {
        let control = root.join(format!("overlap/{w}x{h}/dui"));
        let rgba = fs::read(control.join("without-order.png.rgba"))?;
        let png = fs::read(control.join("without-order.png"))?;
        if super::pixels::decode(&png, w, h)? != rgba {
            return Err("order control does not preserve raw RGBA".into());
        }
        for (suite, node) in [("ordinary", "reverse"), ("overlap", "frame")] {
            let dir = root.join(format!("{suite}/{w}x{h}"));
            let load = |name: &str| -> Result<serde_json::Value> {
                Ok(serde_json::from_slice(&fs::read(
                    dir.join(format!("{name}.json")),
                )?)?)
            };
            let base = load("base")?;
            for (id, key) in [
                (node, "border_widths"),
                (node, "border_color"),
                ("later", "background"),
            ] {
                if id == "later" && suite == "ordinary" {
                    continue;
                }
                let name = format!("omit-{id}-{key}");
                let mut expected = base.clone();
                let children = &mut expected["components"][0]["root"]["children"];
                let target = match id {
                    "reverse" => &mut children[0],
                    "frame" => &mut children[0]["children"][0],
                    _ => &mut children[0]["children"][1],
                };
                let style = target["style"]
                    .as_array_mut()
                    .ok_or("missing probe style")?;
                let path = format!("Style.{key}");
                style.retain(|d| {
                    let fact = serde_json::from_str::<serde_json::Value>(
                        d["from"]["text"].as_str().unwrap_or_default(),
                    )
                    .unwrap_or_default();
                    fact["node"] != id || fact["path"] != path
                });
                if base == expected || expected != load(&name)? {
                    return Err(format!("incorrect GPUI source removal {name}").into());
                }
            }
        }
    }
    Ok(())
}

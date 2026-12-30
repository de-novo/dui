//! Opt-in render-web box export and comparison against a Chrome measurement.
mod background;
mod evidence;
mod measure;
mod rows;
#[cfg(test)]
mod scrolled;
mod summary;
#[cfg(test)]
mod tests;

use crate::{
    Result,
    alignment::{self, Mode},
    audit, js,
    provenance::{self, Provenance},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::Write,
    path::{self, Path, PathBuf},
    process::Command,
};

fn fallback(value: &Value, default: &str) -> String {
    if value.is_null() {
        default.into()
    } else {
        js::text(value)
    }
}

fn scheme(chrome: &Value, explicit: Option<&str>) -> Value {
    if let Some(s @ ("light" | "dark")) = explicit {
        return json!({
            "scheme": s,
            "source": "command-line",
            "detail": format!("--color-scheme {s}")
        });
    }
    let sources = [chrome, &chrome["capture"]];
    let recorded = sources.iter().map(|s| &s["colorScheme"]).chain(
        sources
            .iter()
            .flat_map(|s| js::items(&s["emulatedMediaFeatures"]))
            .filter(|f| f["name"] == "prefers-color-scheme")
            .map(|f| &f["value"]),
    );
    if let Some(s) = recorded
        .filter_map(Value::as_str)
        .find(|s| matches!(*s, "light" | "dark"))
    {
        return json!({
            "scheme": s,
            "source": "reference-record",
            "detail": format!("the Chrome reference records prefers-color-scheme {s}")
        });
    }
    json!({
        "scheme": "light",
        "source": "reference-capture-default",
        "detail": "the Chrome reference does not record its emulated color scheme; measurement references are captured with prefers-color-scheme light"
    })
}

fn execute(command: &mut Command) -> Result {
    if let Some(chrome) = ["DUI_CHROME", "DUI_CHROMIUM", "CHROME_PATH"]
        .into_iter()
        .find_map(env::var_os)
    {
        command.env("DUI_CHROME", chrome);
    }
    let output = command.output().map_err(|e| format!("{command:?}: {e}"))?;
    if !output.status.success() {
        let args = command
            .get_args()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        return Err(format!(
            "{} {args} failed ({})\n{}\n{}",
            command.get_program().to_string_lossy(),
            output
                .status
                .code()
                .map_or_else(|| "null".into(), |n| n.to_string()),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(())
}

struct Options<'a> {
    model: &'a str,
    component: &'a str,
    chrome: &'a str,
    flags: HashMap<&'a str, &'a str>,
}

impl<'a> Options<'a> {
    fn parse(args: &'a [String]) -> Option<Self> {
        let mut flags = HashMap::new();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if let Some(key) = arg.strip_prefix("--") {
                if let Some(value) = args.next() {
                    flags.insert(key, value.as_str());
                } else {
                    flags.remove(key);
                }
            }
        }
        let required = |key| flags.get(key).copied().filter(|v| !v.is_empty());
        Some(Self {
            model: required("model")?,
            component: required("component")?,
            chrome: required("chrome")?,
            flags,
        })
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.flags.get(key).copied()
    }

    fn boxes_path(&self) -> Result<PathBuf> {
        let target = if let Some(path) = self
            .get("boxes")
            .filter(|v| !v.is_empty())
            .or(self.get("boxes-out"))
        {
            path.to_owned()
        } else if let Some(out) = self.get("out").filter(|s| !s.is_empty()) {
            let stem = if out.to_ascii_lowercase().ends_with(".json") {
                &out[..out.len() - 5]
            } else {
                out
            };
            format!("{stem}.boxes.json")
        } else {
            format!("{}.render-boxes.json", self.model)
        };
        Ok(path::absolute(target)?)
    }

    fn export(
        &self,
        root: &Path,
        chrome: &Value,
        size: [f64; 2],
        scheme: &str,
        target: &Path,
    ) -> Result {
        let temp = tempfile::Builder::new().prefix("dui-geometry-").tempdir()?;
        let boxes = temp.path().join("boxes.json");
        let scroll =
            |axis: &str| js::number_text(chrome["scroll"][axis].as_f64().unwrap_or_default());
        let [width, height] = size.map(js::number_text);
        execute(
            Command::new("node")
                .current_dir(root)
                .arg(root.join("adapters/render-web/dist/render-model.js"))
                .arg("--model")
                .arg(path::absolute(self.model)?)
                .args([
                    "--component",
                    self.component,
                    "--width",
                    &width,
                    "--height",
                    &height,
                    "--scroll-x",
                    &scroll("x"),
                    "--scroll-y",
                    &scroll("y"),
                    "--media-color-scheme",
                    scheme,
                ])
                .arg("--out")
                .arg(temp.path().join("render.png"))
                .arg("--boxes-out")
                .arg(&boxes),
        )?;
        fs::copy(boxes, target).map_err(|e| format!("{}: {e}", target.display()))?;
        Ok(())
    }
}

pub fn run(args: &[String], out: &mut impl Write) -> Result<u8> {
    let Some(options) = Options::parse(args) else {
        eprintln!(
            "usage: cargo run --locked -p dui-check --example chrome-oracle -- geometry --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--boxes-out boxes.json] [--boxes boxes.json] [--width PX] [--height PX] [--alignment identity|order] [--color-scheme light|dark] {}",
            provenance::USAGE
        );
        return Ok(2);
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let adapter = root.join("adapters/render-web");
    let live = options.get("boxes").is_none_or(str::is_empty);
    if live && !adapter.join("dist/render-model.js").exists() {
        execute(
            Command::new("npm")
                .args(["run", "build"])
                .current_dir(adapter),
        )?;
    }
    let model = audit::read_json(options.model)?;
    let chrome = audit::read_json(options.chrome)?;
    let component = js::items(&model["components"])
        .iter()
        .find(|c| c["id"] == options.component)
        .ok_or_else(|| format!("component not found: {}", options.component))?;
    let color = scheme(&chrome, options.get("color-scheme"));
    let axes = ["width", "height"];
    let size = std::array::from_fn(|i| {
        options
            .get(axes[i])
            .map(js::parse_number)
            .unwrap_or_else(|| js::number_or(&chrome["viewport"][axes[i]], [390., 844.][i]))
    });
    let path = options.boxes_path()?;
    if live {
        options.export(
            &root.canonicalize()?,
            &chrome,
            size,
            &js::text(&color["scheme"]),
            &path,
        )?;
    }
    let mut boxes: Value = fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|bytes| {
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
        })?;
    let nodes = alignment::collect_model(&component["root"]);
    evidence::add(&mut boxes, &model, &chrome, &nodes);
    let flag = |key| options.get(key).map(str::to_owned);
    let evidence = provenance::Options {
        model_build: flag("model-build-sha256"),
        chrome_build: flag("chrome-build-sha256"),
        model_width: flag("model-width"),
        model_height: flag("model-height"),
    };
    let render =
        std::array::from_fn(|i| (live || options.get(axes[i]).is_some()).then_some(size[i]));
    let provenance =
        Provenance::with_render_size(&model, options.component, &chrome, &evidence, render);
    let mode = if options.get("alignment") == Some("order") {
        Mode::Order
    } else {
        Mode::Identity
    };
    let mut report = json!({
        "model": options.model,
        "component": options.component,
        "chrome": options.chrome,
        "boxes": path,
        "colorScheme": color,
        "viewport": {"width": js::number(size[0]),
        "height": js::number(size[1])},
        "provenance": provenance.report()
    });
    rows::compare(&mut report, &model, component, &chrome, &boxes, mode);
    writeln!(out, "{}", provenance.summary())?;
    if let Some(file) = options.get("out").filter(|s| !s.is_empty()) {
        fs::write(
            file,
            format!("{}\n", serde_json::to_string_pretty(&report)?),
        )
        .map_err(|e| format!("{file}: {e}"))?;
    }
    summary::print(&report, out)?;
    Ok(0)
}

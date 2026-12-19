use crate::{Reply, failure};
use dui_core::source_model::SourceModel;
use dui_layout::{
    BoxNode, DeterministicTextMeasurer, FontMetrics, LayoutInput, TextMeasure, TextMeasurer,
    TextStyle, layout_model,
};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

struct ProcessTextMeasurer {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    deterministic_fallback: DeterministicTextMeasurer,
}

impl ProcessTextMeasurer {
    fn spawn(program: &Path) -> Result<Self, String> {
        let mut command = if program.extension().is_some_and(|ext| ext == "py") {
            let mut command = Command::new("python3");
            command.arg(program);
            command
        } else {
            Command::new(program)
        };
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                format!("cannot start text measurer {}: {error}", program.display())
            })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "text measurer stdin unavailable".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "text measurer stdout unavailable".to_owned())?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            deterministic_fallback: DeterministicTextMeasurer::default(),
        })
    }

    fn zero(&self) -> TextMeasure {
        TextMeasure {
            width: 0.0,
            height: 0.0,
            ascent: 0.0,
        }
    }
}

impl Drop for ProcessTextMeasurer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl TextMeasurer for ProcessTextMeasurer {
    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let request = json!({
            "fontMetrics": true,
            "style": style,
        });
        if writeln!(self.stdin, "{request}").is_err() || self.stdin.flush().is_err() {
            return FontMetrics::default();
        }
        let mut line = String::new();
        if self.stdout.read_line(&mut line).is_err() || line.trim().is_empty() {
            return FontMetrics::default();
        }
        serde_json::from_str::<FontMetrics>(line.trim()).unwrap_or_default()
    }

    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        let request = json!({
            "text": text,
            "style": style,
            "availableWidth": available_width,
        });
        if writeln!(self.stdin, "{request}").is_err() || self.stdin.flush().is_err() {
            return self.zero();
        }
        let mut line = String::new();
        if self.stdout.read_line(&mut line).is_err() || line.trim().is_empty() {
            return self.zero();
        }
        match serde_json::from_str::<TextMeasure>(line.trim()) {
            Ok(measure) => measure,
            Err(_) => self
                .deterministic_fallback
                .measure(text, style, available_width),
        }
    }
}

fn flatten(node: &BoxNode, out: &mut Vec<Value>) {
    out.push(json!({
        "id": node.id,
        "tag": node.tag,
        "x": node.x,
        "y": node.y,
        "width": node.width,
        "height": node.height,
        "visible": node.width > 0.0 && node.height > 0.0,
        "unresolved": node.unresolved,
        "textLines": node.text_lines,
    }));
    for child in &node.children {
        flatten(child, out);
    }
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let data = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    fs::write(path, data).map_err(|error| error.to_string())
}

fn parse_f64(value: Option<&std::ffi::OsString>, option: &str) -> Result<Option<f64>, (u8, Value)> {
    value
        .and_then(|value| value.to_str())
        .map(|value| {
            value
                .parse::<f64>()
                .map_err(|_| failure(2, &format!("invalid {option}")))
        })
        .transpose()
}

pub fn layout_boxes_command(tail: &[std::ffi::OsString]) -> Reply {
    let mut model_path: Option<PathBuf> = None;
    let mut component: Option<String> = None;
    let mut width: Option<f64> = None;
    let mut height: Option<f64> = None;
    let mut root_font_size: Option<f64> = None;
    let mut font_scale: Option<f64> = None;
    let mut color_scheme: Option<String> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut tree_out_path: Option<PathBuf> = None;
    let mut measurer_path: Option<PathBuf> = None;
    let mut iter = tail.iter();
    while let Some(arg) = iter.next() {
        if arg == "--component" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --component"));
            };
            component = Some(value.to_owned());
        } else if arg == "--width" {
            width = parse_f64(iter.next(), "--width")?;
        } else if arg == "--height" {
            height = parse_f64(iter.next(), "--height")?;
        } else if arg == "--font-size" {
            root_font_size = parse_f64(iter.next(), "--font-size")?;
        } else if arg == "--font-scale" {
            font_scale = parse_f64(iter.next(), "--font-scale")?;
        } else if arg == "--color-scheme" {
            let Some(value) = iter.next().and_then(|v| v.to_str()) else {
                return Err(failure(2, "missing value for --color-scheme"));
            };
            if value != "light" && value != "dark" {
                return Err(failure(2, "--color-scheme must be light or dark"));
            }
            color_scheme = Some(value.to_owned());
        } else if arg == "--out" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --out"));
            };
            out_path = Some(PathBuf::from(value));
        } else if arg == "--tree-out" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --tree-out"));
            };
            tree_out_path = Some(PathBuf::from(value));
        } else if arg == "--measurer" {
            let Some(value) = iter.next() else {
                return Err(failure(2, "missing value for --measurer"));
            };
            measurer_path = Some(PathBuf::from(value));
        } else if model_path.is_none() {
            model_path = Some(PathBuf::from(arg));
        } else {
            return Err(failure(
                2,
                "expected layout-boxes MODEL --component ID --tree-out FILE [--out FILE] [--width PX] [--height PX] [--font-size PX] [--font-scale SCALE] [--color-scheme light|dark] [--measurer PROGRAM]",
            ));
        }
    }
    let Some(model_path) = model_path else {
        return Err(failure(2, "layout-boxes requires an expanded model path"));
    };
    let Some(component) = component else {
        return Err(failure(2, "layout-boxes requires --component ID"));
    };
    let Some(tree_out_path) = tree_out_path else {
        return Err(failure(2, "layout-boxes requires --tree-out FILE"));
    };
    let bytes = fs::read(&model_path).map_err(|error| failure(2, &error.to_string()))?;
    let model: SourceModel =
        serde_json::from_slice(&bytes).map_err(|error| failure(2, &error.to_string()))?;
    let input = LayoutInput {
        component: component.clone(),
        width: width.unwrap_or(390.0),
        height: height.unwrap_or(844.0),
        root_font_size,
        font_scale,
        zoom: None,
        color_scheme,
    };
    let mut report = None;
    let tree = if let Some(measurer_path) = measurer_path {
        let mut measurer =
            ProcessTextMeasurer::spawn(&measurer_path).map_err(|error| failure(3, &error))?;
        layout_model(&model, &input, &mut measurer)
            .map_err(|error| failure(3, &error.to_string()))?
    } else {
        let mut session = crate::archive_text::FontSession::new(&model_path);
        let mut measurer = crate::archive_text::ArchiveText::new(&model, &mut session);
        let result = layout_model(&model, &input, &mut measurer)
            .map_err(|error| failure(3, &error.to_string()))?;
        report = Some(measurer.report());
        result
    };
    let tree_json = serde_json::to_value(&tree).map_err(|error| failure(3, &error.to_string()))?;
    write_json(&tree_out_path, &tree_json).map_err(|error| failure(3, &error))?;
    let mut flat = Vec::new();
    flatten(&tree.root, &mut flat);
    if let Some(out_path) = out_path {
        write_json(&out_path, &Value::Array(flat.clone())).map_err(|error| failure(3, &error))?;
    }
    Ok(json!({
        "status": "ok",
        "component": component,
        "treeOut": tree_out_path,
        "boxes": flat.len(),
        "fontAdvances":report,
    }))
}

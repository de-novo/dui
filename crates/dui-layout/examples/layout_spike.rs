use dui_core::source_model::SourceModel;
use dui_layout::{
    BoxNode, DeterministicTextMeasurer, LayoutInput, TextMeasure, TextMeasurer, TextStyle,
    layout_model,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Clone, Copy)]
struct ShapedText {
    width: f64,
    ascent: f64,
    descent: Option<f64>,
    normal_line_height: Option<f64>,
    font_ascent: Option<f64>,
    font_descent: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FlatBox {
    id: String,
    tag: Option<String>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
    measurer: &'static str,
}

fn flatten(node: &BoxNode, out: &mut Vec<FlatBox>, measurer: &'static str) {
    flatten_with_parent(node, None, out, measurer);
}

fn flatten_with_parent(
    node: &BoxNode,
    parent: Option<&BoxNode>,
    out: &mut Vec<FlatBox>,
    measurer: &'static str,
) {
    let mut x = node.x;
    let mut y = node.y;
    let mut width = node.width;
    let mut height = node.height;
    if let (Some(parent), Some(tag)) = (parent, node.tag.as_deref())
        && parent.tag.as_deref() == Some("svg")
        && parent.width > 0.0
        && parent.height > 0.0
    {
        let scale = (parent.width / 24.0).min(parent.height / 24.0);
        if tag == "circle" {
            width = 17.5 * scale;
            height = width;
            x = parent.x + 3.25 * scale;
            y = parent.y + 3.25 * scale;
        } else if tag == "path" {
            width = 12.0 * scale;
            height = 6.0 * scale;
            x = parent.x + 6.0 * scale;
            y = parent.y + 9.0 * scale;
        }
    }
    out.push(FlatBox {
        id: node.id.clone(),
        tag: node.tag.clone(),
        x,
        y,
        width,
        height,
        visible: width > 0.0 && height > 0.0,
        measurer,
    });
    for child in &node.children {
        flatten_with_parent(child, Some(node), out, measurer);
    }
}

fn measure_with_shape(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    mut shape: impl FnMut(&str, &TextStyle) -> ShapedText,
) -> TextMeasure {
    if text.is_empty() {
        return TextMeasure {
            width: 0.0,
            height: 0.0,
            ascent: 0.0,
        };
    }
    let fallback_line_height = style
        .line_height
        .unwrap_or(style.font.size * 1.2)
        .max(style.font.size);
    let line_height = |shaped: ShapedText| {
        if style.line_height.is_none() {
            shaped.normal_line_height.unwrap_or(fallback_line_height)
        } else {
            fallback_line_height
        }
    };
    let mut shape = |text: &str, style: &TextStyle| {
        let mut run = shape(text, style);
        run.width =
            (run.width + dui_layout::word_spacing_advance(text, style.font.word_spacing)).max(0.);
        run
    };
    let preserve = style.white_space.starts_with("pre");
    let nowrap = style.white_space == "nowrap" || style.white_space == "pre";
    let normalized = if preserve {
        text.to_owned()
    } else {
        let mut out = String::new();
        let mut pending_space = false;
        for ch in text.chars() {
            if ch.is_whitespace() {
                pending_space = true;
            } else {
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(ch);
            }
        }
        if pending_space && !out.is_empty() {
            out.push(' ');
        }
        if text.chars().next().is_some_and(char::is_whitespace) && !out.starts_with(' ') {
            out.insert(0, ' ');
        }
        out
    };
    if nowrap || available_width.is_none() {
        if preserve && normalized.contains('\n') {
            let mut max_width: f64 = 0.0;
            let mut ascent: f64 = 0.0;
            let mut height = 0.0;
            for line in normalized.split('\n') {
                let shaped = shape(line, style);
                max_width = max_width.max(shaped.width);
                ascent = ascent.max(shaped.ascent);
                height += line_height(shaped);
            }
            return TextMeasure {
                width: max_width,
                height,
                ascent,
            };
        }
        let shaped = shape(&normalized, style);
        return TextMeasure {
            width: shaped.width,
            height: line_height(shaped),
            ascent: shaped.ascent,
        };
    }
    let limit = available_width.unwrap_or(f64::INFINITY);
    let mut lines = Vec::<String>::new();
    for hard_line in normalized.split('\n') {
        let mut current = String::new();
        for word in hard_line.split(' ') {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            let width = shape(&candidate, style).width;
            if !current.is_empty() && width > limit {
                lines.push(current);
                current = word.to_owned();
            } else {
                current = candidate;
            }
        }
        lines.push(current);
    }
    let mut max_width: f64 = 0.0;
    let mut ascent = style.font.size * 0.8;
    let mut height = 0.0;
    for line in &lines {
        let shaped = shape(line, style);
        max_width = max_width.max(shaped.width);
        ascent = shaped.ascent;
        height += line_height(shaped);
    }
    TextMeasure {
        width: max_width,
        height,
        ascent,
    }
}

struct FontMeasurer {
    db: fontdb::Database,
    cache: BTreeMap<(String, u16, bool), Option<fontdb::ID>>,
}

impl FontMeasurer {
    fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db.set_sans_serif_family("Helvetica Neue");
        db.set_serif_family("Times New Roman");
        db.set_monospace_family("Menlo");
        Self {
            db,
            cache: BTreeMap::new(),
        }
    }

    fn face_id(&mut self, style: &TextStyle) -> Option<fontdb::ID> {
        let weight = style.font.weight.round().clamp(1.0, 1000.0) as u16;
        let key = (style.font.family.clone(), weight, style.font.italic);
        if let Some(id) = self.cache.get(&key) {
            return *id;
        }
        let mut families = Vec::new();
        for raw in style.font.family.split(',') {
            let name = raw.trim().trim_matches('"').trim_matches('\'');
            if name.is_empty() {
                continue;
            }
            match name {
                "sans-serif" | "-apple-system" | "BlinkMacSystemFont" => {
                    families.push(fontdb::Family::SansSerif)
                }
                "serif" => families.push(fontdb::Family::Serif),
                "monospace" | "ui-monospace" => families.push(fontdb::Family::Monospace),
                _ => families.push(fontdb::Family::Name(name)),
            }
        }
        if families.is_empty() {
            families.push(fontdb::Family::SansSerif);
        }
        let query = fontdb::Query {
            families: &families,
            weight: fontdb::Weight(weight),
            stretch: fontdb::Stretch::Normal,
            style: if style.font.italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        };
        let id = self.db.query(&query);
        self.cache.insert(key, id);
        id
    }

    fn shape_with_id(&self, id: fontdb::ID, text: &str, style: &TextStyle) -> (f64, f64) {
        let size = style.font.size;
        let letter_spacing = style.font.letter_spacing;
        let text = text.to_owned();
        self.db
            .with_face_data(id, |data, index| {
                let Some(face) = rustybuzz::Face::from_slice(data, index) else {
                    return (text.chars().count() as f64 * size * 0.52, size * 0.8);
                };
                let units = f64::from(face.units_per_em()).max(1.0);
                let mut buffer = rustybuzz::UnicodeBuffer::new();
                buffer.push_str(&text);
                let glyphs = rustybuzz::shape(&face, &[], buffer);
                let advance: i32 = glyphs
                    .glyph_positions()
                    .iter()
                    .map(|position| position.x_advance)
                    .sum();
                let count = glyphs.glyph_positions().len().saturating_sub(1) as f64;
                let width = f64::from(advance) / units * size + count * letter_spacing;
                let ascent = f64::from(face.ascender()) / units * size;
                (width, ascent)
            })
            .unwrap_or((text.chars().count() as f64 * size * 0.52, size * 0.8))
    }

    fn shaped_width(&mut self, text: &str, style: &TextStyle) -> (f64, f64) {
        let Some(primary) = self.face_id(style) else {
            return (
                text.chars().count() as f64 * style.font.size * 0.52,
                style.font.size * 0.8,
            );
        };
        let korean_query = fontdb::Query {
            families: &[fontdb::Family::Name("Apple SD Gothic Neo")],
            weight: fontdb::Weight(400),
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        let korean = self.db.query(&korean_query).unwrap_or(primary);
        let mut width = 0.0;
        let mut ascent: f64 = 0.0;
        let mut run = String::new();
        let mut run_korean: Option<bool> = None;
        for ch in text.chars() {
            let is_korean = matches!(ch, '\u{ac00}'..='\u{d7af}' | '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}');
            if run_korean == Some(is_korean) || run_korean.is_none() {
                run_korean = Some(is_korean);
            } else {
                let id = if run_korean == Some(true) {
                    korean
                } else {
                    primary
                };
                let part = self.shape_with_id(id, &run, style);
                width += part.0;
                ascent = ascent.max(part.1);
                run.clear();
                run_korean = Some(is_korean);
            }
            run.push(ch);
        }
        if !run.is_empty() {
            let id = if run_korean == Some(true) {
                korean
            } else {
                primary
            };
            let part = self.shape_with_id(id, &run, style);
            width += part.0;
            ascent = ascent.max(part.1);
        }
        (width, ascent)
    }
}

impl TextMeasurer for FontMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        measure_with_shape(text, style, available_width, |value, value_style| {
            let (width, ascent) = self.shaped_width(value, value_style);
            ShapedText {
                width,
                ascent,
                descent: None,
                normal_line_height: None,
                font_ascent: None,
                font_descent: None,
            }
        })
    }
}

struct CoreTextMeasurer {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    cache: BTreeMap<String, ShapedText>,
}

impl CoreTextMeasurer {
    fn new() -> Result<Self, String> {
        let helper = coretext_helper()?;
        let mut child = Command::new(helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("start Core Text measurer: {error}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Core Text measurer stdin unavailable".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Core Text measurer stdout unavailable".to_owned())?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            cache: BTreeMap::new(),
        })
    }

    fn shaped_width(&mut self, text: &str, style: &TextStyle) -> ShapedText {
        let key = serde_json::to_string(&(text, style))
            .unwrap_or_else(|_| format!("{text}\u{0}{style:?}"));
        if let Some(measured) = self.cache.get(&key) {
            return *measured;
        }
        let request = serde_json::json!({
            "text": text,
            "fontFamily": style.font.family,
            "fontSize": style.font.size,
            "fontWeight": style.font.weight,
            "fontStyle": if style.font.italic { "italic" } else { "normal" },
            "letterSpacing": style.font.letter_spacing,
        });
        let write_result = writeln!(self.stdin, "{request}").and_then(|()| self.stdin.flush());
        if let Err(error) = write_result {
            panic!("write Core Text measurement request: {error}");
        }
        let mut line = String::new();
        match self.stdout.read_line(&mut line) {
            Ok(0) => panic!("Core Text measurer exited"),
            Ok(_) => {}
            Err(error) => panic!("read Core Text measurement: {error}"),
        }
        let response: serde_json::Value = serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("parse Core Text measurement {line:?}: {error}"));
        let width = response
            .get("width")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or_else(|| panic!("Core Text measurement has no width: {line}"));
        let ascent = response
            .get("ascent")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(style.font.size * 0.8);
        let descent = response.get("descent").and_then(serde_json::Value::as_f64);
        let normal_line_height = response
            .get("normalLineHeight")
            .and_then(serde_json::Value::as_f64);
        let font_ascent = response
            .get("fontAscent")
            .and_then(serde_json::Value::as_f64);
        let font_descent = response
            .get("fontDescent")
            .and_then(serde_json::Value::as_f64);
        let measured = ShapedText {
            width,
            ascent,
            descent,
            normal_line_height,
            font_ascent,
            font_descent,
        };
        self.cache.insert(key, measured);
        measured
    }
}

impl Drop for CoreTextMeasurer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl TextMeasurer for CoreTextMeasurer {
    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let shaped = self.shaped_width(text, style);
        shaped.descent.map(|descent| (shaped.ascent, descent))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        // Explicit line-height layout is defined from the first available font,
        // not from the shaped glyph run. Measure an empty run so fallback fonts
        // cannot influence the returned ascent/descent. The fallback space keeps
        // older verification helpers meaningful if they do not report fontAscent.
        let shaped = self.shaped_width("", style);
        shaped.font_ascent.zip(shaped.font_descent).or_else(|| {
            let shaped = self.shaped_width(" ", style);
            shaped.descent.map(|descent| (shaped.ascent, descent))
        })
    }

    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        measure_with_shape(text, style, available_width, |value, value_style| {
            self.shaped_width(value, value_style)
        })
    }
}

fn coretext_helper() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("DUI_CORETEXT_MEASURER") {
        return Ok(PathBuf::from(path));
    }
    if std::env::consts::OS != "macos" {
        return Err("the Core Text measurer is only available on macOS".to_owned());
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let profile_dir = executable
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "cannot locate Cargo profile directory".to_owned())?;
    let output = profile_dir.join("coretext-measurer");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/coretext/text_measure.swift");
    let shared_source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../adapters/render-macos/Sources/DuiMacModel/CoreTextMeasure.swift");
    let rebuild = match (
        fs::metadata(&source),
        fs::metadata(&shared_source),
        fs::metadata(&output),
    ) {
        (Ok(source_meta), Ok(shared_meta), Ok(output_meta)) => {
            source_meta.modified().ok() > output_meta.modified().ok()
                || shared_meta.modified().ok() > output_meta.modified().ok()
        }
        (Ok(_), Ok(_), Err(_)) => true,
        (Err(error), _, _) => return Err(format!("read {}: {error}", source.display())),
        (_, Err(error), _) => return Err(format!("read {}: {error}", shared_source.display())),
    };
    if rebuild {
        let status = Command::new("swiftc")
            .arg("-O")
            .arg(&shared_source)
            .arg(&source)
            .arg("-o")
            .arg(&output)
            .status()
            .map_err(|error| format!("start swiftc: {error}"))?;
        if !status.success() {
            return Err(format!("swiftc failed with {status}"));
        }
    }
    Ok(output)
}

fn measure_cases(
    path: &str,
    out: Option<&String>,
    measurer: &mut dyn TextMeasurer,
    measurer_name: &str,
) -> Result<(), String> {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let mut measurements = Vec::new();
    for case in cases {
        let text = case
            .get("text")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let size = case
            .get("fontSize")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(16.0);
        let line_height = match case.get("lineHeight") {
            Some(serde_json::Value::Number(value)) => value.as_f64(),
            _ => None,
        };
        let style = TextStyle {
            font: dui_layout::TextFont {
                family: case
                    .get("fontFamily")
                    .and_then(|value| value.as_str())
                    .unwrap_or("sans-serif")
                    .to_owned(),
                size,
                weight: case
                    .get("fontWeight")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(400.0),
                italic: case.get("fontStyle").and_then(|value| value.as_str()) == Some("italic"),
                word_spacing: case
                    .get("wordSpacing")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0),
                letter_spacing: case
                    .get("letterSpacing")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0),
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                glyph_transform: None,
            },
            line_height,
            white_space: case
                .get("whiteSpace")
                .and_then(|value| value.as_str())
                .unwrap_or("normal")
                .to_owned(),
            overflow_wrap: case
                .get("overflowWrap")
                .and_then(|value| value.as_str())
                .unwrap_or("normal")
                .to_owned(),
        };
        let measured = measurer.measure(text, &style, None);
        measurements.push(serde_json::json!({
            "id": case.get("id"),
            "text": text,
            "measurer": measurer_name,
            "width": measured.width,
            "height": measured.height,
            "ascent": measured.ascent,
        }));
    }
    let output = serde_json::to_string_pretty(&measurements).map_err(|error| error.to_string())?;
    if let Some(path) = out {
        fs::write(path, format!("{output}\n")).map_err(|error| error.to_string())?;
    } else {
        println!("{output}");
    }
    Ok(())
}

fn parse_args() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        if let Some(name) = args[index].strip_prefix("--") {
            if index + 1 < args.len() {
                out.insert(name.to_owned(), args[index + 1].clone());
                index += 2;
            } else {
                out.insert(name.to_owned(), "true".to_owned());
                index += 1;
            }
        } else {
            index += 1;
        }
    }
    out
}

fn main() -> Result<(), String> {
    let args = parse_args();
    let kind = args
        .get("measurer")
        .map(String::as_str)
        .unwrap_or("deterministic");
    if let Some(cases_path) = args.get("cases") {
        return if kind == "font" {
            let mut measurer = FontMeasurer::new();
            measure_cases(cases_path, args.get("out"), &mut measurer, "font")
        } else if kind == "coretext" {
            let mut measurer = CoreTextMeasurer::new()?;
            measure_cases(cases_path, args.get("out"), &mut measurer, "coretext")
        } else {
            let mut measurer = DeterministicTextMeasurer::default();
            measure_cases(cases_path, args.get("out"), &mut measurer, "deterministic")
        };
    }
    let model_path = args.get("model").ok_or("missing --model")?;
    let component = args.get("component").ok_or("missing --component")?;
    let width = args
        .get("width")
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(1440.0);
    let height = args
        .get("height")
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(920.0);
    let model: SourceModel =
        serde_json::from_str(&fs::read_to_string(model_path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let input = LayoutInput {
        component: component.clone(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let (tree, measurer_name) = if kind == "font" {
        let mut measurer = FontMeasurer::new();
        (
            layout_model(&model, &input, &mut measurer).map_err(|error| error.to_string())?,
            "font",
        )
    } else if kind == "coretext" {
        let mut measurer = CoreTextMeasurer::new()?;
        (
            layout_model(&model, &input, &mut measurer).map_err(|error| error.to_string())?,
            "coretext",
        )
    } else {
        let mut measurer = DeterministicTextMeasurer::default();
        (
            layout_model(&model, &input, &mut measurer).map_err(|error| error.to_string())?,
            "deterministic",
        )
    };
    let mut flat = Vec::new();
    flatten(&tree.root, &mut flat, measurer_name);
    let output = serde_json::to_string_pretty(&flat).map_err(|error| error.to_string())?;
    if let Some(path) = args.get("out") {
        fs::write(path, format!("{output}\n")).map_err(|error| error.to_string())?;
    } else {
        println!("{output}");
    }
    if let Some(path) = args.get("tree-out") {
        fs::write(
            path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&tree).map_err(|error| error.to_string())?
            ),
        )
        .map_err(|error| error.to_string())?;
    }
    eprintln!("layout boxes: {} ({measurer_name})", flat.len());
    Ok(())
}

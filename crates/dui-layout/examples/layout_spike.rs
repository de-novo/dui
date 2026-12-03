use dui_core::source_model::SourceModel;
use dui_layout::{
    BoxNode, DeterministicTextMeasurer, LayoutInput, TextMeasure, TextMeasurer, TextStyle,
    layout_model,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;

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
        if text.is_empty() {
            return TextMeasure {
                width: 0.0,
                height: 0.0,
                ascent: 0.0,
            };
        }
        let line_height = style
            .line_height
            .unwrap_or(style.font.size * 1.2)
            .max(style.font.size);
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
            let (width, ascent) = self.shaped_width(&normalized, style);
            return TextMeasure {
                width,
                height: line_height,
                ascent,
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
                let (width, _) = self.shaped_width(&candidate, style);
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
        for line in &lines {
            let (width, line_ascent) = self.shaped_width(line, style);
            max_width = max_width.max(width);
            ascent = line_ascent;
        }
        TextMeasure {
            width: max_width,
            height: line_height * lines.len().max(1) as f64,
            ascent,
        }
    }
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
    let kind = args
        .get("measurer")
        .map(String::as_str)
        .unwrap_or("deterministic");
    let model: SourceModel =
        serde_json::from_str(&fs::read_to_string(model_path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let input = LayoutInput {
        component: component.clone(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        color_scheme: None,
    };
    let (tree, measurer_name) = if kind == "font" {
        let mut measurer = FontMeasurer::new();
        (
            layout_model(&model, &input, &mut measurer).map_err(|error| error.to_string())?,
            "font",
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

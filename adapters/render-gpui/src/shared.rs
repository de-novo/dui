//! Shared `dui-layout` painting path.
//!
//! The shared engine computes every box once; this module measures text with GPUI's own
//! text system so measurement and painting agree, then paints the supplied boxes and
//! `textLines` fragments exactly at their given viewport coordinates. It performs no
//! re-layout, re-wrapping or re-alignment of its own.

use crate::{
    ComputedStyle, LayoutBox, RenderEnv, apply_ua_defaults, compute_style, hsla, literal_prop,
    paint_fill_layers, proven_image_path, selected_option_text, serialized_inline_svg,
};
use dui_core::source_model::SourceModel;
use dui_layout::{
    BoxNode, BoxTree, LayoutInput, TextMeasure, TextMeasurer, TextStyle, layout_model,
};
use gpui::prelude::*;
use gpui::{
    App, BorderStyle, Bounds, ContentMask, Corners, Edges, Font, FontFallbacks, FontStyle,
    FontWeight, Hsla, Pixels, Point, SharedString, StrikethroughStyle, TextAlign, TextRun,
    UnderlineStyle, Window, WindowTextSystem, fill, point, px, size,
};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

#[cfg(target_family = "wasm")]
const PLATFORM_SANS_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_SANS_FAMILY: &str = ".SystemUIFont";
#[cfg(target_family = "wasm")]
const PLATFORM_MONO_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_MONO_FAMILY: &str = "Menlo";
#[cfg(target_family = "wasm")]
const PLATFORM_SERIF_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_SERIF_FAMILY: &str = "Times New Roman";

fn shared_family_names(stack: &str) -> Vec<String> {
    let mut families = Vec::new();
    for raw in stack.split(',') {
        let name = raw.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif"
            | "sans-serif" => PLATFORM_SANS_FAMILY.to_owned(),
            "ui-monospace" | "sf mono" | ".sf ns mono" | "monospace" => {
                PLATFORM_MONO_FAMILY.to_owned()
            }
            "serif" | "ui-serif" => PLATFORM_SERIF_FAMILY.to_owned(),
            _ => name.to_owned(),
        };
        if !families.iter().any(|family: &String| family == &mapped) {
            families.push(mapped);
        }
    }
    if families.is_empty() {
        families.push(PLATFORM_SANS_FAMILY.to_owned());
    }
    families
}

#[cfg(target_family = "wasm")]
const PLATFORM_TEXT_FALLBACKS: &[&str] = &["Roboto"];
#[cfg(not(target_family = "wasm"))]
const PLATFORM_TEXT_FALLBACKS: &[&str] = &[
    ".SystemUIFont",
    "Helvetica",
    "Arial",
    "Apple SD Gothic Neo",
    "AppleGothic",
    "Hiragino Sans",
    "Hiragino Sans GB",
    "Arial Unicode MS",
    "Apple Color Emoji",
    "Menlo",
    "Times New Roman",
];

fn shared_text_families(stack: &str) -> Vec<String> {
    let mut families = shared_family_names(stack);
    for fallback in PLATFORM_TEXT_FALLBACKS {
        if !families.iter().any(|family| family == fallback) {
            families.push((*fallback).to_owned());
        }
    }
    families
}

fn exact_gpui_font(family: &str, weight: f64, italic: bool) -> Font {
    Font {
        family: family.to_owned().into(),
        features: Default::default(),
        fallbacks: None,
        weight: FontWeight(weight as f32),
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

fn cascading_gpui_font(family: &str, weight: f64, italic: bool, families: &[String]) -> Font {
    let mut font = exact_gpui_font(family, weight, italic);
    let fallbacks = families
        .iter()
        .filter(|candidate| *candidate != family)
        .cloned()
        .collect::<Vec<_>>();
    if !fallbacks.is_empty() {
        font.fallbacks = Some(FontFallbacks::from_fonts(fallbacks));
    }
    font
}

thread_local! {
    static FONT_FAMILY_NAMES: RefCell<Option<Rc<BTreeSet<String>>>> = const { RefCell::new(None) };
    static FONT_SUPPORT: RefCell<BTreeMap<(String, u32, bool, char), bool>> = const { RefCell::new(BTreeMap::new()) };
}

fn family_is_available(text_system: &WindowTextSystem, family: &str) -> bool {
    FONT_FAMILY_NAMES.with(|slot| {
        let names = {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                let names = text_system
                    .all_font_names()
                    .into_iter()
                    .map(|name| name.to_ascii_lowercase())
                    .collect::<BTreeSet<_>>();
                *slot = Some(Rc::new(names));
            }
            slot.as_ref().cloned()
        };
        names.is_some_and(|names| names.contains(&family.to_ascii_lowercase()))
    })
}

fn font_supports_char(
    text_system: &WindowTextSystem,
    family: &str,
    weight: f64,
    italic: bool,
    character: char,
) -> bool {
    if !family_is_available(text_system, family) {
        return false;
    }
    let key = (
        family.to_ascii_lowercase(),
        (weight as f32).to_bits(),
        italic,
        character,
    );
    FONT_SUPPORT.with(|cache| {
        if let Some(supported) = cache.borrow().get(&key) {
            return *supported;
        }
        let font = exact_gpui_font(family, weight, italic);
        let supported = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let font_id = text_system.resolve_font(&font);
            text_system.advance(font_id, px(16.0), character).is_ok()
        }))
        .unwrap_or(false);
        cache.borrow_mut().insert(key, supported);
        supported
    })
}

fn joins_neighboring_glyphs(character: char) -> bool {
    matches!(
        character,
        '\u{0300}'..='\u{036f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{200c}'
            | '\u{200d}'
    )
}

fn fallback_text_runs(
    text_system: &WindowTextSystem,
    text: &str,
    family: &str,
    weight: f64,
    italic: bool,
) -> Vec<TextRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let families = shared_text_families(family);
    let mut pieces: Vec<(String, String)> = Vec::new();
    let mut current_family: Option<String> = None;
    let mut current_text = String::new();
    for character in text.chars() {
        let selected = if joins_neighboring_glyphs(character) && current_family.is_some() {
            current_family.clone()
        } else {
            families
                .iter()
                .find(|family| font_supports_char(text_system, family, weight, italic, character))
                .cloned()
        };
        if selected != current_family && !current_text.is_empty() {
            pieces.push((
                current_family
                    .clone()
                    .unwrap_or_else(|| families[0].clone()),
                std::mem::take(&mut current_text),
            ));
        }
        current_family = selected;
        current_text.push(character);
    }
    if !current_text.is_empty() {
        pieces.push((
            current_family.unwrap_or_else(|| families[0].clone()),
            current_text,
        ));
    }
    pieces
        .into_iter()
        .map(|(family, piece)| {
            let font = cascading_gpui_font(&family, weight, italic, &families);
            text_run(font, piece.len())
        })
        .collect()
}

/// Glyph-coverage evidence collected while shaping text for measurement or painting.
/// GPUI does not expose glyph ids publicly, so the check reads the debug representation
/// of the shaped glyph id; the zero id is the font's missing-glyph (.notdef) entry.
#[derive(Clone, Default)]
pub struct GlyphCoverage {
    pub missing: Rc<Cell<usize>>,
    pub total: Rc<Cell<usize>>,
}

impl GlyphCoverage {
    fn count_line(&self, line: &gpui::LineLayout) {
        for run in &line.runs {
            for glyph in &run.glyphs {
                self.total.set(self.total.get() + 1);
                if format!("{:?}", glyph.id).ends_with("(0)") {
                    self.missing.set(self.missing.get() + 1);
                }
            }
        }
    }
}

fn text_run(font: Font, len: usize) -> TextRun {
    TextRun {
        len,
        font,
        color: hsla(0x000000ff),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Text measurement backed by GPUI's own text system. The wrapping and line composition
/// follow the shared `TextMeasurer` contract used by the other platform measurers:
/// white-space normalization, word wrapping at spaces within the available width and
/// normal line height from rounded shaped ascent and descent.
pub(crate) struct GpuiTextMeasurer {
    text_system: Rc<WindowTextSystem>,
    coverage: GlyphCoverage,
}

impl GpuiTextMeasurer {
    fn new(text_system: Rc<WindowTextSystem>, coverage: GlyphCoverage) -> Self {
        Self {
            text_system,
            coverage,
        }
    }

    fn shape(&self, text: &str, style: &TextStyle) -> (f64, f64, f64) {
        if text.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let size = style.font.size.max(0.0) as f32;
        let runs = fallback_text_runs(
            &self.text_system,
            text,
            &style.font.family,
            style.font.weight,
            style.font.italic,
        );
        let line =
            self.text_system
                .shape_line(SharedString::from(text.to_owned()), px(size), &runs, None);
        self.coverage.count_line(&line);
        // CSS letter-spacing applies after every typographic character, including the last.
        let width =
            f32::from(line.width) as f64 + style.font.letter_spacing * text.chars().count() as f64;
        (
            width,
            f32::from(line.ascent) as f64,
            f32::from(line.descent) as f64,
        )
    }
}

fn normalized_text(text: &str, white_space: &str) -> String {
    if white_space.starts_with("pre") {
        return text.to_owned();
    }
    let mut output = String::new();
    let mut pending_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            pending_space = true;
        } else {
            if pending_space && !output.is_empty() {
                output.push(' ');
            }
            pending_space = false;
            output.push(character);
        }
    }
    if pending_space && !output.is_empty() {
        output.push(' ');
    }
    if text.chars().next().is_some_and(char::is_whitespace) && !output.starts_with(' ') {
        output.insert(0, ' ');
    }
    output
}

impl TextMeasurer for GpuiTextMeasurer {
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
        let size = style.font.size.max(0.0);
        let line_height_of = |ascent: f64, descent: f64| -> f64 {
            match style.line_height {
                None => {
                    let normal = ascent.round() + descent.round();
                    if normal > 0.0 {
                        normal
                    } else {
                        (size * 1.2).max(size)
                    }
                }
                Some(explicit) => explicit.max(size),
            }
        };
        let preserve = style.white_space.starts_with("pre");
        let nowrap = style.white_space == "nowrap" || style.white_space == "pre";
        let normalized = normalized_text(text, &style.white_space);

        if nowrap || available_width.is_none() {
            if preserve && normalized.contains('\n') {
                let mut max_width = 0.0f64;
                let mut first_ascent = 0.0f64;
                let mut height = 0.0f64;
                for line in normalized.split('\n') {
                    let (width, ascent, descent) = self.shape(line, style);
                    max_width = max_width.max(width);
                    if first_ascent == 0.0 {
                        first_ascent = ascent;
                    }
                    height += line_height_of(ascent, descent);
                }
                return TextMeasure {
                    width: max_width,
                    height,
                    ascent: first_ascent,
                };
            }
            let (width, ascent, descent) = self.shape(&normalized, style);
            return TextMeasure {
                width,
                height: line_height_of(ascent, descent),
                ascent,
            };
        }

        let limit = available_width.unwrap_or(f64::INFINITY);
        let mut lines: Vec<String> = Vec::new();
        for hard_line in normalized.split('\n') {
            let mut current = String::new();
            for word in hard_line.split(' ').filter(|word| !word.is_empty()) {
                let candidate = if current.is_empty() {
                    word.to_owned()
                } else {
                    format!("{current} {word}")
                };
                let (width, _, _) = self.shape(&candidate, style);
                if !current.is_empty() && width > limit {
                    lines.push(std::mem::take(&mut current));
                    current = word.to_owned();
                } else {
                    current = candidate;
                }
            }
            lines.push(current);
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        let mut max_width = 0.0f64;
        let mut first_ascent = size * 0.8;
        let mut height = 0.0f64;
        for line in &lines {
            let (width, ascent, descent) = self.shape(line, style);
            max_width = max_width.max(width);
            first_ascent = ascent;
            height += line_height_of(ascent, descent);
        }
        TextMeasure {
            width: max_width,
            height,
            ascent: first_ascent,
        }
    }
}

pub struct SharedLayout {
    pub tree: BoxTree,
    pub coverage: GlyphCoverage,
    pub probe_missing: usize,
}

/// Run the shared layout engine with GPUI measurement. Fixed Hangul, CJK and emoji
/// probes are shaped first so glyph coverage is checked even for documents without them.
pub fn layout_shared(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    text_system: Rc<WindowTextSystem>,
) -> Result<SharedLayout, String> {
    let source: SourceModel = serde_json::from_value(model.clone())
        .map_err(|error| format!("model does not parse as schema v1: {error}"))?;
    let component_id = component
        .map(str::to_owned)
        .or_else(|| source.components.first().map(|entry| entry.id.clone()))
        .ok_or_else(|| "model has no components".to_owned())?;
    let coverage = GlyphCoverage::default();
    let mut measurer = GpuiTextMeasurer::new(text_system, coverage.clone());
    for probe in ["한국어", "中文漢字", "😀"] {
        let style = TextStyle {
            font: dui_layout::TextFont {
                family: "system-ui".to_owned(),
                size: 16.0,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
            },
            line_height: None,
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        };
        measurer.measure(probe, &style, None);
    }
    let probe_missing = coverage.missing.get();
    let input = LayoutInput {
        component: component_id,
        width: env.width as f64,
        height: env.height as f64,
        root_font_size: Some(env.root_font_size as f64),
        font_scale: Some(env.font_scale as f64),
        color_scheme: Some(env.color_scheme.clone()),
    };
    let tree = layout_model(&source, &input, &mut measurer).map_err(|error| error.to_string())?;
    Ok(SharedLayout {
        tree,
        coverage,
        probe_missing,
    })
}

pub fn flatten_boxes(tree: &BoxTree, context: Option<&SharedPaintContext>) -> Vec<LayoutBox> {
    let mut out: BTreeMap<String, LayoutBox> = BTreeMap::new();
    fn walk(
        node: &BoxNode,
        context: Option<&SharedPaintContext>,
        inside_closed_select: bool,
        out: &mut BTreeMap<String, LayoutBox>,
    ) {
        if node.kind == "placeholder" {
            // Placeholder strips are renderer artifacts, not semantic elements; like the
            // legacy element recorder and the web oracle, they export no geometry box.
            for child in &node.children {
                walk(child, context, inside_closed_select, out);
            }
            return;
        }
        let closed_select = context
            .and_then(|context| context.nodes.get(&node.id))
            .is_some_and(select_is_closed);
        let suppressed = inside_closed_select || closed_select;
        out.insert(
            node.id.clone(),
            LayoutBox {
                id: node.id.clone(),
                x: if inside_closed_select {
                    0.0
                } else {
                    node.x as f32
                },
                y: if inside_closed_select {
                    0.0
                } else {
                    node.y as f32
                },
                width: if inside_closed_select {
                    0.0
                } else {
                    node.width as f32
                },
                height: if inside_closed_select {
                    0.0
                } else {
                    node.height as f32
                },
            },
        );
        for child in &node.children {
            walk(child, context, suppressed, out);
        }
    }
    walk(&tree.root, context, false, &mut out);
    if let Some(context) = context {
        fn zero_model_descendants(node: &Value, out: &mut BTreeMap<String, LayoutBox>) {
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if child.get("kind").and_then(Value::as_str) == Some("element")
                    && let Some(id) = child.get("id").and_then(Value::as_str)
                {
                    out.entry(id.to_owned()).or_insert_with(|| LayoutBox {
                        id: id.to_owned(),
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                    });
                }
                zero_model_descendants(child, out);
            }
        }
        for node in context.nodes.values() {
            if select_is_closed(node) {
                zero_model_descendants(node, &mut out);
            }
        }
    }
    out.into_values().collect()
}

pub struct SharedPaintContext {
    pub(crate) styles: BTreeMap<String, BTreeMap<String, crate::RValue>>,
    pub(crate) nodes: BTreeMap<String, Value>,
}

fn collect_shared_styles(
    node: &Value,
    parent_values: &BTreeMap<String, crate::RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    context: &mut SharedPaintContext,
) {
    let kind = node.get("kind").and_then(Value::as_str).unwrap_or_default();
    match kind {
        "element" | "layer" => {
            let mut computed: ComputedStyle = compute_style(node, parent_values, tokens, env);
            apply_ua_defaults(node, &mut computed);
            if let Some(id) = node.get("id").and_then(Value::as_str) {
                context
                    .styles
                    .insert(id.to_owned(), computed.values.clone());
                context.nodes.insert(id.to_owned(), node.clone());
            }
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                collect_shared_styles(child, &computed.values, tokens, env, context);
            }
        }
        "text" | "placeholder" => {
            if let Some(id) = node.get("id").and_then(Value::as_str) {
                context.styles.insert(id.to_owned(), parent_values.clone());
                context.nodes.insert(id.to_owned(), node.clone());
            }
        }
        "fragment" => {
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                collect_shared_styles(child, parent_values, tokens, env, context);
            }
        }
        _ => {}
    }
}

pub fn shared_paint_context(model: &Value, env: &RenderEnv) -> Option<SharedPaintContext> {
    let tokens = crate::collect_tokens(model);
    let inherited = crate::document_inherited_values(model, &tokens, env);
    let root = model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| components.first())
        .and_then(|component| component.get("root"))?;
    let mut context = SharedPaintContext {
        styles: BTreeMap::new(),
        nodes: BTreeMap::new(),
    };
    collect_shared_styles(root, &inherited, &tokens, env, &mut context);
    Some(context)
}

fn keyword<'a>(values: &'a BTreeMap<String, crate::RValue>, name: &str) -> Option<&'a str> {
    match values.get(name) {
        Some(crate::RValue::Keyword(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn number(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<f64> {
    match values.get(name) {
        Some(crate::RValue::Number(value)) => Some(*value),
        _ => None,
    }
}

fn length_px_value(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<f32> {
    crate::px_length_value(values.get(name)?)
}

fn color_value(values: &BTreeMap<String, crate::RValue>, name: &str) -> Option<u32> {
    match values.get(name) {
        Some(crate::RValue::Color(color)) => Some(*color),
        _ => None,
    }
}

fn corner_radii(values: &BTreeMap<String, crate::RValue>) -> Corners<Pixels> {
    let uniform = length_px_value(values, "borderRadius").unwrap_or(0.0);
    let corner = |name: &str| px(length_px_value(values, name).unwrap_or(uniform).max(0.0));
    Corners {
        top_left: corner("borderTopLeftRadius"),
        top_right: corner("borderTopRightRadius"),
        bottom_right: corner("borderBottomRightRadius"),
        bottom_left: corner("borderBottomLeftRadius"),
    }
}

/// CSS caps corner radii at half the box dimensions; expanded models carry the unclamped
/// pill value (INT_MAX px), which GPU rasterization cannot represent.
fn clamped_radii(
    values: &BTreeMap<String, crate::RValue>,
    rect: Bounds<Pixels>,
) -> Corners<Pixels> {
    let radii = corner_radii(values);
    let cap = f32::from(rect.size.width.min(rect.size.height)) / 2.0;
    let clamp = |radius: Pixels| px(f32::from(radius).min(cap));
    Corners {
        top_left: clamp(radii.top_left),
        top_right: clamp(radii.top_right),
        bottom_right: clamp(radii.bottom_right),
        bottom_left: clamp(radii.bottom_left),
    }
}

fn frame(node: &BoxNode) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

fn with_opacity(color: Hsla, opacity: f32) -> Hsla {
    if opacity >= 1.0 {
        color
    } else {
        color.opacity(opacity)
    }
}

const CONTROL_BOX_PROPERTIES: &[&str] = &[
    "background",
    "backgroundColor",
    "fillLayers",
    "borderColor",
    "borderStyle",
    "borderWidth",
    "borderTopColor",
    "borderTopStyle",
    "borderTopWidth",
    "borderRightColor",
    "borderRightStyle",
    "borderRightWidth",
    "borderBottomColor",
    "borderBottomStyle",
    "borderBottomWidth",
    "borderLeftColor",
    "borderLeftStyle",
    "borderLeftWidth",
    "borderRadius",
    "borderTopLeftRadius",
    "borderTopRightRadius",
    "borderBottomLeftRadius",
    "borderBottomRightRadius",
    "boxShadow",
];

fn control_is_styled(node: &Value) -> bool {
    node.get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|declaration| {
            let property = declaration
                .get("property")
                .and_then(Value::as_str)
                .unwrap_or_default();
            CONTROL_BOX_PROPERTIES.contains(&property)
        })
}

/// Whether a form control keeps native-looking chrome: it must be a control element with
/// no author box styling and an `appearance` that is absent, `auto` or a native keyword.
/// Everything else is painted as a plain CSS box.
fn control_native_chrome(node: &Value, values: &BTreeMap<String, crate::RValue>) -> bool {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if !matches!(
        tag,
        "button" | "input" | "select" | "textarea" | "meter" | "progress"
    ) {
        return false;
    }
    if control_is_styled(node) {
        return false;
    }
    !matches!(keyword(values, "appearance"), Some("none"))
}

fn quad(rect: Bounds<Pixels>, radii: Corners<Pixels>, background: Hsla) -> gpui::PaintQuad {
    let mut quad = fill(rect, background);
    quad.corner_radii = radii;
    quad
}

fn paint_fill(
    node: &BoxNode,
    values: &BTreeMap<String, crate::RValue>,
    env: &RenderEnv,
    opacity: f32,
    window: &mut Window,
) {
    let rect = frame(node);
    let radii = clamped_radii(values, rect);
    if let Some(color) =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"))
    {
        window.paint_quad(quad(rect, radii, with_opacity(hsla(color), opacity)));
    }
    if let Some(crate::RValue::FillLayers(layers)) = values.get("fillLayers") {
        paint_fill_layers(rect, layers, values, env, window);
    }
}

fn paint_border(
    node: &BoxNode,
    values: &BTreeMap<String, crate::RValue>,
    opacity: f32,
    window: &mut Window,
) {
    let rect = frame(node);
    let border_width = |side: &str| {
        length_px_value(values, &format!("border{side}Width"))
            .or_else(|| length_px_value(values, "borderWidth"))
            .unwrap_or(0.0)
    };
    let widths = Edges {
        top: px(border_width("Top")),
        right: px(border_width("Right")),
        bottom: px(border_width("Bottom")),
        left: px(border_width("Left")),
    };
    let max_width = [
        f32::from(widths.top),
        f32::from(widths.right),
        f32::from(widths.bottom),
        f32::from(widths.left),
    ]
    .into_iter()
    .fold(0.0f32, f32::max);
    let style_visible = |side: &str| {
        let style = keyword(values, &format!("border{side}Style"))
            .or_else(|| keyword(values, "borderStyle"))
            .unwrap_or("none");
        style != "none" && style != "hidden"
    };
    if max_width <= 0.0 {
        return;
    }
    if !(style_visible("Top")
        && style_visible("Right")
        && style_visible("Bottom")
        && style_visible("Left"))
    {
        return;
    }
    let color = color_value(values, "borderTopColor")
        .or_else(|| color_value(values, "borderColor"))
        .unwrap_or(0x000000ff);
    let mut quad = fill(rect, Hsla::transparent_black());
    quad.corner_radii = clamped_radii(values, rect);
    quad.border_widths = widths;
    quad.border_color = with_opacity(hsla(color), opacity);
    quad.border_style = BorderStyle::Solid;
    window.paint_quad(quad);
}

fn rasterize_svg(svg: &str, target_width: f32) -> Option<Arc<gpui::RenderImage>> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let svg_width = tree.size().width();
    if svg_width <= 0.0 {
        return None;
    }
    // Rasterize into the backing-pixel width of the destination box so the image stays
    // sharp on Retina captures; the sprite is then painted into the exact logical rect.
    let scale = ((target_width * 2.0) / svg_width).clamp(0.01, 64.0);
    let width = (svg_width * scale).ceil().max(1.0) as u32;
    let height = (tree.size().height() * scale).ceil().max(1.0) as u32;
    if width > 4096 || height > 4096 {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut buffer = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
        pixmap.width(),
        pixmap.height(),
        pixmap.take(),
    )?;
    // tiny-skia pixmaps are premultiplied RGBA; convert to the straight-alpha BGRA byte
    // order the sprite atlas expects.
    for pixel in buffer.chunks_exact_mut(4) {
        let alpha = pixel[3] as u32;
        if alpha > 0 && alpha < 255 {
            for channel in pixel.iter_mut().take(3) {
                *channel = ((*channel as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    Some(Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(image::Frame::new(buffer), 1),
    )))
}

fn paint_image_node(
    node: &BoxNode,
    model_node: &Value,
    values: &BTreeMap<String, crate::RValue>,
    env: &RenderEnv,
    window: &mut Window,
) {
    let rect = frame(node);
    if rect.size.width <= px(0.0) || rect.size.height <= px(0.0) {
        return;
    }
    let tag = model_node
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if tag == "svg" {
        let color = color_value(values, "color");
        if let Ok(svg) = serialized_inline_svg(model_node, color)
            && let Some(image) = rasterize_svg(&svg, f32::from(rect.size.width))
        {
            let _ = window.paint_image(rect, rect, Corners::all(px(0.0)), image, 0, false);
        }
        return;
    }
    if tag == "img"
        && let Some(path) = proven_image_path(model_node, env)
        && let Ok(bytes) = std::fs::read(path)
        && let Some(image) = crate::decode_fill_image(&bytes)
    {
        let _ = window.paint_image(rect, rect, Corners::all(px(0.0)), image, 0, false);
    }
}

fn paint_fragment(
    node: &BoxNode,
    fragment: &dui_layout::TextLineFragment,
    context: &SharedPaintContext,
    opacity: f32,
    coverage: &GlyphCoverage,
    window: &mut Window,
    cx: &mut App,
) {
    if fragment.text.is_empty() {
        return;
    }
    let empty = BTreeMap::new();
    let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
    let owner = context.styles.get(owner_id).unwrap_or(&empty);
    let fallback = context.styles.get(&node.id).unwrap_or(&empty);
    let color = color_value(owner, "color")
        .or_else(|| color_value(fallback, "color"))
        .unwrap_or(0x000000ff);
    let ink = with_opacity(hsla(color), opacity);
    let decoration = keyword(owner, "textDecorationLine").unwrap_or("none");
    let mut runs = fallback_text_runs(
        window.text_system(),
        &fragment.text,
        &fragment.style.font.family,
        fragment.style.font.weight,
        fragment.style.font.italic,
    );
    for run in &mut runs {
        run.color = ink;
        if decoration == "underline" {
            run.underline = Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(ink),
                wavy: false,
            });
        }
        if decoration == "line-through" {
            run.strikethrough = Some(StrikethroughStyle {
                thickness: px(1.0),
                color: Some(ink),
            });
        }
    }
    let size = fragment.style.font.size.max(0.0) as f32;
    let line = window.text_system().shape_line(
        SharedString::from(fragment.text.clone()),
        px(size),
        &runs,
        None,
    );
    coverage.count_line(&line);
    // The fragment baseline is exact shared-layout output. Painting with a line height of
    // ascent + descent gives zero padding inside GPUI's line painter, so the glyph
    // baseline lands exactly at origin.y + ascent; choosing origin.y = baseline - ascent
    // therefore honors the fragment baseline without any re-alignment.
    let ascent = line.ascent;
    let descent = line.descent;
    let origin: Point<Pixels> = point(
        px((node.x + fragment.x) as f32),
        px((node.y + fragment.baseline) as f32 - f32::from(ascent)),
    );
    let _ = line.paint(origin, ascent + descent, TextAlign::Left, None, window, cx);
}

fn control_display_text(node: &Value) -> Option<String> {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    match tag {
        "input" | "textarea" => {
            let value = literal_prop(node, "value").and_then(|value| match value {
                Value::String(text) => Some(text),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            });
            value.or_else(|| {
                literal_prop(node, "placeholder").and_then(|value| match value {
                    Value::String(text) => Some(text),
                    _ => None,
                })
            })
        }
        "select" => selected_option_text(node).and_then(Result::ok),
        _ => crate::descendant_text(node)
            .ok()
            .filter(|text| !text.is_empty()),
    }
}

fn select_is_closed(node: &Value) -> bool {
    if node.get("tag").and_then(Value::as_str) != Some("select") {
        return false;
    }
    let multiple = matches!(literal_prop(node, "multiple"), Some(Value::Bool(true)));
    let size = literal_prop(node, "size")
        .and_then(|value| match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.parse::<f64>().ok(),
            _ => None,
        })
        .unwrap_or(1.0);
    !multiple && size <= 1.0
}

fn paint_control_chrome(node: &BoxNode, model_node: &Value, window: &mut Window) {
    let rect = frame(node);
    let tag = model_node
        .get("tag")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let input_type = literal_prop(model_node, "type")
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "text".to_owned());
    let bordered = |background: u32, radius: f32| gpui::PaintQuad {
        bounds: rect,
        corner_radii: Corners::all(px(radius)),
        background: hsla(background).into(),
        border_widths: Edges::all(px(1.0)),
        border_color: hsla(0x8e8e93ff),
        border_style: BorderStyle::Solid,
    };
    match tag {
        "button" | "select" => {
            window.paint_quad(bordered(0xecececff, 6.0));
        }
        "input" if input_type == "checkbox" => {
            window.paint_quad(bordered(0xffffffff, 3.0));
        }
        "input" if input_type == "radio" => {
            let radius = f32::from(rect.size.width.min(rect.size.height)) / 2.0;
            window.paint_quad(bordered(0xffffffff, radius));
        }
        "input" | "textarea" => {
            window.paint_quad(bordered(0xffffffff, 5.0));
        }
        "progress" | "meter" => {
            window.paint_quad(quad(rect, Corners::all(px(2.0)), hsla(0xe5e5eaff)));
            let value = literal_prop(model_node, "value")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let max = literal_prop(model_node, "max")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .max(f64::EPSILON);
            let ratio = (value / max).clamp(0.0, 1.0) as f32;
            if ratio > 0.0 {
                window.paint_quad(quad(
                    Bounds {
                        origin: rect.origin,
                        size: size(rect.size.width * ratio, rect.size.height),
                    },
                    Corners::all(px(2.0)),
                    hsla(0x0a84ffff),
                ));
            }
        }
        _ => {}
    }
}

fn paint_control_text(
    node: &BoxNode,
    text: String,
    values: &BTreeMap<String, crate::RValue>,
    opacity: f32,
    coverage: &GlyphCoverage,
    window: &mut Window,
    cx: &mut App,
) {
    let weight = number(values, "fontWeight").unwrap_or(400.0);
    let italic = keyword(values, "fontStyle") == Some("italic");
    let size = length_px_value(values, "fontSize").unwrap_or(13.0);
    let ink = with_opacity(
        hsla(color_value(values, "color").unwrap_or(0x000000ff)),
        opacity,
    );
    let mut runs = fallback_text_runs(window.text_system(), &text, "system-ui", weight, italic);
    for run in &mut runs {
        run.color = ink;
    }
    let line = window
        .text_system()
        .shape_line(SharedString::from(text), px(size), &runs, None);
    coverage.count_line(&line);
    let rect = frame(node);
    let line_height = line.ascent + line.descent;
    let spare = f32::from(rect.size.height) - f32::from(line_height);
    let inset = length_px_value(values, "paddingStart")
        .or_else(|| length_px_value(values, "paddingLeft"))
        .unwrap_or(0.0)
        + length_px_value(values, "borderLeftWidth")
            .or_else(|| length_px_value(values, "borderWidth"))
            .unwrap_or(0.0);
    let end_inset = length_px_value(values, "paddingEnd")
        .or_else(|| length_px_value(values, "paddingRight"))
        .unwrap_or(0.0)
        + length_px_value(values, "borderRightWidth")
            .or_else(|| length_px_value(values, "borderWidth"))
            .unwrap_or(0.0);
    let available = (f32::from(rect.size.width) - inset - end_inset).max(0.0);
    let text_width = f32::from(line.width);
    let x_offset = match keyword(values, "textAlign") {
        Some("center") => (available - text_width).max(0.0) / 2.0,
        Some("right") | Some("end") => (available - text_width).max(0.0),
        _ => 0.0,
    };
    let y = rect.origin.y + px(spare.max(0.0) / 2.0);
    let origin = point(rect.origin.x + px(inset + x_offset), y);
    let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
}

struct SharedPainter<'a> {
    context: &'a SharedPaintContext,
    env: &'a RenderEnv,
    coverage: &'a GlyphCoverage,
}

impl<'a> SharedPainter<'a> {
    fn paint_box(&self, node: &BoxNode, window: &mut Window, cx: &mut App) {
        if node.width <= 0.0 && node.height <= 0.0 {
            return;
        }
        let empty = BTreeMap::new();
        let values = self.context.styles.get(&node.id).unwrap_or(&empty);
        let clips =
            |axis: &str| matches!(keyword(values, axis), Some("hidden" | "clip" | "scroll"));
        let rect = frame(node);
        if clips("overflowX") || clips("overflowY") {
            window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                window.paint_layer(|window| {
                    self.paint_box_contents(node, values, window, cx);
                });
            });
        } else {
            self.paint_box_contents(node, values, window, cx);
        }
    }

    fn paint_box_contents(
        &self,
        node: &BoxNode,
        values: &BTreeMap<String, crate::RValue>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let opacity = number(values, "opacity").unwrap_or(1.0).clamp(0.0, 1.0) as f32;
        let model_node = self.context.nodes.get(&node.id);
        let tag = model_node
            .and_then(|entry| entry.get("tag"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let native = model_node
            .map(|entry| control_native_chrome(entry, values))
            .unwrap_or(false);
        if node.kind == "placeholder" {
            let rect = frame(node);
            let mut marker = gpui::outline(rect, hsla(0xd97706ff), BorderStyle::Dashed);
            marker.background = hsla(0xd9770622).into();
            window.paint_quad(marker);
        } else if native {
            if let Some(entry) = model_node {
                paint_control_chrome(node, entry, window);
            }
        } else if node.kind != "text" {
            paint_fill(node, values, self.env, opacity, window);
        }
        if (tag == "svg" || tag == "img")
            && let Some(entry) = model_node
        {
            paint_image_node(node, entry, values, self.env, window);
        }
        for fragment in &node.text_lines {
            paint_fragment(
                node,
                fragment,
                self.context,
                opacity,
                self.coverage,
                window,
                cx,
            );
        }
        let control_text_tag = matches!(tag.as_str(), "input" | "textarea" | "select");
        if node.text_lines.is_empty()
            && (native || control_text_tag)
            && let Some(entry) = model_node
            && let Some(text) = control_display_text(entry)
            && !text.is_empty()
        {
            paint_control_text(node, text, values, opacity, self.coverage, window, cx);
        }
        let mut zindexed: Vec<(i64, usize, &BoxNode)> = node
            .children
            .iter()
            .enumerate()
            .map(|(index, child)| {
                let empty = BTreeMap::new();
                let child_values = self.context.styles.get(&child.id).unwrap_or(&empty);
                (
                    number(child_values, "zIndex").unwrap_or(0.0) as i64,
                    index,
                    child,
                )
            })
            .collect();
        zindexed.sort_by_key(|(z, index, _)| (*z, *index));
        for (_, _, child) in zindexed {
            if tag == "select" && model_node.map(select_is_closed).unwrap_or(false) {
                continue;
            }
            self.paint_box(child, window, cx);
        }
        if !native && node.kind != "placeholder" && node.kind != "text" {
            paint_border(node, values, opacity, window);
        }
    }
}

/// Element painting the shared-layout box tree. The canvas fills the viewport; every box
/// and text fragment is painted at its exact computed viewport coordinates in tree order
/// with z-index sorting, matching the shared-engine contract.
pub fn render_shared_tree(
    tree: &BoxTree,
    context: &SharedPaintContext,
    env: &RenderEnv,
    coverage: GlyphCoverage,
    background: u32,
) -> gpui::AnyElement {
    let tree = tree.clone();
    let styles = SharedPaintContext {
        styles: context.styles.clone(),
        nodes: context.nodes.clone(),
    };
    let env = env.clone();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, cx| {
            window.paint_quad(fill(bounds, hsla(background)));
            let painter = SharedPainter {
                context: &styles,
                env: &env,
                coverage: &coverage,
            };
            painter.paint_box(&tree.root, window, cx);
        },
    );
    canvas.size_full().into_any_element()
}

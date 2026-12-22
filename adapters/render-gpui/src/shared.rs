//! Shared `dui-layout` painting path.
//!
//! The shared engine computes every box once; this module measures text with GPUI's own
//! text system so measurement and painting agree, then paints the supplied boxes and
//! `textLines` fragments exactly at their given viewport coordinates. It performs no
//! re-layout, re-wrapping or re-alignment of its own.

use crate::decoration::DecoratingBox;
use crate::paint_order::{Chain, Effect, Painted, Step, Styles};
use crate::vector_image::Vector;
use crate::{
    ComputedStyle, LayoutBox, RenderEnv, apply_ua_defaults, compute_style_in, hsla, literal_prop,
    resolve_style_value, selected_option_text, serialized_inline_svg_in_box,
};
use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::drawing_text::DrawingTextLayouts;
use dui_layout::{
    BorderSide, BoxNode, BoxTree, EdgeSizes, LayoutInput, LengthUnitsById, TextLineFragment,
    TextMeasure, TextMeasurer, TextStyle, layout_model_with_units,
};
use gpui::prelude::*;
use gpui::{
    App, BorderStyle, Bounds, ContentMask, Corners, Edges, Font, FontFallbacks, FontFeatures,
    FontStyle, FontWeight, Hsla, Pixels, Point, SharedString, TextRun, Window, WindowTextSystem,
    fill, point, px, size,
};
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

use paint_units::ElementUnits;

mod blur_style;
mod border_image;
mod box_extras;
pub(crate) mod box_shadow;
mod box_shape;
#[cfg(test)]
mod box_tests;
mod broken_image;
mod caret;
mod clip_coverage;
mod clip_path;
pub(crate) mod content_limits;
mod control_parts;
pub(crate) mod control_text;
mod control_value;
mod corner_shape;
mod draw_composite;
mod draw_filter;
mod draw_shadow;
pub(crate) mod drawing;
mod edge_cutout;
pub(crate) mod edge_fade;
mod elevation;
mod first_line;
mod focus_ring;
pub(crate) mod font_values;
mod foreground;
mod fragment_parts;
mod media_controls;
pub use font_values::report_layout;
mod gap_rule;
mod gap_segments;
mod generic_family;
mod glyph_baseline;
mod glyph_ink;
mod group;
mod image_content;
mod image_loads;
mod image_slice;
mod image_view_box;
mod invisible_marks;
mod layout_placed;
mod lighting;
mod line_pattern;
mod line_rules;
mod line_style;
pub(crate) mod marker_image;
mod native_controls;
mod native_paint;
pub(crate) mod paint_units;
mod pixel_snapping;
mod platform_effects;
mod popover_arrow;
mod projected_layer;
mod repeated_copy;
pub(crate) use repeated_copy::copy_opacity;
mod symbol_image;
#[cfg(not(target_family = "wasm"))]
pub(crate) use text_font::installed_fonts;
mod scroll_indicators;
mod shadow_edges;
mod text_font;
mod vertical_metrics;

pub(crate) mod vector_values;
mod warped_fill;

#[cfg(target_family = "wasm")]
const PLATFORM_SANS_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_SANS_FAMILY: &str = ".SystemUIFont";
/// The generic `sans-serif` family: Chrome draws it in Arial, while `system-ui` is the
/// platform UI font.
#[cfg(target_family = "wasm")]
const GENERIC_SANS_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const GENERIC_SANS_FAMILY: &str = "Arial";
#[cfg(target_family = "wasm")]
const PLATFORM_MONO_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_MONO_FAMILY: &str = "Menlo";
#[cfg(target_family = "wasm")]
const PLATFORM_SERIF_FAMILY: &str = "Roboto";
#[cfg(not(target_family = "wasm"))]
const PLATFORM_SERIF_FAMILY: &str = "Times New Roman";

fn shared_family_names(stack: &str, web: bool) -> Vec<String> {
    let stack = &generic_family::chrome_family_stack(stack);
    let mut families = Vec::new();
    for raw in stack.split(',') {
        let name = raw.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" => {
                PLATFORM_SANS_FAMILY.to_owned()
            }
            "sans-serif" => GENERIC_SANS_FAMILY.to_owned(),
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
    // A browser ends every list with its standard font.
    if web {
        if !families
            .iter()
            .any(|family| family == text_font::STANDARD_FAMILY)
        {
            families.push(text_font::STANDARD_FAMILY.to_owned());
        }
    } else if families.is_empty() {
        families.push(GENERIC_SANS_FAMILY.to_owned());
    }
    families
}

/// A family list as installed names for SVG text, the way the box painter's text reads it.
fn svg_font_family(stack: &str) -> String {
    shared_family_names(stack, true)
        .iter()
        .map(|name| format!("'{}'", name.replace('\'', "")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The installed family a generic family name (or, for `""`, the browser's standard font)
/// is drawn in, as the box painter's text draws it.
pub(crate) fn generic_family(name: &str) -> String {
    shared_family_names(name, true)
        .into_iter()
        .next()
        .unwrap_or_else(|| GENERIC_SANS_FAMILY.to_owned())
}

#[cfg(target_family = "wasm")]
const PLATFORM_TEXT_FALLBACKS: &[&str] = &["Roboto", "Droid Sans Fallback"];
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

fn shared_text_families(stack: &str, web: bool) -> Vec<String> {
    let mut families = shared_family_names(stack, web);
    // CSS Fonts 4 §5.3: after the list the browser asks the system for a font that has the
    // character and suits the first one, such as a Korean serif next to Times. The font
    // system does the same for text it is given in the first font.
    if web && cfg!(not(target_family = "wasm")) {
        return families;
    }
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

fn cascading_gpui_font(
    family: &str,
    weight: f64,
    italic: bool,
    families: &[String],
    variant_numeric: Option<&str>,
) -> Font {
    let mut font = exact_gpui_font(family, weight, italic);
    if variant_numeric == Some("tabular-nums") {
        font.features = FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)]));
    }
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
    }) || text_font::resolves(text_system, family)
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

/// The font that draws one character: an installed family, or a prepared page face with the
/// `font-feature-settings` of its rule.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    family: String,
    page_features: Option<Vec<(String, u32)>>,
}

/// The font of `family` that draws `character`, if it has a glyph for it.
fn drawn_by(
    text_system: &WindowTextSystem,
    family: &str,
    request: Option<&crate::page_fonts::Request>,
    font: &dui_layout::TextFont,
    character: char,
) -> Option<Drawn> {
    use crate::page_fonts::Choice;
    let installed = |name: &str| {
        font_supports_char(text_system, name, font.weight, font.italic, character).then(|| Drawn {
            family: name.to_owned(),
            page_features: None,
        })
    };
    match request.filter(|_| crate::page_fonts::is_alias(family)) {
        Some(request) => match crate::page_fonts::choose(text_system, family, request, character) {
            Choice::Face { family, features } => Some(Drawn {
                family,
                page_features: Some(features),
            }),
            Choice::Absent => None,
            Choice::Installed(name) => installed(&name),
        },
        None => installed(family),
    }
}

/// The runs of `text`: each character in the first family of the list that has a glyph for
/// it, a page family's characters in the face [`crate::page_fonts`] chooses.
fn fallback_text_runs(
    text_system: &WindowTextSystem,
    text: &str,
    font: &dui_layout::TextFont,
    web: bool,
) -> Vec<TextRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let families = shared_text_families(&font.family, web);
    let is_alias = |family: &String| crate::page_fonts::is_alias(family);
    let request = families
        .iter()
        .any(is_alias)
        .then(|| crate::page_fonts::Request::of(font));
    let available_families: Vec<String> = families
        .iter()
        .filter(|candidate| is_alias(candidate) || family_is_available(text_system, candidate))
        .cloned()
        .collect();
    let installed: Vec<String> = available_families
        .iter()
        .filter(|family| !is_alias(family))
        .cloned()
        .collect();
    let default = Drawn {
        family: installed
            .first()
            .cloned()
            .unwrap_or_else(|| PLATFORM_SANS_FAMILY.to_owned()),
        page_features: None,
    };
    let mut pieces: Vec<(Drawn, String)> = Vec::new();
    let mut current: Option<Drawn> = None;
    let mut current_text = String::new();
    for character in text.chars() {
        let selected = if joins_neighboring_glyphs(character) && current.is_some() {
            current.clone()
        } else {
            available_families
                .iter()
                .find_map(|family| drawn_by(text_system, family, request.as_ref(), font, character))
        };
        if selected != current && !current_text.is_empty() {
            pieces.push((
                current.clone().unwrap_or_else(|| default.clone()),
                std::mem::take(&mut current_text),
            ));
        }
        current = selected;
        current_text.push(character);
    }
    if !current_text.is_empty() {
        pieces.push((current.unwrap_or_else(|| default.clone()), current_text));
    }
    let variant_numeric = font.variant_numeric.as_deref();
    pieces
        .into_iter()
        .map(|(drawn, piece)| {
            let font = match drawn.page_features {
                // A prepared face is its own family of one face, with synthetic styles
                // already in its outlines.
                Some(features) => {
                    let mut gpui_font = cascading_gpui_font(
                        &drawn.family,
                        400.0,
                        false,
                        &installed,
                        variant_numeric,
                    );
                    gpui_font.features = merged_features(&gpui_font.features, &features);
                    gpui_font
                }
                None => cascading_gpui_font(
                    &drawn.family,
                    text_font::matched_weight(text_system, &drawn.family, font.weight, font.italic),
                    font.italic,
                    &installed,
                    variant_numeric,
                ),
            };
            text_run(font, piece.len())
        })
        .collect()
}

/// `base` features with `over` laid on top, tag by tag (CSS Fonts 4 §7.2: the property's
/// `font-feature-settings` come after the rule's).
fn merged_features(base: &FontFeatures, over: &[(String, u32)]) -> FontFeatures {
    let mut merged: Vec<(String, u32)> = base.tag_value_list().to_vec();
    for (tag, value) in over {
        merged.retain(|(other, _)| other != tag);
        merged.push((tag.clone(), *value));
    }
    FontFeatures(Arc::new(merged))
}

fn styled_runs(
    system: &WindowTextSystem,
    text: &str,
    style: &TextStyle,
    web: bool,
) -> Vec<TextRun> {
    let font = &style.font;
    let mut runs = fallback_text_runs(system, text, font, web);
    if !font.features.is_empty() {
        let features: Vec<(String, u32)> = font
            .features
            .iter()
            .map(|feature| (feature.tag.clone(), feature.value))
            .collect();
        for run in &mut runs {
            run.font.features = merged_features(&run.font.features, &features);
        }
    }
    runs
}

fn tracked_width(
    width: Pixels,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<dui_layout::GlyphShape>,
) -> f64 {
    let mut width = f64::from(f32::from(width));
    if let Some(shape) = shape {
        width = match shape.fixed_advance {
            Some(advance) => advance * text.graphemes(true).count() as f64,
            None => width * shape.scale_x,
        };
    }
    if spacing == 0.0 {
        return (width + dui_layout::word_spacing_advance(text, word_spacing)).max(0.0);
    }
    (width
        + spacing * text.graphemes(true).count() as f64
        + dui_layout::word_spacing_advance(text, word_spacing))
    .max(0.0)
}

fn scale_fixed_advance(font: &mut dui_layout::TextFont, scale: f64) {
    if let Some(shape) = &mut font.glyphs {
        shape.fixed_advance = shape.fixed_advance.map(|advance| advance * scale);
    }
}

// GPUI caches untracked layouts. Preserve their shaping and move whole clusters
// in paint order, even when the shaper returns descending source indices.
fn tracked_layout(
    layout: &gpui::LineLayout,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<dui_layout::GlyphShape>,
) -> gpui::LineLayout {
    let shape = shape.unwrap_or_default();
    let starts: Vec<_> = text.grapheme_indices(true).collect();
    let mut previous: Option<usize> = None;
    let mut offset = 0.0;
    // Where the font puts the cluster, and how many clusters are before it.
    let (mut cluster_start, mut clusters) = (0.0, 0usize);
    let mut runs = layout.runs.clone();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            let cluster = starts.partition_point(|&(i, _)| i <= glyph.index);
            if let Some(last) = previous
                && last != cluster
            {
                offset += spacing;
                if let Some((_, part)) = last.checked_sub(1).and_then(|index| starts.get(index)) {
                    offset += dui_layout::word_spacing_advance(part, word_spacing);
                }
            }
            let at = f64::from(f32::from(glyph.position.x));
            if previous != Some(cluster) {
                clusters += usize::from(previous.is_some());
                cluster_start = at;
            }
            previous = Some(cluster);
            let at = match shape.fixed_advance {
                Some(advance) => advance * clusters as f64 + (at - cluster_start) * shape.scale_x,
                None => at * shape.scale_x,
            };
            glyph.position.x = px((at + offset) as f32);
        }
        run.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
    }
    gpui::LineLayout {
        width: px(tracked_width(layout.width, text, spacing, word_spacing, Some(shape)) as f32),
        runs,
        font_size: layout.font_size,
        ascent: layout.ascent,
        descent: layout.descent,
        len: layout.len,
    }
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
    /// The model comes from web sources: see [`text_font::is_web`].
    web: bool,
}

/// The text of one line without its preserved line breaks. They end a line and draw
/// nothing, and GPUI's single-line shaper rejects them.
fn line_glyphs(text: &str) -> Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        Cow::Owned(text.replace(['\n', '\r'], ""))
    } else {
        Cow::Borrowed(text)
    }
}

impl GpuiTextMeasurer {
    fn new(text_system: Rc<WindowTextSystem>, coverage: GlyphCoverage, web: bool) -> Self {
        Self {
            text_system,
            coverage,
            web,
        }
    }

    /// The width of a piece of text and the room its lines need over and under the baseline
    /// with `line-height: normal`.
    fn shape(&self, text: &str, style: &TextStyle) -> (f64, f64, f64) {
        if text.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let glyphs = line_glyphs(text);
        if glyphs.is_empty() {
            // A line break alone has the font's metrics and no advance.
            let (_, over, under) = self.shape(" ", style);
            return (0.0, over, under);
        }
        let text = glyphs.as_ref();
        let size = text_font::glyph_size(style);
        let runs = styled_runs(&self.text_system, text, style, self.web);
        let line =
            self.text_system
                .shape_line(SharedString::from(text.to_owned()), px(size), &runs, None);
        self.coverage.count_line(&line);
        // CSS letter-spacing applies after every typographic character, including the last.
        let width = tracked_width(
            line.width,
            text,
            style.font.letter_spacing,
            style.font.word_spacing,
            style.font.glyphs,
        );
        let (over, under) =
            text_font::line_extent(&self.text_system, &line, &runs, style, self.web);
        (width, over, under)
    }
}

fn normalized_text(text: &str, white_space: &str) -> String {
    if white_space.starts_with("pre") {
        return text.to_owned();
    }
    let mut output = String::new();
    let mut pending_space = false;
    for character in text.chars() {
        if matches!(character, ' ' | '\t' | '\r' | '\n' | '\x0c') {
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
    if text.starts_with([' ', '\t', '\r', '\n', '\x0c']) && !output.starts_with(' ') {
        output.insert(0, ' ');
    }
    output
}

impl TextMeasurer for GpuiTextMeasurer {
    fn symbol_extent(
        &mut self,
        symbol: &dui_core::source_model::Symbol,
        weight: f64,
        variant: &str,
    ) -> Option<(f64, f64)> {
        crate::symbol::system_extent(symbol, weight as f32, variant)
    }

    fn hyphenation(&mut self, word: &str, language: &str) -> Option<Vec<usize>> {
        crate::hyphenation::places(word, language)
    }

    fn has_glyph_for(&mut self, feature: &str, ch: char, style: &TextStyle) -> bool {
        text_font::has_glyph_for(&self.text_system, style, self.web, feature, ch)
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let (_, over, under) = self.shape(text, style);
        (over + under > 0.0).then_some((over, under))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let font = text_font::first_metrics(&self.text_system, style, self.web);
        (font.ascent + font.descent > 0.0).then_some((font.ascent, font.descent))
    }

    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let mut chars = text.chars();
        let (Some(glyph), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let runs = styled_runs(&self.text_system, text, style, self.web);
        let size = px(style.font.size.max(0.0) as f32);
        let line =
            self.text_system
                .shape_line(SharedString::from(text.to_owned()), size, &runs, None);
        let (left, right) = text_font::glyph_ink(&self.text_system, &line, glyph)?;
        Some((f32::from(left).into(), f32::from(right).into()))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> dui_layout::FontMetrics {
        // The cap height and x-height of the first available font, as the font tables
        // give them (CSS Values §6.1.1 `cap` and `ex`), and the advances of its `0` and `水`.
        // A font without the glyph uses 0.5em for `ch` and 1em for `ic`.
        let size = px(style.font.size.max(0.0) as f32);
        let first = styled_runs(&self.text_system, "x", style, self.web)
            .first()
            .map(|run| self.text_system.resolve_font(&run.font));
        let metric = |value: Pixels| Some(f64::from(f32::from(value))).filter(|value| *value > 0.0);
        let em = style.font.size.max(0.0);
        let advance = |glyph: char, fallback: f64| {
            first
                .and_then(|id| self.text_system.advance(id, size, glyph).ok())
                .and_then(|advance| metric(advance.width))
                .unwrap_or(fallback)
        };
        let zero_advance = Some(advance('0', em * 0.5));
        let water_advance = Some(advance('水', em));
        let water_height = first.and_then(|id| match self.text_system.advance(id, size, '水') {
            Ok(_) => vertical_metrics::upright_advance(&self.text_system, '水', style, self.web),
            Err(_) => Some(em),
        });
        dui_layout::FontMetrics {
            normal_line_height: Some(text_font::first_line_extent(
                &self.text_system,
                style,
                self.web,
            ))
            .map(|(over, under)| over + under)
            .filter(|height| *height > 0.0),
            cap_height: first.and_then(|id| metric(self.text_system.cap_height(id, size))),
            x_height: first.and_then(|id| metric(self.text_system.x_height(id, size))),
            zero_advance,
            water_advance,
            water_height,
            em_box_descent: text_font::em_box_descent(&self.text_system, style, self.web),
            glyph_extent: text_font::glyph_extent(&self.text_system, style, self.web),
        }
    }

    fn upright_advance(&mut self, ch: char, style: &TextStyle) -> Option<f64> {
        vertical_metrics::upright_advance(&self.text_system, ch, style, self.web)
    }

    fn field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        text_font::field_character_widths(&self.text_system, style, self.web)
    }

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
                    let normal = ascent + descent;
                    if normal > 0.0 {
                        normal
                    } else {
                        (size * 1.2).max(size)
                    }
                }
                Some(explicit) => explicit.max(0.0),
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
    pub missing_by_probe: BTreeMap<&'static str, usize>,
    /// What the font, line and container units of each element are worth.
    units: Rc<LengthUnitsById>,
    /// The page's own fonts, alive while this layout is drawn.
    pub fonts: crate::page_fonts::PageFonts,
    /// The text boxes of each element's drawing, broken into lines.
    drawing_text: Rc<DrawingTextLayouts>,
}

impl SharedLayout {
    /// What painting this layout of the model needs. Unlike [`shared_paint_context`] it
    /// knows the lengths in units of fonts, lines and query containers.
    pub fn paint_context(&self, model: &Value, env: &RenderEnv) -> Option<SharedPaintContext> {
        let model = self.fonts.page_model(model);
        let mut context = paint_context(
            &model,
            env,
            Some(&self.tree.component),
            (self.units.clone(), self.drawing_text.clone()),
        )?;
        first_line::locate(&mut context, &self.tree.root);
        native_paint::follow_containers(&self.tree.root, &mut context);
        Some(context)
    }

    /// Report each page face that did not load and each `@font-face` rule that takes no part.
    pub fn report_page_fonts(&self, report: &mut crate::RenderReport) {
        for issue in self.fonts.report() {
            report.push(issue);
        }
    }
}

/// Run the shared layout engine with GPUI measurement. Fixed Hangul, CJK and emoji
/// probes are shaped first so glyph coverage is checked even for documents without them.
pub fn layout_shared(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    text_system: Rc<WindowTextSystem>,
) -> Result<SharedLayout, String> {
    let fonts = crate::page_fonts::PageFonts::load(model, env);
    let page_model = fonts.page_model(model);
    let model = &*page_model;
    let source: SourceModel = serde_json::from_value(model.clone())
        .map_err(|error| format!("model does not parse as schema v1: {error}"))?;
    let component_id = component
        .map(str::to_owned)
        .or_else(|| source.components.first().map(|entry| entry.id.clone()))
        .ok_or_else(|| "model has no components".to_owned())?;
    let coverage = GlyphCoverage::default();
    let mut measurer =
        GpuiTextMeasurer::new(text_system, coverage.clone(), text_font::is_web(model));
    let mut missing_by_probe = BTreeMap::new();
    for probe in ["한국어", "中文漢字", "😀"] {
        let style = TextStyle {
            font: dui_layout::TextFont {
                family: "system-ui".to_owned(),
                size: 16.0,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
                word_spacing: 0.0,
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                ..Default::default()
            },
            line_height: None,
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        };
        let before = coverage.missing.get();
        measurer.measure(probe, &style, None);
        missing_by_probe.insert(probe, coverage.missing.get() - before);
    }
    let probe_missing = coverage.missing.get();
    let input = LayoutInput {
        component: component_id,
        width: env.width as f64,
        height: env.height as f64,
        root_font_size: Some(env.root_font_size as f64),
        font_scale: Some(env.font_scale as f64),
        zoom: None,
        color_scheme: Some(env.color_scheme.clone()),
    };
    let (tree, units) = layout_model_with_units(&source, &input, &mut measurer)
        .map_err(|error| error.to_string())?;
    let drawing_text = source
        .components
        .iter()
        .find(|entry| entry.id == tree.component)
        .map(|entry| dui_layout::drawing_text::lay_out_drawings(&entry.root, &mut measurer))
        .unwrap_or_default();
    Ok(SharedLayout {
        tree,
        units: Rc::new(units),
        drawing_text: Rc::new(drawing_text),
        coverage,
        probe_missing,
        missing_by_probe,
        fonts,
    })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutEvidenceBox {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub border: EdgeSizes,
    pub padding: EdgeSizes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_lines: Vec<TextLineFragment>,
}

fn flatten_evidence(
    tree: &BoxTree,
    context: Option<&SharedPaintContext>,
) -> Vec<LayoutEvidenceBox> {
    let mut out: BTreeMap<String, LayoutEvidenceBox> = BTreeMap::new();
    fn walk(
        node: &BoxNode,
        context: Option<&SharedPaintContext>,
        inside_closed_select: bool,
        page: Option<&dui_layout::transform::Homography>,
        out: &mut BTreeMap<String, LayoutEvidenceBox>,
    ) {
        // Boxes report their painted bounds, as getBoundingClientRect does: the border box
        // through the nearest transform's page matrix.
        let page = node.transform.as_ref().map(|t| &t.page).or(page);
        if node.kind == "placeholder" {
            // Placeholder strips are renderer artifacts, not semantic elements; like the
            // legacy element recorder and the web oracle, they export no geometry box.
            for child in &node.children {
                walk(child, context, inside_closed_select, page, out);
            }
            return;
        }
        let (x, y, width, height) = page
            .and_then(|page| dui_layout::transform::painted_bounds(node, page))
            .unwrap_or((node.x, node.y, node.width, node.height));
        let closed_select = context
            .and_then(|context| context.nodes.get(&node.id))
            .is_some_and(select_is_closed);
        let suppressed = inside_closed_select || closed_select;
        out.insert(
            node.id.clone(),
            LayoutEvidenceBox {
                id: node.id.clone(),
                kind: node.kind.clone(),
                tag: node.tag.clone(),
                x: if inside_closed_select { 0.0 } else { x as f32 },
                y: if inside_closed_select { 0.0 } else { y as f32 },
                width: if inside_closed_select {
                    0.0
                } else {
                    width as f32
                },
                height: if inside_closed_select {
                    0.0
                } else {
                    height as f32
                },
                border: node.border,
                padding: node.padding,
                text_lines: node.text_lines.clone(),
            },
        );
        for child in &node.children {
            walk(child, context, suppressed, page, out);
        }
    }
    // The boxes of the frame that is painted: scroll containers at their initial offset
    // and sticky boxes where they stick.
    walk(
        &dui_layout::scrolled(&tree.root),
        context,
        false,
        None,
        &mut out,
    );
    if let Some(context) = context {
        fn zero_model_descendants(node: &Value, out: &mut BTreeMap<String, LayoutEvidenceBox>) {
            for child in crate::drawn_children(node) {
                if child.get("kind").and_then(Value::as_str) == Some("element")
                    && let Some(id) = child.get("id").and_then(Value::as_str)
                {
                    out.entry(id.to_owned())
                        .or_insert_with(|| LayoutEvidenceBox {
                            id: id.to_owned(),
                            kind: "element".to_owned(),
                            tag: child.get("tag").and_then(Value::as_str).map(str::to_owned),
                            x: 0.0,
                            y: 0.0,
                            width: 0.0,
                            height: 0.0,
                            border: EdgeSizes::default(),
                            padding: EdgeSizes::default(),
                            text_lines: Vec::new(),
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

/// Full shared-layout evidence exported for proof oracles: the same box geometry used by
/// painting, plus resolved border/padding edges and node-relative text fragments.
pub fn flatten_layout_evidence(
    tree: &BoxTree,
    context: Option<&SharedPaintContext>,
) -> Vec<LayoutEvidenceBox> {
    flatten_evidence(tree, context)
}

pub fn flatten_boxes(tree: &BoxTree, context: Option<&SharedPaintContext>) -> Vec<LayoutBox> {
    flatten_evidence(tree, context)
        .into_iter()
        .map(|node| LayoutBox {
            id: node.id,
            x: node.x,
            y: node.y,
            width: node.width,
            height: node.height,
        })
        .collect()
}

#[derive(Clone, Default)]
pub struct SharedPaintContext {
    pub(crate) archive_only: bool,
    images: Rc<RefCell<Images>>,
    // Inline fragment owners can be absent from the layout box hierarchy.
    scroll_x: RefCell<BTreeMap<String, f64>>,
    clips: BTreeMap<String, Vec<sm::ClipShapeClip>>,
    opacities: BTreeMap<String, f32>,
    pub(crate) styles: BTreeMap<String, BTreeMap<String, crate::RValue>>,
    /// The element that holds each element and text node.
    parents: BTreeMap<String, String>,
    /// The boxes whose decoration lines cross each text node, outermost first.
    decorations: BTreeMap<String, Vec<Rc<DecoratingBox>>>,
    /// The model comes from web sources: see [`text_font::is_web`].
    web: bool,
    pub(crate) nodes: BTreeMap<String, Value>,
    units: Rc<LengthUnitsById>,
    /// The text boxes of each element's drawing, as layout broke them into lines.
    pub(crate) drawing_text: Rc<DrawingTextLayouts>,
    pub(crate) marker_color_overrides: BTreeMap<String, u32>,
    pub(crate) unresolved_marker_colors: BTreeSet<String>,
    /// The `::first-line` colour of each element that has one (CSS Pseudo-Elements 4 §2.2),
    /// and of the box that holds its first line once the layout is known
    /// ([`first_line::locate`]).
    first_line_colors: BTreeMap<String, first_line::FirstLine>,
    /// Elements that declare their own colour, which a first-line colour does not reach.
    declared_colors: BTreeSet<String>,
    /// The elements around each text node whose text clip or colour filter applies to
    /// its glyphs, outermost first.
    inline_effects: BTreeMap<String, Vec<String>>,
    // The chain while the styles are collected.
    effect_chain: Vec<String>,
    /// A hash of each node's style, opacity and image, made once for the cache keys of
    /// the CPU groups (see `group::describe`).
    style_keys: Rc<RefCell<BTreeMap<String, u64>>>,
}

// Most boxes only need the tag for painting and the location for inspection.
// Cloning every ancestor's children here retains overlapping copies of the tree.
fn paint_node(node: &Value) -> Value {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if tag == "video"
        && let Some(poster) = node.pointer("/props/poster")
    {
        // The poster is the picture of a video that does not play.
        let mut shown = node.clone();
        shown["props"]["src"] = poster.clone();
        return shown;
    }
    if is_control_tag(tag) || is_image(node) || media_controls::has_panel(node) {
        // Controls read option/descendant text.
        return node.clone();
    }
    // The marker carries the image of a `list-style-image` marker.
    let mut kept: serde_json::Map<_, _> = ["tag", "location", "marker", "particles"]
        .into_iter()
        .filter_map(|key| node.get(key).map(|value| (key.to_owned(), value.clone())))
        .collect();
    if tag == "fieldset" {
        // A disabled fieldset disables its controls, but not those of its first legend.
        let legend = crate::drawn_children(node)
            .find(|child| child.get("tag").and_then(Value::as_str) == Some("legend"));
        kept.insert("legend".into(), json_id(legend));
        if let Some(props) = node.get("props") {
            kept.insert("props".into(), props.clone());
        }
    }
    Value::Object(kept)
}

fn json_id(node: Option<&Value>) -> Value {
    node.and_then(|node| node.get("id"))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The `::first-line` colour of a fragment on the first line of `node`, unless an element
/// between the fragment's owner and `node` declares its own colour.
fn first_line_color(
    context: &SharedPaintContext,
    node: &BoxNode,
    fragment: &dui_layout::TextLineFragment,
    owner: &str,
) -> Option<u32> {
    if fragment.line != 0 {
        return None;
    }
    let entry = context.first_line_colors.get(&node.id)?;
    let mut id = owner;
    for _ in 0..256 {
        // The box with the line, or its host when the line is in an anonymous block.
        if id == node.id || id == entry.host {
            return Some(entry.color);
        }
        if context.declared_colors.contains(id) {
            return None;
        }
        id = context.parents.get(id)?;
    }
    None
}

/// Whether the node shows an image instead of its children: an image element, or a node of
/// another platform with the role of an image and a source.
fn is_image(node: &Value) -> bool {
    if drawing::has_drawing(node) || node.get("symbol").is_some() {
        return true;
    }
    match node.get("tag").and_then(Value::as_str) {
        Some("svg" | "img") => true,
        Some("video") => crate::string_prop(node, "poster").is_some_and(|url| !url.is_empty()),
        Some("input") => {
            crate::string_prop(node, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("image"))
        }
        Some(_) | None => {
            node.get("role").and_then(Value::as_str) == Some("image")
                && (crate::string_prop(node, "assetSrc").is_some()
                    || crate::string_prop(node, "src").is_some())
        }
    }
}

fn collect_parents(child: &Value, parent: &str, context: &mut SharedPaintContext) {
    if let Some(id) = child.get("id").and_then(Value::as_str) {
        context.parents.insert(id.to_owned(), parent.to_owned());
    }
    if child.get("kind").and_then(Value::as_str) == Some("fragment") {
        for child in child
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            collect_parents(child, parent, context);
        }
    }
}

/// `node` with its generated boxes attached (`Node::attach_generated_boxes`), the tree
/// layout draws, or `None` when it is not a source model node.
fn attached_first_letter(node: &Value) -> Option<Value> {
    let mut node: sm::Node = serde_json::from_value(node.clone()).ok()?;
    node.attach_generated_boxes();
    serde_json::to_value(node).ok()
}

fn collect_shared_styles(
    node: &Value,
    parent_opacity: f32,
    parent_values: &BTreeMap<String, crate::RValue>,
    decorations: &[Rc<DecoratingBox>],
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    context: &mut SharedPaintContext,
) {
    let kind = node.get("kind").and_then(Value::as_str).unwrap_or_default();
    // The first letter sits inside the element that holds the first text, as layout puts
    // it, and inherits colour, opacity and decorations from there (CSS Pseudo 4 §2.3).
    if node.pointer("/generatedBoxes/firstLetter").is_some()
        && let Some(attached) = attached_first_letter(node)
    {
        return collect_shared_styles(
            &attached,
            parent_opacity,
            parent_values,
            decorations,
            tokens,
            env,
            context,
        );
    }
    match kind {
        "element" | "layer" => {
            let units = context.units.clone();
            let own_units = |node: &Value| {
                node.get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| units.get(id))
                    .map_or(ElementUnits::Unknown, ElementUnits::Layout)
            };
            let mut computed: ComputedStyle =
                compute_style_in(node, parent_values, tokens, env, own_units(node));
            apply_ua_defaults(node, &mut computed);
            broken_image::cut_words(node, &mut computed.values);
            if !computed.values.contains_key("visibility")
                && let Some(visibility) = parent_values.get("visibility")
            {
                computed
                    .values
                    .insert("visibility".into(), visibility.clone());
            }
            let clips = clip_path::clips(&computed.values).unwrap_or_default();
            let opacity = if clips.iter().any(always_empty) {
                0.
            } else {
                crate::top_layer::inherited_opacity(&computed.values, parent_opacity)
            } * number(&computed.values, "opacity")
                .unwrap_or(1.)
                .clamp(0., 1.) as f32;
            if let Some(id) = node.get("id").and_then(Value::as_str) {
                if !clips.is_empty() {
                    context.clips.insert(id.into(), clips);
                }
                context.opacities.insert(id.into(), opacity);
                // The UA link colour is the element's own too: `::first-line` does not
                // recolour a link (Chrome 160 keeps it #0000ee).
                if crate::is_link(node) {
                    context.declared_colors.insert(id.to_owned());
                }
                if computed.declared.contains("color") {
                    context.declared_colors.insert(id.to_owned());
                    if node.get("tag").and_then(Value::as_str) == Some(sm::GENERATED_FIRST_LINE_TAG)
                        && let Some(host) = context.parents.get(id).cloned()
                        && let Some(color) = color_value(&computed.values, "color")
                    {
                        let entry = first_line::FirstLine {
                            color,
                            host: host.clone(),
                        };
                        context.first_line_colors.insert(host, entry);
                    }
                }
                context
                    .styles
                    .insert(id.to_owned(), computed.values.clone());
                // Attaching the boxes moves the first letter into a text child named after
                // the box (`Node::attach_generated_boxes`); an unattached model has none.
                if node.get("tag").and_then(Value::as_str) == Some(sm::GENERATED_FIRST_LETTER_TAG) {
                    let text = format!("{id}/text");
                    context.opacities.insert(text.clone(), opacity);
                    context.parents.insert(text.clone(), id.to_owned());
                    context.styles.insert(text, computed.values.clone());
                }
                // SVG painting walks the children of the drawing.
                let entry = if node["tag"] == "svg" {
                    vector_values::drawing(node, parent_values, tokens, env, &own_units, true)
                } else {
                    paint_node(node)
                };
                context.nodes.insert(id.to_owned(), entry);
                if node["tag"] == "fieldset" {
                    let content = dui_layout::fieldset_content_id(id);
                    let handed_down = computed
                        .values
                        .iter()
                        .filter(|(name, _)| crate::is_inherited(name))
                        .map(|(name, value)| (name.clone(), value.clone()))
                        .collect();
                    context.styles.insert(content.clone(), handed_down);
                    context.opacities.insert(content.clone(), opacity);
                    context.parents.insert(content, id.to_owned());
                }
                if let Some(color) = node.get("marker").and_then(|marker| marker.get("color")) {
                    match resolve_style_value(
                        color,
                        "color",
                        &computed.values,
                        tokens,
                        env,
                        env.root_font_size,
                        env.width,
                        0,
                    ) {
                        Ok(crate::RValue::Color(color)) => {
                            context.marker_color_overrides.insert(id.to_owned(), color);
                        }
                        Ok(crate::RValue::Keyword(keyword))
                            if keyword.eq_ignore_ascii_case("currentcolor") => {}
                        _ => {
                            context.unresolved_marker_colors.insert(id.to_owned());
                        }
                    }
                }
            }
            let decorations = crate::decoration::propagate(
                decorations,
                node.get("id").and_then(Value::as_str).unwrap_or_default(),
                &computed.values,
                node.get("tag")
                    .and_then(Value::as_str)
                    .is_some_and(is_control_tag),
            );
            let effect = node
                .get("id")
                .and_then(Value::as_str)
                .filter(|_| crate::effects::glyph_effect(&computed.values, env));
            if let Some(id) = effect {
                context.effect_chain.push(id.to_owned());
            }
            for child in crate::drawn_children(node) {
                if let Some(id) = node.get("id").and_then(Value::as_str) {
                    collect_parents(child, id, context);
                }
                collect_shared_styles(
                    child,
                    opacity,
                    &computed.values,
                    &decorations,
                    tokens,
                    env,
                    context,
                );
            }
            if effect.is_some() {
                context.effect_chain.pop();
            }
        }
        "text" | "placeholder" => {
            if let Some(id) = node.get("id").and_then(Value::as_str) {
                if !context.effect_chain.is_empty() {
                    let chain = context.effect_chain.clone();
                    context.inline_effects.insert(id.to_owned(), chain);
                }
                context.opacities.insert(id.into(), parent_opacity);
                context.styles.insert(id.to_owned(), parent_values.clone());
                if !decorations.is_empty() {
                    context
                        .decorations
                        .insert(id.to_owned(), decorations.to_vec());
                }
                context.nodes.insert(id.to_owned(), paint_node(node));
            }
        }
        "fragment" => {
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                collect_shared_styles(
                    child,
                    parent_opacity,
                    parent_values,
                    decorations,
                    tokens,
                    env,
                    context,
                );
            }
        }
        _ => {}
    }
}

pub fn shared_paint_context(model: &Value, env: &RenderEnv) -> Option<SharedPaintContext> {
    shared_component_paint_context(model, env, None)
}

pub fn shared_component_paint_context(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
) -> Option<SharedPaintContext> {
    paint_context(model, env, component, (Rc::default(), Rc::default()))
}

fn paint_context(
    model: &Value,
    env: &RenderEnv,
    component: Option<&str>,
    (units, drawing_text): (Rc<LengthUnitsById>, Rc<DrawingTextLayouts>),
) -> Option<SharedPaintContext> {
    let settled = crate::settled::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    let tokens = crate::collect_tokens(model);
    let inherited = crate::document_inherited_values(model, &tokens, env);
    let root = model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| {
            components
                .iter()
                .find(|entry| component.is_none_or(|id| entry["id"] == id))
        })
        .and_then(|component| component.get("root"))?;
    let mut context = SharedPaintContext {
        web: text_font::is_web(model),
        units,
        drawing_text,
        ..Default::default()
    };
    collect_shared_styles(root, 1., &inherited, &[], &tokens, env, &mut context);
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct EllipticalRadius {
    horizontal: f32,
    vertical: f32,
    /// The superellipse exponent of the corner curve; `None` is the round curve.
    curve: Option<f32>,
    /// How far a concave curve's anchor lies outside the box's corner, across the
    /// vertical and the horizontal side: the inner edge of a border keeps the outer anchor.
    beyond: (f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct EllipticalRadii {
    top_left: EllipticalRadius,
    top_right: EllipticalRadius,
    bottom_right: EllipticalRadius,
    bottom_left: EllipticalRadius,
}

fn scale_radii(mut radii: EllipticalRadii, width: f32, height: f32) -> EllipticalRadii {
    if width <= 0.0 || height <= 0.0 {
        return EllipticalRadii::default();
    }
    let mut scale = 1.0f32;
    for (sum, available) in [
        (
            radii.top_left.horizontal + radii.top_right.horizontal,
            width,
        ),
        (
            radii.bottom_left.horizontal + radii.bottom_right.horizontal,
            width,
        ),
        (radii.top_left.vertical + radii.bottom_left.vertical, height),
        (
            radii.top_right.vertical + radii.bottom_right.vertical,
            height,
        ),
    ] {
        if sum > available && sum > 0.0 {
            scale = scale.min(available / sum);
        }
    }
    for corner in [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ] {
        corner.horizontal *= scale;
        corner.vertical *= scale;
    }
    radii
}

fn radius_value(
    values: &BTreeMap<String, crate::RValue>,
    name: &str,
    width: f32,
    height: f32,
) -> Option<EllipticalRadius> {
    match values.get(name) {
        Some(crate::RValue::Length(crate::LengthValue::Px(radius))) => Some(EllipticalRadius {
            horizontal: radius.max(0.0),
            vertical: radius.max(0.0),
            curve: None,
            beyond: (0.0, 0.0),
        }),
        Some(crate::RValue::Length(crate::LengthValue::Fraction(fraction))) => {
            let fraction = fraction.max(0.0);
            Some(EllipticalRadius {
                horizontal: fraction * width,
                vertical: fraction * height,
                curve: None,
                beyond: (0.0, 0.0),
            })
        }
        _ => None,
    }
}

/// CSS caps corner radii by scaling every radius when adjacent sums overflow the box;
/// expanded models may carry the unclamped pill value (INT_MAX px), which GPU rasterization
/// cannot represent.
pub(super) fn elliptical_radii(
    values: &BTreeMap<String, crate::RValue>,
    rect: Bounds<Pixels>,
) -> EllipticalRadii {
    let width = f32::from(rect.size.width);
    let height = f32::from(rect.size.height);
    let uniform = radius_value(values, "borderRadius", width, height).unwrap_or_default();
    let corner = |name: &str, vertical: &str, shape: &str| {
        let round = radius_value(values, name, width, height).unwrap_or(uniform);
        let vertical = radius_value(values, vertical, width, height).unwrap_or(round);
        EllipticalRadius {
            curve: corner_shape::exponent(values, shape),
            vertical: vertical.vertical,
            ..round
        }
    };
    scale_radii(
        EllipticalRadii {
            top_left: corner(
                "borderTopLeftRadius",
                "borderTopLeftRadiusY",
                "cornerTopLeftShape",
            ),
            top_right: corner(
                "borderTopRightRadius",
                "borderTopRightRadiusY",
                "cornerTopRightShape",
            ),
            bottom_right: corner(
                "borderBottomRightRadius",
                "borderBottomRightRadiusY",
                "cornerBottomRightShape",
            ),
            bottom_left: corner(
                "borderBottomLeftRadius",
                "borderBottomLeftRadiusY",
                "cornerBottomLeftShape",
            ),
        },
        width,
        height,
    )
}

/// The radii as GPUI's rounded rectangles take them: circles of at most half the shorter
/// side. `None` for other corners, which are drawn as paths.
fn circular_radii(rect: Rect, radii: EllipticalRadii) -> Option<Corners<Pixels>> {
    let most = f32::from(rect.size.width.min(rect.size.height)) / 2. + 1e-3;
    let corners = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ];
    if corners.iter().all(|radius| {
        radius.horizontal == radius.vertical
            && radius.horizontal <= most
            && corner_shape::round(*radius)
    }) {
        Some(Corners {
            top_left: px(radii.top_left.horizontal),
            top_right: px(radii.top_right.horizontal),
            bottom_right: px(radii.bottom_right.horizontal),
            bottom_left: px(radii.bottom_left.horizontal),
        })
    } else {
        None
    }
}

fn contour_point(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn rounded_rectangle_contour(
    builder: &mut gpui::PathBuilder,
    rect: Bounds<Pixels>,
    radii: EllipticalRadii,
) {
    let points = contour_points(rect, radii);
    if let Some((first, rest)) = points.split_first() {
        builder.move_to(*first);
        for &point in rest {
            builder.line_to(point);
        }
    }
    builder.close();
}

/// The closed outline of a box with shaped corners, as points.
fn contour_points(rect: Bounds<Pixels>, radii: EllipticalRadii) -> Vec<Point<Pixels>> {
    let mut builder = Vec::new();
    let builder = &mut builder;
    let left = f32::from(rect.origin.x);
    let top = f32::from(rect.origin.y);
    let right = left + f32::from(rect.size.width);
    let bottom = top + f32::from(rect.size.height);
    fn corner_arc(
        builder: &mut Vec<Point<Pixels>>,
        center: Point<Pixels>,
        radius: EllipticalRadius,
        start_degrees: f32,
        end_degrees: f32,
        end: Point<Pixels>,
    ) {
        if radius.horizontal <= 0.0 || radius.vertical <= 0.0 {
            builder.push(end);
            return;
        }
        let steps = 32;
        for step in 1..steps {
            let angle = (start_degrees
                + (end_degrees - start_degrees) * step as f32 / steps as f32)
                .to_radians();
            let (x, y) = corner_shape::offset(angle, radius);
            builder.push(point(center.x + px(x), center.y + px(y)));
        }
        builder.push(end);
    }

    builder.push(contour_point(left + radii.top_left.horizontal, top));
    builder.push(contour_point(right - radii.top_right.horizontal, top));
    corner_arc(
        builder,
        contour_point(
            right - radii.top_right.horizontal,
            top + radii.top_right.vertical,
        ),
        radii.top_right,
        -90.0,
        0.0,
        contour_point(right, top + radii.top_right.vertical),
    );
    builder.push(contour_point(right, bottom - radii.bottom_right.vertical));
    corner_arc(
        builder,
        contour_point(
            right - radii.bottom_right.horizontal,
            bottom - radii.bottom_right.vertical,
        ),
        radii.bottom_right,
        0.0,
        90.0,
        contour_point(right - radii.bottom_right.horizontal, bottom),
    );
    builder.push(contour_point(left + radii.bottom_left.horizontal, bottom));
    corner_arc(
        builder,
        contour_point(
            left + radii.bottom_left.horizontal,
            bottom - radii.bottom_left.vertical,
        ),
        radii.bottom_left,
        90.0,
        180.0,
        contour_point(left, bottom - radii.bottom_left.vertical),
    );
    builder.push(contour_point(left, top + radii.top_left.vertical));
    corner_arc(
        builder,
        contour_point(
            left + radii.top_left.horizontal,
            top + radii.top_left.vertical,
        ),
        radii.top_left,
        180.0,
        270.0,
        contour_point(left + radii.top_left.horizontal, top),
    );
    std::mem::take(builder)
}

fn warp_contour(rect: Bounds<Pixels>, radii: EllipticalRadii) -> Vec<(f64, f64)> {
    crate::transform::points(&contour_points(rect, radii))
}

fn rounded_rectangle_path(rect: Bounds<Pixels>, radii: EllipticalRadii) -> Option<gpui::Path> {
    if let Some(path) = crate::transform::polygons(&[warp_contour(rect, radii)]) {
        return path;
    }
    let mut builder = gpui::PathBuilder::fill();
    rounded_rectangle_contour(&mut builder, rect, radii);
    builder.build().ok()
}

fn inset_border_radii(
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
    inner_width: f32,
    inner_height: f32,
) -> EllipticalRadii {
    let left = f32::from(widths.left);
    let right = f32::from(widths.right);
    let top = f32::from(widths.top);
    let bottom = f32::from(widths.bottom);
    let inset = corner_shape::inset;
    scale_radii(
        EllipticalRadii {
            top_left: inset(radii.top_left, left, top),
            top_right: inset(radii.top_right, right, top),
            bottom_right: inset(radii.bottom_right, right, bottom),
            bottom_left: inset(radii.bottom_left, left, bottom),
        },
        inner_width,
        inner_height,
    )
}

fn rounded_border_path(
    rect: Bounds<Pixels>,
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
) -> Option<gpui::Path> {
    let left_width = f32::from(widths.left);
    let top_width = f32::from(widths.top);
    let right_width = f32::from(widths.right);
    let bottom_width = f32::from(widths.bottom);
    let inner_width = (f32::from(rect.size.width) - left_width - right_width).max(0.0);
    let inner_height = (f32::from(rect.size.height) - top_width - bottom_width).max(0.0);
    let inner = Bounds {
        origin: point(rect.origin.x + widths.left, rect.origin.y + widths.top),
        size: size(px(inner_width), px(inner_height)),
    };
    let inner_radii = inset_border_radii(radii, widths, inner_width, inner_height);
    if let Some(path) =
        crate::transform::polygons(&[warp_contour(rect, radii), warp_contour(inner, inner_radii)])
    {
        return path;
    }
    let mut builder = gpui::PathBuilder::fill();
    rounded_rectangle_contour(&mut builder, rect, radii);
    rounded_rectangle_contour(&mut builder, inner, inner_radii);
    builder.build().ok()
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

fn is_control_tag(tag: &str) -> bool {
    matches!(
        tag,
        "button" | "input" | "select" | "textarea" | "meter" | "progress" | "datalist"
    )
}

/// Whether a form control keeps its native look. Everything else is painted as a plain CSS
/// box.
fn control_native_chrome(node: &Value, values: &BTreeMap<String, crate::RValue>) -> bool {
    native_controls::native(node, values)
        || control_value::is_bar(node) && control_value::native(node, values)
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
    let bounds = frame(node);
    if let Some(color) =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"))
    {
        let clip = keyword(values, "backgroundClip").unwrap_or("border-box");
        let (rect, radii) =
            warped_fill::color_area(node, values, clip, background_area(values, bounds, clip));
        let ink = with_opacity(hsla(color), opacity);
        if let Some(circular) = circular_radii(rect, radii) {
            crate::transform::fill_rect(window, rect, circular, ink);
        } else if let Some(path) = rounded_rectangle_path(rect, radii) {
            window.paint_path(path, ink);
        }
    }
    if let Some(crate::RValue::FillLayers(layers)) = values.get("fillLayers") {
        crate::fill_layers::paint(opacity, bounds, layers, values, env, window);
    } else if let Some(dots) = crate::fill_layers::dot_pattern(values) {
        crate::fill_layers::paint(opacity, bounds, &dots, values, env, window);
    }
}

/// The part of a box that a background clipped to one of its boxes covers. The inner boxes
/// have the inner corners (CSS Backgrounds 3 §3.7, §4.2). `kind` is a CSS keyword or the
/// model's name of the box.
pub(super) fn background_area(values: &Values, rect: Rect, kind: &str) -> (Rect, EllipticalRadii) {
    let kind = match kind {
        "padding-box" => "paddingBox",
        "content-box" => "contentBox",
        other => other,
    };
    let (left, right) = crate::fill_insets_for_box(values, kind, true);
    let (top, bottom) = crate::fill_insets_for_box(values, kind, false);
    let radii = elliptical_radii(values, rect);
    if (left, right, top, bottom) == (0., 0., 0., 0.) {
        return (rect, radii);
    }
    let widths = Edges {
        top: px(top),
        right: px(right),
        bottom: px(bottom),
        left: px(left),
    };
    let (mut inner, radii) = inset(rect, radii, widths);
    inner.size.width = inner.size.width.max(px(0.));
    inner.size.height = inner.size.height.max(px(0.));
    (inner, radii)
}

type Values = BTreeMap<String, crate::RValue>;
type Rect = Bounds<Pixels>;

fn edges(e: EdgeSizes) -> Edges<Pixels> {
    Edges {
        top: px(e.top as f32),
        right: px(e.right as f32),
        bottom: px(e.bottom as f32),
        left: px(e.left as f32),
    }
}

/// What the transforms and clips around an element do to paint that is exact only on an
/// upright plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Placed {
    /// The painter warps the paint: a transform does more than move and scale equally.
    warped: bool,
    /// Lengths change with their direction: a skew, unequal scales or a 3D transform.
    distorted: bool,
    /// The edges of a box are not parallel to those of the screen.
    turned: bool,
    /// An overflow clip has such edges.
    turned_clip: bool,
}

impl Placed {
    /// The state inside the transform list of an element.
    fn transformed(mut self, values: &Values) -> Self {
        for operation in crate::transform::operations(values) {
            if let Some(translate) = operation.get("translate") {
                let deep = translate.get("z").is_some();
                self.warped |= deep;
                self.distorted |= deep;
                self.turned |= deep;
            } else if let Some(scale) = operation.get("scale") {
                let even = scale.get("z").is_none() && scale.get("x") == scale.get("y");
                let mirrored = scale
                    .get("x")
                    .and_then(Value::as_f64)
                    .is_none_or(|x| x <= 0.0);
                self.warped |= !even || mirrored;
                self.distorted |= !even;
            } else if let Some(rotate) = operation.get("rotate") {
                let quarters = rotate
                    .get("degrees")
                    .and_then(Value::as_f64)
                    .is_some_and(|degrees| degrees % 90.0 == 0.0);
                self.warped = true;
                self.turned |= !quarters;
            } else if operation.get("offset").is_some() {
                // The offset transform of a motion path is a translation and a rotation.
                self.warped = true;
                self.turned = true;
            } else {
                self.warped = true;
                self.distorted = true;
                self.turned = true;
            }
        }
        self
    }
}

thread_local! {
    /// What is around the element being analysed.
    static PLACED: std::cell::Cell<Placed> = const {
        std::cell::Cell::new(Placed { warped: false, distorted: false, turned: false, turned_clip: false })
    };
}

/// Report what the transforms of an element and its ancestors do to paint that has no exact
/// form under them, then enter its subtree. Returns the state to restore.
pub(super) fn enter_transform(
    values: &Values,
    env: &RenderEnv,
    report: &mut crate::RenderReport,
) -> Placed {
    let outer = PLACED.with(std::cell::Cell::get);
    let mut placed = outer.transformed(values);
    let clips = ["overflowX", "overflowY", "overflow"]
        .iter()
        .any(|name| keyword(values, name).is_some_and(|s| s != "visible"));
    placed.turned_clip |= placed.turned && clips;
    // Broken borders and outlines are filled shapes, which every transform and clip keeps
    // exact. Broken text decorations are strokes, which GPUI draws with one width and cuts
    // only at the edges of a rectangle.
    if keyword(values, "textDecorationStyle")
        .is_some_and(|s| matches!(s, "dashed" | "dotted" | "wavy"))
    {
        if placed.distorted {
            report.push(crate::unsupported(
                "textDecorationStyle",
                "stroked lines under a distorting transform keep one width",
            ));
        } else if placed.turned_clip {
            report.push(crate::unsupported(
                "textDecorationStyle",
                "stroked lines are cut at the bounding box of a rotated clip, not at its edges",
            ));
        }
    }
    if placed.warped
        && let Some(reason) = clip_path::warped(values, env)
    {
        report.push(crate::unsupported("clipShape", reason));
    }
    if placed.warped && clips {
        for name in corner_shape::PROPERTIES {
            let concave = corner_shape::exponent(values, name).is_some_and(|n| n < 1.0);
            if concave {
                report.push(crate::unsupported(
                    name,
                    "under a rotation or a distorting transform a concave corner clips by its convex hull",
                ));
            }
        }
    }
    PLACED.with(|state| state.set(placed));
    outer
}

pub(super) fn leave_transform(outer: Placed) {
    PLACED.with(|state| state.set(outer));
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stroke<'a> {
    width: Pixels,
    style: &'a str,
    color: u32,
}

/// Whether the shared painter draws a property whose support depends on the assets or on
/// other values, and why not. `None` for the properties `paints_property` decides.
pub(super) fn support(
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    match property {
        "borderImage" => Some(border_image::support(values, Some(env))),
        "glyphSmoothing" => crate::glyph_smoothing::support(),
        _ => gap_rule::support(values, property)
            .or_else(|| clip_path::support(values, property, env))
            .or_else(|| crate::fill_layers::support(values, property))
            .or_else(|| image_content::support(values, property))
            .or_else(|| image_slice::support(values, property))
            .or_else(|| foreground::support(values, property, env))
            .or_else(|| box_shape::support(values, property, env))
            .or_else(|| edge_cutout::support(values, property))
            .or_else(|| symbol_image::support(property))
            .or_else(|| native_paint::support(values, property))
            .or_else(|| box_extras::support(values, property))
            .or_else(|| blur_style::support(values, property))
            .or_else(|| platform_effects::support(values, property))
            .or_else(|| font_values::support(values, property))
            .or_else(|| line_rules::support(values, property))
            .or_else(|| invisible_marks::support(values, property))
            .or_else(|| marker_image::support(property)),
    }
}

pub(super) fn paints_property(values: &Values, property: &str) -> bool {
    if content_limits::follows(values, property) {
        return true;
    }
    match property {
        // Paint transforms: see `crate::transform`.
        "transform"
        | "transformOriginX"
        | "transformOriginY"
        | "transformOriginZ"
        | "transformReferenceBox"
        | "perspectiveDistance"
        | "perspectiveOriginX"
        | "perspectiveOriginY"
        | "backFaceVisibility"
        // Motion path inputs: layout composes the offset transform into the box matrix.
        | "offsetPath"
        | "offsetDistance"
        | "offsetRotateMode"
        | "offsetRotateAngle"
        | "offsetAnchorX"
        | "offsetAnchorY"
        | "offsetPositionX"
        | "offsetPositionY" => true,
        // Layout orders the planes of a shared 3D context back to front, or reports the
        // intersecting ones, which keep tree order.
        "transformDepthMode" => true,
        // Layout composes the fit of the one child into its box matrix, or reports the box.
        "subtreeFit" => true,
        // Percentages count from the border box (CSS Backgrounds 3 §4.1).
        "borderRadius"
        | "borderTopLeftRadius"
        | "borderTopRightRadius"
        | "borderBottomRightRadius"
        | "borderBottomLeftRadius" => {
            matches!(values.get(property), Some(crate::RValue::Length(_)))
        }
        "borderTopLeftRadiusY"
        | "borderTopRightRadiusY"
        | "borderBottomRightRadiusY"
        | "borderBottomLeftRadiusY" => {
            keyword(values, property) == Some("auto")
                || matches!(values.get(property), Some(crate::RValue::Length(_)))
        }
        "textShadow" => matches!(values.get(property), Some(crate::RValue::TextShadows(_))),
        "wordSpacing" => matches!(
            values.get(property),
            Some(crate::RValue::Length(crate::LengthValue::Px(_)))
        ),
        "borderStyle" => [
            "borderStyle",
            "borderTopStyle",
            "borderRightStyle",
            "borderBottomStyle",
            "borderLeftStyle",
        ]
        .iter()
        .filter_map(|name| keyword(values, name))
        .all(|s| matches!(s, "none" | "hidden") || line_style::draws(s)),
        "borderColor"
        | "textDecorationColor"
        | "outlineColor"
        | "outlineOffset"
        | "outlineWidth"
        | "inlineTruncation"
        | "replacedContentFit"
        | "replacedContentPosition" => true,
        "outlineStyle" => {
            keyword(values, property)
                .is_some_and(|s| matches!(s, "none" | "auto") || line_style::draws(s))
        }
        "caretColor" | "caretShape" | "caretWidth" | "caretHeight" | "caretCornerRadius" => true,
        // No text is selected in the picture of a page.
        "selectionHighlightHeight" | "selectionHighlightWidth" => true,
        "tickMarks" | "tickMarkSide" => true,
        "boxShadow" => box_shadow::paints(values),
        property if box_shadow::PARTS.contains(&property) => true,
        "borderImage" => border_image::paints(values),
        // The native chrome draws the progress and meter value in the accent colour and
        // their track in the track colour. `auto` keeps the chrome's own colours.
        "accentColor" | "controlTrackColor" => match values.get(property) {
            Some(crate::RValue::Color(_)) => true,
            Some(crate::RValue::Keyword(keyword)) => {
                matches!(keyword.as_str(), "auto" | "currentcolor")
            }
            Some(_) => false,
            None => true,
        },
        property if corner_shape::PROPERTIES.contains(&property) => {
            corner_shape::paints(values, property)
        }
        "textFillColor" | "emptyCells" => true,
        // See `glyph_outline` and `glyph_paint`.
        "fontFeatures" | "fontSynthesisSmallCaps" | "fontSynthesisPosition" => true,
        "fontSynthesisWeight" | "fontSynthesisStyle" | "glyphSmoothing" | "glyphScaleX"
        | "glyphSkewX" | "fixedGlyphAdvance" => true,
        "tallScriptGlyphVariant" => keyword(values, property) != Some("compact"),
        // dui-layout already placed the boxes and text lines these styles move.
        "borderCollapse"
        | "borderSpacing"
        | "captionSide"
        | "tableLayout"
        | "textAlignLast"
        | "minLines"
        | "minLineBoxHeight"
        | "maxLineBoxHeight"
        | "balancedLineCount"
        | "containedIntrinsicWidth"
        | "containedIntrinsicHeight"
        // Layout and paint order apply the containing blocks and stacking contexts it makes.
        | "willChange"
        // dui-layout gives scroll containers their initial offset and places sticky boxes.
        | "initialScrollTarget"
        | "initialScrollPosition"
        | "scrollSnapType"
        | "scrollSnapAlign"
        | "scrollPaddingTop"
        | "scrollPaddingRight"
        | "scrollPaddingBottom"
        | "scrollPaddingLeft"
        | "scrollMarginTop"
        | "scrollMarginRight"
        | "scrollMarginBottom"
        | "scrollMarginLeft"
        // dui-layout places anchored boxes against their anchors.
        | "anchorName"
        | "anchorScope"
        | "placementAnchor"
        | "placementArea"
        | "placementFallbacks"
        | "placementFallbackOrder"
        | "textMask"
        // Layout picks the hyphens and the line breaks of the language.
        | "contentLanguage"
        | "hyphenation"
        | "hyphenationCharacter"
        | "hyphenationLimits"
        | "lineBreakStrictness"
        | "rubyAlign"
        | "textFit"
        | "textFitMinimumSize"
        | "textFitMaximumSize"
        | "rubyOverhang"
        | "fontExtentPadding"
        | "textWidthBasis"
        | "truncationTightening"
        | "leadingDistribution"
        | "lineSpacing"
        | "paragraphSpacing"
        | "textBoxTrim"
        | "textSpacingTrim"
        // Fragmentation and float shapes: dui-layout splits the boxes and lines over the
        // columns and shortens the lines beside a float shape. What it cannot place is
        // reported as unresolved on the box.
        | "breakBefore"
        | "breakAfter"
        | "breakInside"
        | "columnSpan"
        | "columnHeight"
        | "columnWrap"
        | "minimumLinesBeforeBreak"
        | "minimumLinesAfterBreak"
        | "wrapShape"
        | "wrapShapeMargin"
        // dui-layout crops the natural size of an img and gives the view box to the image
        // painter; on other elements it reports the crop as unresolved.
        | "imageCrop" => true,
        "rubyPosition" => keyword(values, property) != Some("inter-character"),
        "textBoxEdge" => {
            !keyword(values, property).is_some_and(|edge| edge.contains("ideographic-ink"))
        }
        // The text lines hold these too. What layout cannot place it reports on the box.
        "firstBaselineOffset"
        | "lastBaselineOffset"
        | "tabSize"
        | "tabStops"
        | "maxLines"
        | "blockEllipsis"
        | "baselineSource"
        | "textIndent"
        | "truncationPosition"
        | "whiteSpace"
        | "writingDirection"
        | "writingMode"
        | "verticalGlyphOrientation"
        | "combinedUprightText"
        | "listMarkerGap"
        | "listMarkerSize" => true,
        "bidiMode" => {
            !keyword(values, property).is_some_and(|mode| mode.contains("override"))
        }
        "textAutospace" => {
            !keyword(values, property).is_some_and(|value| {
                value
                    .split(' ')
                    .any(|part| matches!(part, "punctuation" | "replace"))
            })
        }
        "textJustify" => {
            !keyword(values, property).is_some_and(|value| value.contains("no-compress"))
        }
        // It only lets the cascade select the current marker; by itself it draws nothing.
        "scrollMarkers" => true,
        // dui-layout places these; the painter draws the boxes where it put them.
        property if layout_placed::PROPERTIES.contains(&property) => true,
        "contentVisibility" => keyword(values, property) == Some("hidden"),
        "scrollMarkerGroup" => keyword(values, property) == Some("none"),
        // dui-layout places top-layer boxes against the viewport and paint order draws them
        // last, but the `::backdrop` box behind them is not drawn.
        "topLayer" => keyword(values, property) == Some("none"),
        "overflowClipBox" | "overflowClipMargin" => true,
        "wrap" => matches!(
            keyword(values, property),
            Some("wrap" | "nowrap" | "wrap-reverse" | "balance" | "balance-reverse")
        ),
        "textDecorationLine" => keyword(values, property).is_some_and(|line| {
            line.split_whitespace()
                .all(|s| matches!(s, "none" | "underline" | "line-through" | "overline"))
        }),
        "overflowX" | "overflowY" | "overflow" => matches!(
            keyword(values, property),
            Some("auto" | "hidden" | "clip" | "scroll" | "visible")
        ),
        // CSS `line-height: normal` is dui-layout's unset line height. Shared
        // paint uses those fragment baselines. GPUI's own text-style default is
        // the golden ratio, so the legacy div path still reports this value.
        "lineHeight" => keyword(values, "lineHeight") == Some("normal"),
        // dui-layout rewrites uppercase, lowercase, and capitalize into the
        // text lines before measurement. Shared paint draws that text, and
        // control fallback text uses the same transform.
        "textTransform" => matches!(
            keyword(values, "textTransform"),
            Some("none" | "uppercase" | "lowercase" | "capitalize")
        ),
        "justifyItems" => matches!(
            keyword(values, "justifyItems"),
            Some("start" | "center" | "end" | "stretch")
        ),
        "justifySelf" => matches!(
            keyword(values, "justifySelf"),
            Some("auto" | "start" | "center" | "end" | "stretch")
        ),
        _ => {
            crate::decoration::paints(values, property) || crate::emphasis::paints(values, property)
        }
    }
}

fn stroke_color(values: &Values, name: &str) -> u32 {
    color_value(values, name)
        .or_else(|| color_value(values, "color"))
        .unwrap_or(0x000000ff)
}

/// Whether the box casts a shadow or has one inside.
pub(super) fn casts_shadow(values: &Values) -> bool {
    box_shadow::casts(values)
}

/// The used width of an outline: `medium` without a width of its own, and whole pixels from
/// one pixel on, as border widths are (CSS UI 4 §3.2, CSS Backgrounds 3 §3.3). `scale` is
/// the painted size of one CSS px.
fn outline_width(values: &Values, scale: f32) -> f32 {
    let width = match values.get("outlineWidth") {
        Some(crate::RValue::Keyword(name)) if name == "thin" => 1.,
        Some(crate::RValue::Keyword(name)) if name == "thick" => 5.,
        Some(value) => crate::px_length_value(value).map_or(3., |width| width / scale),
        None => 3.,
    };
    let width = if width > 0. && width.is_finite() {
        width.floor().max(1.)
    } else {
        0.
    };
    width * scale
}

/// The color a border side declares, or `None` for `currentcolor`.
fn border_color(values: &Values, side: &str) -> Option<u32> {
    let property = if values.contains_key(side) {
        side
    } else {
        "borderColor"
    };
    color_value(values, property)
}

fn border_sides(values: &Values, widths: Edges<Pixels>) -> [Stroke<'_>; 4] {
    let side = |style, color, width| {
        let style = keyword(values, style)
            .or_else(|| keyword(values, "borderStyle"))
            .unwrap_or("none");
        Stroke {
            width: if line_style::draws(style) {
                width
            } else {
                px(0.)
            },
            style,
            color: match (style, border_color(values, color)) {
                (_, Some(color)) => color,
                // Browsers draw the three-dimensional borders of a box without a border
                // color of its own in a light gray instead of `currentcolor`.
                ("inset" | "outset" | "groove" | "ridge", None) => 0xeeeeeeff,
                (_, None) => color_value(values, "color").unwrap_or(0x000000ff),
            },
        }
    };
    [
        side("borderTopStyle", "borderTopColor", widths.top),
        side("borderRightStyle", "borderRightColor", widths.right),
        side("borderBottomStyle", "borderBottomColor", widths.bottom),
        side("borderLeftStyle", "borderLeftColor", widths.left),
    ]
}

fn outline(
    values: &Values,
    rect: Rect,
    radii: EllipticalRadii,
    scale: f32,
) -> Option<(Rect, EllipticalRadii, Stroke<'_>)> {
    let style = keyword(values, "outlineStyle")?;
    if !line_style::draws(style) {
        return None;
    }
    let width = outline_width(values, scale);
    if width <= 0. {
        return None;
    }
    // Chrome drops the part of the offset below a whole pixel.
    let offset = length_px_value(values, "outlineOffset").unwrap_or(0.);
    let expansion = width + (offset / scale).trunc() * scale;
    let outer = rect.dilate(px(expansion));
    if outer.is_empty() {
        return None;
    }
    let mut radii = radii;
    for r in [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ] {
        *r = corner_shape::grown(*r, expansion);
    }
    Some((
        outer,
        scale_radii(radii, outer.size.width.into(), outer.size.height.into()),
        Stroke {
            style,
            width: px(width),
            color: stroke_color(values, "outlineColor"),
        },
    ))
}

fn inset(rect: Rect, radii: EllipticalRadii, widths: Edges<Pixels>) -> (Rect, EllipticalRadii) {
    let inner = rect.extend(widths.map(|w| -*w));
    (
        inner,
        inset_border_radii(
            radii,
            widths,
            inner.size.width.into(),
            inner.size.height.into(),
        ),
    )
}

// Split each rounded corner at its diagonal. Matching outer and inner contours
// give adjoining colors a common seam even when the side widths differ.
fn side_points(rect: Rect, radii: EllipticalRadii, side: usize) -> Vec<Point<Pixels>> {
    let mut points = corner_points(rect, radii, side, 0);
    points.extend(corner_points(rect, radii, side, 1));
    points
}

/// The half of the corner before (`end` 0) or after (`end` 1) a side that belongs to it.
/// A square corner is one point.
fn corner_points(
    rect: Rect,
    radii: EllipticalRadii,
    side: usize,
    end: usize,
) -> Vec<Point<Pixels>> {
    let corners = [
        (rect.origin, radii.top_left, 1., 1.),
        (rect.top_right(), radii.top_right, -1., 1.),
        (rect.bottom_right(), radii.bottom_right, -1., -1.),
        (rect.bottom_left(), radii.bottom_left, 1., -1.),
    ];
    let (corner, r, sx, sy) = corners[(side + end) % 4];
    if r.horizontal <= 0. || r.vertical <= 0. {
        return vec![corner];
    }
    let mut points: Vec<Point<Pixels>> = (0..=CORNER_STEPS)
        .map(|i| {
            let part = i as f32 / CORNER_STEPS as f32;
            let a = (225. + side as f32 * 90. + (end as f32 + part) * 45.).to_radians();
            let (x, y) = corner_shape::offset(a, r);
            corner + contour_point(sx * r.horizontal + x, sy * r.vertical + y)
        })
        .collect();
    // A curve anchored inside the box (an outline's) meets its side in a straight step.
    if r.beyond.0 < 0. || r.beyond.1 < 0. {
        let on_side = |mut p: Point<Pixels>| {
            if side.is_multiple_of(2) {
                p.y = corner.y;
            } else {
                p.x = corner.x;
            }
            p
        };
        if end == 0 {
            points.extend(points.last().copied().map(on_side));
        } else if let Some(&first) = points.first() {
            points.insert(0, on_side(first));
        }
    }
    points
}

/// The steps of half a corner: as fine as `contour_points`, so a line and its background
/// have the same edge.
const CORNER_STEPS: usize = 16;

fn paint_ring(
    rect: Rect,
    radii: EllipticalRadii,
    sides: [Stroke<'_>; 4],
    opacity: f32,
    window: &mut Window,
) {
    let [top, right, bottom, left] = sides.map(|s| s.width);
    let widths = Edges {
        top,
        right,
        bottom,
        left,
    };
    let Some(first) = sides.iter().find(|s| s.width > px(0.)) else {
        return;
    };
    if first.style == "solid"
        && sides
            .iter()
            .all(|s| s.width == px(0.) || (s.style == first.style && s.color == first.color))
    {
        let ink = with_opacity(hsla(first.color), opacity);
        if let Some(circular) = circular_radii(rect, radii) {
            let mut quad = quad(rect, circular, Hsla::transparent_black());
            quad.border_widths = widths;
            quad.border_color = ink;
            crate::transform::paint_quad(window, quad, None);
        } else if let Some(path) = rounded_border_path(rect, radii, widths) {
            window.paint_path(path, ink);
        }
        return;
    }
    let device = window.scale_factor();
    let rect = snap(rect, device);
    let bands: [Vec<line_style::Band>; 4] = std::array::from_fn(|index| {
        let side = sides[index];
        if side.width <= px(0.) || line_style::patterned(side.style) {
            Vec::new()
        } else {
            line_style::bands(
                side.style,
                side.color,
                index,
                f32::from(side.width) * device,
            )
        }
    });
    paint_bands(rect, radii, widths, &bands, opacity, window);
    let opaque = opacity >= 1.0 && sides.iter().all(|side| side.color & 0xff == 0xff);
    for group in line_pattern::shapes(rect, radii, sides, (device, opaque)) {
        let ink = with_opacity(hsla(group.color), opacity);
        let mut polygons = Vec::new();
        for shape in group.shapes {
            match shape {
                line_pattern::Shape::Dot(bounds, radius) => {
                    crate::transform::fill_rect(window, bounds, Corners::all(px(radius)), ink);
                }
                line_pattern::Shape::Polygon(points) => polygons.push(points),
            }
        }
        if !polygons.is_empty() {
            fill_polygons(&polygons, ink, window);
        }
    }
}

/// Fills closed contours by the even-odd rule, through the current transform.
pub(super) fn fill_polygons(contours: &[Vec<Point<Pixels>>], ink: Hsla, window: &mut Window) {
    if crate::transform::active() {
        let local: Vec<_> = contours
            .iter()
            .map(|points| crate::transform::points(points))
            .collect();
        if let Some(Some(path)) = crate::transform::polygons(&local) {
            window.paint_path(path, ink);
        }
        return;
    }
    let mut path = gpui::PathBuilder::fill();
    for points in contours {
        path.add_polygon(points, true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}

/// The banded sides of a line. Neighbouring sides with the same bands are one path, so no
/// seam shows between them.
fn paint_bands(
    rect: Rect,
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
    bands: &[Vec<line_style::Band>; 4],
    opacity: f32,
    window: &mut Window,
) {
    let joins = |index: usize| !bands[index].is_empty() && bands[index] == bands[(index + 1) % 4];
    let mut chains: Vec<Vec<usize>> = Vec::new();
    let ring = (0..4).all(joins);
    if ring {
        chains.push(vec![0, 1, 2, 3]);
    } else if let Some(start) = (0..4).find(|&index| !joins((index + 3) % 4)) {
        for step in 0..4 {
            let index = (start + step) % 4;
            if bands[index].is_empty() {
                continue;
            }
            match chains.last_mut() {
                Some(chain)
                    if chain
                        .last()
                        .is_some_and(|&last| (last + 1) % 4 == index && joins(last)) =>
                {
                    chain.push(index)
                }
                Some(_) | None => chains.push(vec![index]),
            }
        }
    }
    for chain in chains {
        let Some(&first) = chain.first() else {
            continue;
        };
        for &(from, to, color) in &bands[first] {
            let (outer, outer_radii) = inset(rect, radii, widths.map(|w| *w * from));
            let (inner, inner_radii) = inset(rect, radii, widths.map(|w| *w * to));
            let edge = |area: Rect, area_radii: EllipticalRadii| {
                let mut points: Vec<Point<Pixels>> = Vec::new();
                for &index in &chain {
                    for p in side_points(area, area_radii, index) {
                        if points.last() != Some(&p) {
                            points.push(p);
                        }
                    }
                }
                points
            };
            let mut contours = vec![edge(outer, outer_radii)];
            if ring {
                contours.push(edge(inner, inner_radii));
            } else {
                contours[0].extend(edge(inner, inner_radii).into_iter().rev());
            }
            fill_polygons(&contours, with_opacity(hsla(color), opacity), window);
        }
    }
}

fn paint_border(node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
    let rect = frame(node);
    paint_ring(
        rect,
        elliptical_radii(values, rect),
        border_sides(values, edges(node.border)),
        opacity,
        window,
    );
}

type Image = Arc<gpui::RenderImage>;

/// The columns and rows of a drawing, the bits of its unit and opacity, and the bits of
/// the content box it was laid out in.
type DrawnSize = (u32, u32, u32, u32, (u32, u32));

#[derive(Default)]
struct Images {
    assets: BTreeMap<String, Arc<[u8]>>,
    decoded: BTreeMap<(String, u32), Option<Image>>,
    /// SVG files of content images, by source.
    vectors: BTreeMap<String, Option<Rc<Vector>>>,
    /// Those files at the last size each was drawn at.
    drawn: BTreeMap<(String, u32), (u32, u32, Option<Image>)>,
    /// Pictures of icon sets, likewise.
    symbols: BTreeMap<String, ((u32, u32), Option<Image>)>,
    // Keep only the last zoom level of each inline SVG.
    svg: BTreeMap<String, (DrawnSize, Option<Image>)>,
    /// The visible texels of cropped images: see [`image_view_box`].
    parts: image_view_box::Parts,
}

impl SharedPaintContext {
    fn overflow_x<'a>(&'a self, node: &BoxNode) -> Option<&'a str> {
        let values = self.styles.get(&node.id)?;
        keyword(values, "overflowX").or_else(|| keyword(values, "overflow"))
    }

    fn content_right(&self, node: &BoxNode) -> f64 {
        let text = node
            .text_lines
            .iter()
            .map(|line| node.x + line.x + line.width);
        let children = node.children.iter().map(|child| {
            let border = child.x + child.width;
            if matches!(
                self.overflow_x(child),
                Some("auto" | "scroll" | "hidden" | "clip")
            ) {
                border
            } else {
                border.max(self.content_right(child))
            }
        });
        text.chain(children).fold(node.x, f64::max)
    }

    fn scroll_limit(&self, node: &BoxNode) -> f64 {
        let right = node.x + node.width - node.border.right - node.scrollbar.right;
        (self.content_right(node) - right).max(0.)
    }

    pub(crate) fn scroll_card(
        &self,
        root: &BoxNode,
        rect: Rect,
        zoom: f32,
        at: Point<Pixels>,
        delta: Pixels,
    ) -> bool {
        rect.contains(&at)
            && zoom > 0.
            && self.scroll_horizontal(
                root,
                (at - rect.origin) * (1. / zoom),
                f64::from(f32::from(delta) / zoom),
            )
    }

    /// Whether the element of a box has a transform of its own.
    fn transforms(&self, node: &BoxNode) -> bool {
        node.placed_transform.is_some()
            || self
                .styles
                .get(&node.id)
                .is_some_and(crate::transform::has_own)
    }

    /// The box that shows at a point of the painted tree.
    pub(crate) fn hit<'a>(&self, root: &'a BoxNode, at: Point<Pixels>) -> Option<&'a BoxNode> {
        self.hit_in(root, crate::transform::Pointer::new(at))
    }

    fn hit_in<'a>(
        &self,
        node: &'a BoxNode,
        pointer: crate::transform::Pointer,
    ) -> Option<&'a BoxNode> {
        crate::transform::front_to_back(node, |through| {
            let pointer = pointer.enter(node, self.transforms(node))?;
            let at = pointer.local();
            let bounds = frame(node);
            if matches!(
                self.overflow_x(node),
                Some("auto" | "scroll" | "hidden" | "clip")
            ) && at.is_none_or(|at| at.x < bounds.left() || at.x >= bounds.right())
            {
                return None;
            }
            node.children
                .iter()
                .rev()
                .find_map(|child| self.hit_in(child, pointer))
                .or_else(|| (!through && at.is_some_and(|at| bounds.contains(&at))).then_some(node))
        })
    }

    /// Move the deepest proven horizontal scrollport that shows under a pointer.
    /// Return false at a boundary so the surrounding map can handle the gesture.
    pub fn scroll_horizontal(&self, root: &BoxNode, at: Point<Pixels>, delta: f64) -> bool {
        delta != 0.
            && delta.is_finite()
            && self
                .scroll_in(root, crate::transform::Pointer::new(at), delta)
                .is_some()
    }

    fn scroll_in(
        &self,
        node: &BoxNode,
        pointer: crate::transform::Pointer,
        delta: f64,
    ) -> Option<()> {
        crate::transform::front_to_back(node, |through| {
            let pointer = pointer.enter(node, self.transforms(node))?;
            let inside = pointer.local().is_some_and(|at| frame(node).contains(&at));
            // The planes of a 3D context can lie outside the box that holds them.
            if !inside && !crate::transform::holds_planes(node) {
                return None;
            }
            let offset = self
                .scroll_x
                .borrow()
                .get(&node.id)
                .copied()
                .unwrap_or_else(|| crate::viewer_scroll::initial_x(node));
            let content = pointer.scrolled(offset);
            if let Some(done) = node
                .children
                .iter()
                .rev()
                .find_map(|child| self.scroll_in(child, content, delta))
            {
                return Some(done);
            }
            if through || !inside || !matches!(self.overflow_x(node), Some("auto" | "scroll")) {
                return None;
            }
            // The gesture moves along the screen; the content moves along its own x axis.
            let delta = pointer.local_delta(delta)?;
            let limit = self.scroll_limit(node);
            let next = (offset - delta).clamp(0., limit);
            if (next - offset).abs() < 1e-6 {
                return None;
            }
            self.scroll_x.borrow_mut().insert(node.id.clone(), next);
            Some(())
        })
    }

    /// The tree as painted: the initial scroll offsets and sticky positions of layout, then the
    /// viewer's scrolling from there (`viewer_scroll`), without the boxes their placement hides.
    pub(crate) fn scrolled_root(&self, root: &BoxNode) -> BoxNode {
        fn shift(
            context: &SharedPaintContext,
            node: &mut BoxNode,
            offsets: &mut BTreeMap<String, f64>,
            inherited: f64,
        ) {
            let own = offsets
                .get_mut(&node.id)
                .map(|offset| {
                    crate::viewer_scroll::painted_shift(offset, node, context.scroll_limit(node))
                })
                .unwrap_or_default();
            node.x -= inherited;
            for line in &mut node.text_lines {
                line.x -= own;
                if let Some(marker) = &mut line.marker_symbol {
                    marker.x -= own;
                }
            }
            for ellipsis in &mut node.inline_ellipses {
                ellipsis.x -= own;
            }
            // Gaps are absolute, like the box, and scroll with its content.
            for gap in &mut node.gaps {
                gap.x -= inherited + own;
            }
            for child in &mut node.children {
                shift(context, child, offsets, inherited + own);
            }
        }
        // The initial scroll offsets and sticky positions of layout come first; a viewer
        // scroll moves the content from there.
        let mut projected = dui_layout::scrolled(root);
        crate::placement_visibility::drop_hidden(&mut projected);
        let mut offsets = self.scroll_x.borrow_mut();
        if !offsets.is_empty() {
            shift(self, &mut projected, &mut offsets, 0.);
        }
        projected
    }

    /// Register archive bytes by assetSrc or src. Clones share this model's cache.
    pub fn insert_image_asset(&self, key: String, bytes: Arc<[u8]>) {
        let mut images = self.images.borrow_mut();
        images.assets.insert(key, bytes);
        images.decoded.clear();
        images.vectors.clear();
        images.drawn.clear();
        images.parts.clear();
        images.symbols.clear();
    }

    /// The bytes of a content image: preloaded, in a data URL, or in the project.
    fn image_bytes(&self, node: &Value, env: &RenderEnv, images: &Images) -> Option<Arc<[u8]>> {
        let asset = crate::string_prop(node, "assetSrc");
        let src = crate::string_prop(node, "src");
        asset
            .iter()
            .chain(src.iter())
            .find_map(|key| images.assets.get(key).cloned())
            .or_else(|| data_bytes(src.as_deref()?))
            .or_else(|| {
                if self.archive_only {
                    None
                } else {
                    file_bytes(node, env)
                }
            })
            .filter(|bytes| bytes.len() <= MAX_IMAGE_BYTES)
    }

    /// A content image that is an SVG file, with the name it is cached under.
    fn vector_image(&self, node: &Value, env: &RenderEnv) -> Option<(String, Rc<Vector>)> {
        let key = crate::string_prop(node, "assetSrc").or(crate::string_prop(node, "src"))?;
        let mut images = self.images.borrow_mut();
        let vector = match images.vectors.get(&key) {
            Some(vector) => vector.clone(),
            None => {
                let vector = self
                    .image_bytes(node, env, &images)
                    .and_then(|bytes| Vector::read(&bytes))
                    .map(Rc::new);
                images.vectors.insert(key.clone(), vector.clone());
                vector
            }
        };
        vector.map(|vector| (key, vector))
    }

    /// An SVG content image with `columns` by `rows` device pixels and its adjustments.
    fn vector_pixels(
        &self,
        (key, vector): (String, Rc<Vector>),
        (columns, rows): (u32, u32),
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let mut images = self.images.borrow_mut();
        let key = (format!("{key}\u{0}{}", adjust.key()), opacity.to_bits());
        if let Some((width, height, image)) = images.drawn.get(&key)
            && (*width, *height) == (columns, rows)
        {
            return image.clone();
        }
        // A quarter turn swaps the sides after the drawing is made.
        let (width, height) = adjust.upright((columns, rows));
        let image = vector
            .pixels(width, height)
            .and_then(|pixels| image::RgbaImage::from_raw(width, height, pixels))
            .map(|pixels| crate::render_image(image_content::apply(pixels, adjust)))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        if let Some((_, _, Some(old))) = images.drawn.insert(key, (columns, rows, image.clone())) {
            crate::raster::discard(old);
        }
        image
    }

    #[cfg(test)]
    fn image(&self, node: &Value, env: &RenderEnv, opacity: f32) -> Option<Image> {
        self.adjusted_image(node, env, opacity, image_content::FROM_IMAGE)
    }

    /// A content image with its orientation, tint and mirroring applied.
    fn adjusted_image(
        &self,
        node: &Value,
        env: &RenderEnv,
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let asset = crate::string_prop(node, "assetSrc");
        let src = crate::string_prop(node, "src");
        let mut images = self.images.borrow_mut();
        let key = asset.as_ref().or(src.as_ref())?;
        let cache_key = (format!("{key}\u{0}{}", adjust.key()), opacity.to_bits());
        if let Some(cached) = images.decoded.get(&cache_key) {
            return cached.clone();
        }
        let loaded = self
            .image_bytes(node, env, &images)
            .and_then(|bytes| crate::decode_raster(&bytes, adjust.exif))
            .map(|pixels| crate::render_image(image_content::apply(pixels, adjust)))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        images.decoded.insert(cache_key, loaded.clone());
        loaded
    }

    /// The drawing rasterized into `columns` by `rows` pixels for a content box of `content`
    /// CSS pixels.
    fn svg(
        &self,
        node: &Value,
        env: &RenderEnv,
        (columns, rows, unit): (u32, u32, f32),
        content: (f32, f32),
        (color, family): (Option<u32>, Option<String>),
        opacity: f32,
    ) -> Option<Image> {
        let mut images = self.images.borrow_mut();
        let id = node.get("id")?.as_str()?;
        let size = (
            columns,
            rows,
            unit.to_bits(),
            opacity.to_bits(),
            (content.0.to_bits(), content.1.to_bits()),
        );
        if let Some((drawn, image)) = images.svg.get(id)
            && *drawn == size
        {
            return image.clone();
        }
        let root_box = Some((f64::from(content.0), f64::from(content.1)));
        let loaded = serialized_inline_svg_in_box(node, color, env, (root_box, family))
            .ok()
            .and_then(|svg| Vector::read(svg.as_bytes())?.drawing(columns, rows, unit))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        if let Some((_, Some(old))) = images.svg.insert(id.into(), (size, loaded.clone())) {
            crate::raster::discard(old);
        }
        loaded
    }
}

const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

fn data_bytes(src: &str) -> Option<Arc<[u8]>> {
    let url = data_url::DataUrl::process(src).ok()?;
    let mut bytes = Vec::new();
    url.decode(|chunk| {
        if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
            return Err(());
        }
        bytes.extend_from_slice(chunk);
        Ok(())
    })
    .ok()?;
    Some(bytes.into())
}

#[cfg(not(target_family = "wasm"))]
fn file_bytes(node: &Value, env: &RenderEnv) -> Option<Arc<[u8]>> {
    std::fs::read(crate::proven_image_path(node, env)?)
        .ok()
        .map(Into::into)
}

#[cfg(target_family = "wasm")]
fn file_bytes(_: &Value, _: &RenderEnv) -> Option<Arc<[u8]>> {
    None
}

fn fitted_rect(
    area: Rect,
    intrinsic: (f32, f32),
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Option<Rect> {
    let (w, h) = intrinsic;
    if w <= 0. || h <= 0. || area.is_empty() {
        return None;
    }
    let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height));
    let contain = (aw / w).min(ah / h);
    let scaled = |factor| (w * factor, h * factor);
    let (width, height) = match keyword(values, "replacedContentFit").unwrap_or("fill") {
        "fill" => (aw, ah),
        "contain" => scaled(contain),
        "cover" => scaled((aw / w).max(ah / h)),
        "none" => scaled(scale),
        "scale-down" => scaled(contain.min(scale)),
        _ => return None,
    };
    let axis = |name: &str, free: f32| -> Option<f32> {
        let Some(crate::RValue::Position(pos)) = values.get("replacedContentPosition") else {
            return Some(free * 0.5);
        };
        let axis = pos.get(name)?;
        let align = axis.get("alignment")?.as_f64()? as f32;
        let offset = if let Some(offset) = axis.get("offset") {
            let font_size =
                length_px_value(values, "fontSize").map_or(env.root_font_size, |v| v / scale);
            crate::length_sum::measured(offset, |term| {
                Some(match crate::length_px(term, env, font_size, free)? {
                    crate::LengthValue::Px(v) => v * scale,
                    crate::LengthValue::Fraction(v) => free * v,
                })
            })?
        } else {
            0.
        };
        Some(free * align + offset)
    };
    Some(Bounds {
        origin: area.origin + contour_point(axis("x", aw - width)?, axis("y", ah - height)?),
        size: size(px(width), px(height)),
    })
}

fn paint_image_node(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    model_node: &Value,
    values: &Values,
    opacity: f32,
    window: &mut Window,
) {
    if native_paint::redacted(values) {
        let (padding, radii) = inset(frame(node), EllipticalRadii::default(), edges(node.border));
        let (area, _) = inset(padding, radii, edges(node.padding));
        native_paint::paint_box(area, values, opacity, window);
        return;
    }
    if model_node.get("symbol").is_some() {
        symbol_image::paint(painter, node, model_node, values, opacity, window);
        return;
    }
    let rect = frame(node);
    let (padding, radii) = inset(rect, elliptical_radii(values, rect), edges(node.border));
    let (area, radii) = inset(padding, radii, edges(node.padding));
    if area.is_empty() {
        return;
    }
    let (image, draw) = if drawing::has_drawing(model_node) {
        let Some(found) = drawing::image(painter, model_node, values, (area, opacity), window)
        else {
            return;
        };
        found
    } else if model_node.get("tag").and_then(Value::as_str) == Some("svg") {
        // A browser puts the drawing on whole device pixels and scales it to them.
        let device = window.scale_factor();
        let snapped = if crate::transform::active() {
            area
        } else {
            snap(area, device)
        };
        if snapped.is_empty() {
            return;
        }
        let stretch = device * crate::transform::raster_stretch(area);
        let side = |length: Pixels| crate::raster::svg_side(f32::from(length), stretch);
        let Some(image) = painter.context.svg(
            model_node,
            painter.env,
            (
                side(snapped.size.width),
                side(snapped.size.height),
                stretch * painter.scale,
            ),
            (
                f32::from(area.size.width) / painter.scale,
                f32::from(area.size.height) / painter.scale,
            ),
            (
                color_value(values, "color"),
                keyword(values, "fontFamily").map(svg_font_family),
            ),
            opacity,
        ) else {
            return;
        };
        (image, snapped)
    } else if image_slice::applies(values) {
        image_slice::paint_node(
            painter,
            (node, model_node),
            values,
            (area, radii),
            opacity,
            window,
        );
        return;
    } else {
        let adjust = image_content::adjust(values);
        let vector = painter.context.vector_image(model_node, painter.env);
        let decoded = match &vector {
            Some(_) => None,
            None => painter
                .context
                .adjusted_image(model_node, painter.env, opacity, adjust),
        };
        let unscaled = (
            f32::from(area.size.width) / painter.scale,
            f32::from(area.size.height) / painter.scale,
        );
        let natural = match (&vector, &decoded) {
            (Some((_, vector)), _) => {
                adjust.upright(vector.natural().default_size(adjust.upright(unscaled)))
            }
            (None, Some(image)) => {
                let pixels = image.size(0);
                let resolution = image_content::resolution(values);
                (
                    pixels.width.0 as f32 / resolution,
                    pixels.height.0 as f32 / resolution,
                )
            }
            (None, None) => return,
        };
        // `imageCrop`: the view box is fitted like a whole image and the image is drawn
        // around it. Chrome 159 clips it to the content box only, not to the view box.
        let view_box = node.image_view_box.as_ref();
        let shown_natural = image_view_box::natural(natural, view_box);
        let Some(shown) = fitted_rect(area, shown_natural, values, painter.env, painter.scale)
        else {
            return;
        };
        let draw = image_view_box::whole(shown, view_box);
        let image = decoded.or_else(|| {
            let device = window.scale_factor() * crate::transform::raster_stretch(draw);
            let side = |length: Pixels| crate::raster::svg_side(f32::from(length), device);
            let size = (side(draw.size.width), side(draw.size.height));
            painter
                .context
                .vector_pixels(vector?, size, opacity, adjust)
        });
        let Some(image) = image else {
            return;
        };
        let device = window.scale_factor() * crate::transform::raster_stretch(draw);
        let side = |length: Pixels| crate::raster::svg_side(f32::from(length), device);
        let covered = (side(draw.size.width), side(draw.size.height));
        let image = crate::nearest::sampled(values, image, covered, window);
        if view_box.is_none() {
            (image, draw)
        } else {
            let Some(part) = painter
                .context
                .visible_part(image, draw, area.intersect(&draw))
            else {
                return;
            };
            part
        }
    };
    // GPUI rounds the visible intersection. For a letterboxed image, round
    // only the content box, never the interior edges of the image itself.
    if area.intersect(&draw) == area
        && let Some(corners) = circular_radii(area, radii)
    {
        crate::transform::with_mask(window, area, &mut |window| {
            let image = crate::color_filter::image(image.clone());
            crate::transform::image(window, area, draw, corners, image);
        });
    } else {
        with_clip(window, area, radii, |window| {
            let image = crate::color_filter::image(image.clone());
            crate::transform::image(window, area, draw, Corners::default(), image);
        });
    }
}

/// The mark of content this renderer has no picture of. The report says what it is.
fn paint_missing(rect: Rect, window: &mut Window) {
    let mut marker = gpui::outline(rect, hsla(0xd97706ff), BorderStyle::Dashed);
    marker.background = hsla(0xd9770622).into();
    crate::transform::paint_quad(window, marker, Some(hsla(0xd9770622)));
}

/// The rectangle with its edges on the nearest device pixels.
fn snap(rect: Rect, device: f32) -> Rect {
    let edge = |at: Pixels| px((f32::from(at) * device).round() / device);
    Bounds::from_corners(
        contour_point(f32::from(edge(rect.left())), f32::from(edge(rect.top()))),
        contour_point(
            f32::from(edge(rect.right())),
            f32::from(edge(rect.bottom())),
        ),
    )
}

fn ellipse_path(rect: Bounds<Pixels>, stroke: Option<Pixels>) -> Option<gpui::Path> {
    let mut builder = stroke.map_or_else(gpui::PathBuilder::fill, gpui::PathBuilder::stroke);
    let left = f32::from(rect.origin.x);
    let top = f32::from(rect.origin.y);
    let width = f32::from(rect.size.width);
    let height = f32::from(rect.size.height);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let center_x = left + width / 2.0;
    let radius = point(px(width / 2.0), px(height / 2.0));
    builder.move_to(point(px(center_x), px(top)));
    builder.arc_to(
        radius,
        px(0.0),
        true,
        true,
        point(px(center_x), px(top + height)),
    );
    builder.arc_to(radius, px(0.0), true, true, point(px(center_x), px(top)));
    builder.close();
    crate::transform::path(builder, rect)
}

fn paint_marker_symbol(
    node: &BoxNode,
    symbol: &dui_layout::ListMarkerSymbol,
    right_to_left: bool,
    ink: Hsla,
    window: &mut Window,
) {
    if symbol.width <= 0.0 || symbol.height <= 0.0 {
        return;
    }
    let rect = Bounds {
        origin: point(
            px((node.x + symbol.x) as f32),
            px((node.y + symbol.y) as f32),
        ),
        size: size(px(symbol.width as f32), px(symbol.height as f32)),
    };
    match symbol.kind.as_str() {
        "square" => crate::transform::fill_rect(window, rect, Corners::default(), ink),
        "disc" => {
            if let Some(path) = ellipse_path(rect, None) {
                window.paint_path(path, ink);
            }
        }
        "circle" => {
            let stroke = px(1.0);
            let inset_width = (f32::from(rect.size.width) - 1.0).max(0.0);
            let inset_height = (f32::from(rect.size.height) - 1.0).max(0.0);
            let inset = Bounds {
                origin: point(rect.origin.x + px(0.5), rect.origin.y + px(0.5)),
                size: size(px(inset_width), px(inset_height)),
            };
            if let Some(path) = ellipse_path(inset, Some(stroke)) {
                window.paint_path(path, ink);
            }
        }
        "disclosure-open" | "disclosure-closed" => {
            // Counter Styles 3 §6.4 asks for a triangle; the shape is Chrome's.
            let corners = match (symbol.kind.as_str(), right_to_left) {
                ("disclosure-open", _) => [(0.0, 0.07), (0.5, 0.93), (1.0, 0.07)],
                (_, false) => [(0.0, 0.0), (0.86, 0.5), (0.0, 1.0)],
                (_, true) => [(1.0, 0.0), (0.14, 0.5), (1.0, 1.0)],
            };
            let corners = corners.map(|(x, y): (f32, f32)| {
                rect.origin + point(rect.size.width * x, rect.size.height * y)
            });
            fill_polygons(&[corners.to_vec()], ink, window);
        }
        _ => {}
    }
}

/// The box of element `id` among the descendants of `node`.
fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    node.children.iter().find_map(|child| {
        (child.id == id)
            .then_some(child)
            .or_else(|| find_box(child, id))
    })
}

/// The text of a fragment in the order and with the characters the font system must draw.
/// A right-to-left fragment without a letter of that direction, such as a bracket on its own,
/// looks left-to-right to it: the characters are put in visual order here and those with a
/// mirrored form take it (Unicode Bidirectional Algorithm, rule L4).
fn shown_text(fragment: &dui_layout::TextLineFragment) -> Cow<'_, str> {
    use unicode_bidi::{BidiClass, bidi_class};
    let text = line_glyphs(&fragment.text);
    let reads_itself = |ch| matches!(bidi_class(ch), BidiClass::R | BidiClass::AL);
    if !fragment.right_to_left || text.chars().any(reads_itself) {
        return text;
    }
    Cow::Owned(
        text.graphemes(true)
            .rev()
            .flat_map(str::chars)
            .map(|ch| unicode_bidi_mirroring::get_mirrored(ch).unwrap_or(ch))
            .collect(),
    )
}

/// What a line of text is painted with besides its style.
#[derive(Clone, Copy, Default)]
struct TextInk<'b> {
    /// Replaces the text color of the style.
    color: Option<u32>,
    /// The clipped backgrounds of the elements around the text.
    backgrounds: &'b [crate::glyph_paint::TextBackground],
}

impl<'b> TextInk<'b> {
    fn of(backgrounds: &'b [crate::glyph_paint::TextBackground]) -> Self {
        Self {
            color: None,
            backgrounds,
        }
    }
}

impl SharedPainter<'_> {
    /// Paints a text fragment through the text clips and colour filters of the inline
    /// elements around its text, whose own boxes do not paint it.
    fn paint_fragment(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let closed: Vec<&String> = self
            .context
            .inline_effects
            .get(owner_id)
            .into_iter()
            .flatten()
            .filter(|id| !crate::glyph_paint::is_open(id))
            .collect();
        let mut backgrounds = Vec::new();
        let mut matrix: Option<crate::color_filter::Matrix> = None;
        for id in closed {
            let Some(values) = self.context.styles.get(id) else {
                continue;
            };
            if let Some(inner) = crate::effects::matrix(values, self.env) {
                matrix = Some(matrix.map_or(inner, |outer| outer.after(&inner)));
            }
            if crate::glyph_paint::clips_text(values) {
                let bounds = find_box(node, id).map_or_else(
                    || {
                        Bounds::new(
                            point(
                                px((node.x + fragment.x) as f32),
                                px((node.y + fragment.y) as f32),
                            ),
                            size(px(fragment.width as f32), px(fragment.height as f32)),
                        )
                    },
                    frame,
                );
                backgrounds.push(crate::glyph_paint::TextBackground {
                    parts: vec![(bounds, bounds)],
                    values: Rc::new(self.scaled_values(values).into_owned()),
                    opacity: self.context.opacities.get(id).copied().unwrap_or(opacity),
                });
            }
        }
        match matrix {
            Some(matrix) => crate::color_filter::with(matrix, || {
                self.paint_text(
                    node,
                    fragment,
                    TextInk::of(&backgrounds),
                    opacity,
                    window,
                    cx,
                )
            }),
            None => self.paint_text(
                node,
                fragment,
                TextInk::of(&backgrounds),
                opacity,
                window,
                cx,
            ),
        }
    }

    /// Paint one line of text with `ink`.
    fn paint_text(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        ink: TextInk<'_>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((flat, pivot, transform)) = crate::vertical_text::transformed(node, fragment) {
            let scale = self.scale;
            crate::transform::paint(
                &pivot,
                &transform,
                true,
                scale,
                window,
                cx,
                |_, _, window, cx| {
                    self.paint_text(node, &flat, ink, opacity, window, cx);
                },
            );
            return;
        }
        let TextInk {
            color: own_color,
            backgrounds,
        } = ink;
        let context = self.context;
        let text = shown_text(fragment);
        if text.is_empty() {
            return;
        }
        let empty = BTreeMap::new();
        let owner_id = fragment.node_id.as_deref().unwrap_or(&node.id);
        let opacity = context.opacities.get(owner_id).copied().unwrap_or(opacity);
        let owner = context.styles.get(owner_id).unwrap_or(&empty);
        if opacity <= 0. || matches!(keyword(owner, "visibility"), Some("hidden" | "collapse")) {
            return;
        }
        let fallback = context.styles.get(&node.id).unwrap_or(&empty);
        if fragment.list_marker && context.unresolved_marker_colors.contains(owner_id) {
            return;
        }
        let color = if fragment.list_marker {
            context.marker_color_overrides.get(owner_id).copied()
        } else {
            own_color.or_else(|| first_line_color(context, node, fragment, owner_id))
        }
        .or_else(|| color_value(owner, "color"))
        .or_else(|| color_value(fallback, "color"))
        .unwrap_or(0x000000ff);
        let ink = with_opacity(hsla(color), opacity);
        if fragment.list_marker
            && let Some(symbol) = &fragment.marker_symbol
        {
            if symbol.kind == "image" {
                marker_image::paint(node, symbol, (opacity, owner, self.env), window);
            } else {
                let right_to_left = keyword(owner, "writingDirection") == Some("rtl");
                paint_marker_symbol(node, symbol, right_to_left, ink, window);
            }
            return;
        }
        let paint =
            |color: Option<u32>| color.map_or(ink, |color| with_opacity(hsla(color), opacity));
        // The browser's own color of a placeholder is a fill color too.
        let fill = color_value(owner, "textFillColor").filter(|_| own_color.is_none());
        let mut runs = styled_runs(window.text_system(), &text, &fragment.style, context.web);
        for run in &mut runs {
            run.color = paint(fill);
        }
        let size = text_font::glyph_size(&fragment.style);
        let mut line = window.text_system().shape_line(
            SharedString::from(text.to_string()),
            px(size),
            &runs,
            None,
        );
        self.coverage.count_line(&line);
        let spacing = fragment.style.font.letter_spacing;
        let word_spacing = fragment.style.font.word_spacing;
        let plain = (*line).clone();
        let shape = fragment.style.font.glyphs;
        if spacing != 0.0 || word_spacing != 0.0 || shape.is_some() {
            *line = Arc::new(tracked_layout(&line, &text, spacing, word_spacing, shape));
        }
        // The fragment baseline is exact shared-layout output. Painting with a line height of
        // ascent + descent gives zero padding inside GPUI's line painter, so the glyph
        // baseline lands exactly at origin.y + ascent; choosing origin.y = baseline - ascent
        // therefore honors the fragment baseline without any re-alignment.
        let ascent = line.ascent;
        let baseline = glyph_baseline::on_device_row(
            (node.y + fragment.baseline) as f32,
            window.scale_factor(),
        );
        let origin: Point<Pixels> = point(
            px((node.x + fragment.x) as f32),
            px(baseline - f32::from(ascent)),
        );
        if native_paint::redacted(owner) {
            let fonts = window.text_system();
            let capitals = runs.first().map_or(px(0.0), |run| {
                fonts.cap_height(fonts.resolve_font(&run.font), px(size))
            });
            native_paint::paint_bar(
                (f32::from(origin.x), (node.y + fragment.baseline) as f32),
                f32::from(line.width),
                f32::from(capitals),
                ink,
                window,
            );
            return;
        }
        // Text without a node of its own, such as a field's value, uses its box's lines.
        let own;
        // Chrome leaves out the decoration of a tab, which is the last character here.
        let solid = text.trim_end_matches('\t');
        let boxes: &[Rc<DecoratingBox>] = if fragment.list_marker || solid.is_empty() {
            &[]
        } else if context
            .nodes
            .get(owner_id)
            .is_some_and(|node| node.get("tag").is_none())
        {
            context.decorations.get(owner_id).map_or(&[], Vec::as_slice)
        } else {
            own = crate::decoration::propagate(&[], owner_id, owner, false);
            &own
        };
        let device = window.scale_factor();
        let width = if solid.len() < text.len() {
            f32::from(line.x_for_index(solid.len()))
        } else {
            f32::from(line.width)
        };
        let mut lines = boxes
            .iter()
            .filter_map(|decorating| {
                let place = self.decorating_line(node, fragment, decorating);
                let system = window.text_system();
                let frame = crate::decoration::TextFrame {
                    face: text_font::face(system, &place.style, context.web, device),
                    baseline: f32::from(ascent) + (place.baseline - fragment.baseline) as f32,
                    top: f32::from(ascent)
                        - text_font::face(system, &fragment.style, context.web, device).ascent,
                    width,
                    scale: self.scale,
                    device,
                    reach: place.reach.unwrap_or(crate::decoration::Reach {
                        left: 0.0,
                        right: width,
                        first: true,
                        last: true,
                    }),
                };
                crate::decoration::Lines::new(&decorating.values, frame)
            })
            .collect::<Vec<_>>();
        if let Some(fonts) = crate::text_shadow::platform_fonts(cx) {
            for lines in &mut lines {
                lines.skip_ink(|top, bottom, skip, clearance| {
                    crate::skip_ink::gaps(
                        &line,
                        &text,
                        fonts.as_ref(),
                        device,
                        top,
                        bottom,
                        skip,
                        clearance,
                    )
                });
            }
        }
        for lines in &mut lines {
            lines.skip_spaces(&text, |at| f32::from(line.x_for_index(at)));
        }
        crate::glyph_paint::paint_backgrounds(&line, origin, backgrounds, self.env, window, cx);
        if crate::color_filter::filtering()
            && line
                .runs
                .iter()
                .any(|run| run.glyphs.iter().any(|glyph| glyph.is_emoji))
        {
            crate::raster::report("filter", crate::effects::EMOJI_REASON);
        }
        self.shadows(
            (owner_id, owner),
            color,
            opacity,
            lines
                .iter()
                .flat_map(crate::decoration::Lines::marks)
                .collect(),
        )
        .paint(&line, origin, window, cx);
        for lines in &lines {
            lines.paint(origin, false, &paint, window);
        }
        glyph_ink::GlyphInk {
            line: &line,
            runs: &runs,
            style: &fragment.style,
            owner,
            origin,
            opacity,
            color,
            fill: fill.unwrap_or(color),
            scale: self.scale,
        }
        .paint(window, cx);
        for lines in &lines {
            lines.paint(origin, true, &paint, window);
        }
        if !fragment.list_marker
            && let Some(marks) = crate::emphasis::Marks::new(owner)
        {
            self.paint_emphasis(
                &marks,
                fragment,
                &plain,
                &line,
                origin,
                paint(marks.color),
                window,
                cx,
            );
        }
    }

    /// Where the line of a decorating box is beside a fragment: the font and the baseline of
    /// the box itself, and where its text starts and ends on this line.
    fn decorating_line(
        &self,
        node: &BoxNode,
        fragment: &dui_layout::TextLineFragment,
        decorating: &Rc<DecoratingBox>,
    ) -> DecoratingLine {
        let context = self.context;
        let holds = |other: &dui_layout::TextLineFragment| {
            other
                .node_id
                .as_ref()
                .is_some_and(|id| context.parents.get(id) == Some(&decorating.id))
        };
        let direct = |line: Option<usize>| {
            node.text_lines
                .iter()
                .find(|other| holds(other) && line.is_none_or(|line| other.line == line))
        };
        let style = if holds(fragment) || fragment.node_id.as_ref() == Some(&decorating.id) {
            fragment.style.clone()
        } else if let Some(other) = direct(None) {
            other.style.clone()
        } else {
            let mut style = text_font::style_of(&decorating.values);
            style.font.size *= f64::from(self.scale);
            style
        };
        let decorated = |other: &dui_layout::TextLineFragment| {
            other
                .node_id
                .as_ref()
                .and_then(|id| context.decorations.get(id))
                .is_some_and(|boxes| boxes.iter().any(|each| Rc::ptr_eq(each, decorating)))
        };
        DecoratingLine {
            style,
            // A box without text of its own on this line keeps to the text it decorates.
            baseline: if holds(fragment) {
                fragment.baseline
            } else {
                direct(Some(fragment.line)).map_or(fragment.baseline, |other| other.baseline)
            },
            reach: decorated(fragment).then(|| box_reach(&node.text_lines, fragment, decorated)),
        }
    }

    /// Paint one emphasis mark over or under each marked character of the fragment.
    #[allow(clippy::too_many_arguments)]
    fn paint_emphasis(
        &self,
        marks: &crate::emphasis::Marks,
        fragment: &dui_layout::TextLineFragment,
        plain: &gpui::LineLayout,
        line: &gpui::ShapedLine,
        origin: Point<Pixels>,
        ink: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let size = fragment.style.font.size.max(0.0) as f32 / 2.0;
        let mut style = fragment.style.clone();
        style.font.features.clear();
        let mut runs = styled_runs(window.text_system(), &marks.mark, &style, self.context.web);
        for run in &mut runs {
            run.color = ink;
        }
        let mark = window.text_system().shape_line(
            SharedString::from(marks.mark.clone()),
            px(size),
            &runs,
            None,
        );
        let height = mark.ascent + mark.descent;
        let baseline = f32::from(origin.y + line.ascent);
        let system = window.text_system();
        let mark_baseline = crate::emphasis::mark_baseline(
            baseline,
            text_font::em_extent(system, &fragment.style, self.context.web),
            text_font::mark_extent(system, &mark, &fragment.style, size, self.context.web),
            marks.under,
        );
        let top = px(mark_baseline) - mark.ascent;
        // The middle of the ink, not of the advance, is over the character.
        let ink_middle = marks
            .mark
            .chars()
            .next()
            .and_then(|glyph| text_font::glyph_ink(system, &mark, glyph))
            .map_or(mark.width / 2.0, |(left, right)| (left + right) / 2.0);
        for middle in crate::emphasis::centers(plain, line, &fragment.text, fragment.right_to_left)
        {
            let at = point(origin.x + px(middle) - ink_middle, top);
            crate::transform::line(&mark, at, height, ink, window, cx);
        }
    }

    fn shadows<'v>(
        &self,
        (id, values): (&str, &'v Values),
        ink: u32,
        opacity: f32,
        decorations: Vec<(i32, i32, i32, i32)>,
    ) -> crate::text_shadow::Shadows<'v> {
        let layers = if let Some(crate::RValue::TextShadows(layers)) = values.get("textShadow") {
            layers.as_ref()
        } else {
            &[]
        };
        crate::text_shadow::Shadows {
            layers,
            scale: self.css_pixel(id),
            ink,
            opacity,
            decorations,
        }
    }
}

/// Whether a node is a progress bar without a value in its native look, which moves.
pub(crate) fn animated_progress(node: &Value, values: &Values) -> bool {
    node.get("tag").and_then(Value::as_str) == Some("progress")
        && control_value::native(node, values)
        && node.pointer("/props/value").is_none()
}

/// The part of a decorating box on the line of one fragment.
struct DecoratingLine {
    style: TextStyle,
    baseline: f64,
    /// `None` for text that is not in the tree, which the box decorates alone.
    reach: Option<crate::decoration::Reach>,
}

/// Where the fragments a decorating box crosses start and end on the line of `fragment`, and
/// whether that line is the first or the last one of the box.
fn box_reach(
    fragments: &[dui_layout::TextLineFragment],
    fragment: &dui_layout::TextLineFragment,
    decorated: impl Fn(&dui_layout::TextLineFragment) -> bool,
) -> crate::decoration::Reach {
    let mut reach = crate::decoration::Reach {
        left: 0.0,
        right: fragment.width as f32,
        first: true,
        last: true,
    };
    for other in fragments.iter().filter(|other| decorated(other)) {
        match other.line.cmp(&fragment.line) {
            std::cmp::Ordering::Less => reach.first = false,
            std::cmp::Ordering::Greater => reach.last = false,
            std::cmp::Ordering::Equal => {
                let start = other.x - fragment.x;
                reach.left = reach.left.min(start as f32);
                reach.right = reach.right.max((start + other.width) as f32);
            }
        }
    }
    reach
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
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
        })
        .unwrap_or(1.0);
    !multiple && size <= 1.0
}

/// A control part colour, or `None` for `auto`, which keeps the painter's own chrome colour
/// (CSS Basic User Interface 4 §6.1 `accent-color`).
fn control_part_color(values: &Values, name: &str) -> Option<u32> {
    if keyword(values, name) == Some("currentcolor") {
        return color_value(values, "color");
    }
    color_value(values, name)
}

/// Project a completed tree into map space. Box positions are absolute but
/// fragments and marker symbols are relative to their containing box.
pub(crate) fn project(node: &mut BoxNode, origin: Point<Pixels>, scale: f64) {
    node.x = f32::from(origin.x) as f64 + node.x * scale;
    node.y = f32::from(origin.y) as f64 + node.y * scale;
    node.width *= scale;
    node.height *= scale;
    for edges in [&mut node.border, &mut node.padding] {
        edges.left *= scale;
        edges.right *= scale;
        edges.top *= scale;
        edges.bottom *= scale;
    }
    for gap in &mut node.gaps {
        gap.x = f32::from(origin.x) as f64 + gap.x * scale;
        gap.y = f32::from(origin.y) as f64 + gap.y * scale;
        gap.width *= scale;
        gap.height *= scale;
        for cell in &mut gap.cells {
            cell.start *= scale;
            cell.end *= scale;
        }
    }
    for fragment in &mut node.inline_fragments {
        fragment.x *= scale;
        fragment.y *= scale;
        fragment.width *= scale;
        fragment.height *= scale;
    }
    for fragment in &mut node.block_fragments {
        fragment.x *= scale;
        fragment.y *= scale;
        fragment.width *= scale;
        fragment.height *= scale;
    }
    for line in node.collapsed_borders.iter_mut().flatten() {
        line.x *= scale;
        line.y *= scale;
        line.width *= scale;
        line.height *= scale;
    }
    if let Some(indicators) = &mut node.scroll_indicators {
        let bars = [&mut indicators.vertical, &mut indicators.horizontal];
        let rects = bars
            .into_iter()
            .flatten()
            .flat_map(|bar| std::iter::once(&mut bar.track).chain(bar.thumb.as_mut()))
            .chain(indicators.corner.as_mut());
        for rect in rects {
            rect.x *= scale;
            rect.y *= scale;
            rect.width *= scale;
            rect.height *= scale;
        }
    }
    if let Some(arrow) = &mut node.popover_arrow {
        arrow.center *= scale;
        arrow.base *= scale;
        arrow.height *= scale;
    }
    if let Some(area) = &mut node.decoration_area {
        area.x *= scale;
        area.y *= scale;
        area.width *= scale;
        area.height *= scale;
    }
    for anchor in &mut node.inline_ellipses {
        anchor.x *= scale;
        anchor.y *= scale;
        anchor.height *= scale;
        anchor.baseline *= scale;
        anchor.available *= scale;
        anchor.style.font.size *= scale;
        anchor.style.font.letter_spacing *= scale;
        anchor.style.font.word_spacing *= scale;
        scale_fixed_advance(&mut anchor.style.font, scale);
    }
    for line in &mut node.text_lines {
        line.x *= scale;
        line.y *= scale;
        line.width *= scale;
        line.height *= scale;
        line.baseline *= scale;
        line.style.font.size *= scale;
        line.style.font.letter_spacing *= scale;
        line.style.font.word_spacing *= scale;
        scale_fixed_advance(&mut line.style.font, scale);
        if let Some(marker) = &mut line.marker_symbol {
            marker.x *= scale;
            marker.y *= scale;
            marker.width *= scale;
            marker.height *= scale;
        }
    }
    for child in &mut node.children {
        project(child, origin, scale);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_card(
    layout: &SharedLayout,
    context: &SharedPaintContext,
    env: &RenderEnv,
    origin: Point<Pixels>,
    scale: f32,
    background: u32,
    window: &mut Window,
    cx: &mut App,
) {
    let mut root = context.scrolled_root(&layout.tree.root);
    project(&mut root, origin, scale.into());
    pixel_snapping::apply(&mut root, f64::from(window.scale_factor()));
    SharedPainter::new(context, env, &layout.coverage, scale)
        .with_canvas(&root.id, background)
        .paint_tree(&root, window, cx);
}

// A flattened inline owner may have no independent box. Only propagate a clip
// through those owners when it is empty for every possible reference size.
fn always_empty(clip: &sm::ClipShapeClip) -> bool {
    use sm::{ClipShape, ClipShapeRectEdge::Length};
    match &clip.shape {
        ClipShape::Inset(shape) => {
            let closed = |a: &sm::LengthSum, b: &sm::LengthSum| {
                a.plus(b)
                    .single()
                    .is_some_and(|both| both.unit == sm::LengthUnit::Percent && both.value >= 100.0)
            };
            let i = &shape.inset;
            closed(&i.left, &i.right) || closed(&i.top, &i.bottom)
        }
        ClipShape::Rect(shape) => {
            let closed = |a: &sm::ClipShapeRectEdge, b: &sm::ClipShapeRectEdge| match (a, b) {
                (Length(start), Length(end)) => start
                    .plus(&end.clone().map(|value| -value))
                    .single()
                    .is_some_and(|past| past.value >= 0.0),
                _ => false,
            };
            let r = &shape.rect;
            closed(&r.left, &r.right) || closed(&r.top, &r.bottom)
        }
        ClipShape::Xywh(shape) => shape.xywh.width.is_zero() || shape.xywh.height.is_zero(),
        ClipShape::Box(_)
        | ClipShape::Circle(_)
        | ClipShape::Ellipse(_)
        | ClipShape::Polygon(_)
        | ClipShape::Path(_)
        | ClipShape::Ray(_) => false,
    }
}

/// The clip edge of a box with `clip` overflow.
fn clip_edge(node: &BoxNode, values: &Values) -> (Rect, EllipticalRadii) {
    let rect = frame(node);
    let radii = elliptical_radii(values, rect);
    let (border, padding) = (edges(node.border), edges(node.padding));
    let widths = match keyword(values, "overflowClipBox") {
        Some("border-box") => Edges::default(),
        Some("content-box") => Edges {
            top: border.top + padding.top,
            right: border.right + padding.right,
            bottom: border.bottom + padding.bottom,
            left: border.left + padding.left,
        },
        _ => border,
    };
    let (mut area, mut radii) = inset(rect, radii, widths);
    let margin = px(length_px_value(values, "overflowClipMargin").unwrap_or(0.0));
    if margin != px(0.0) {
        area.origin.x -= margin;
        area.origin.y -= margin;
        area.size.width = (area.size.width + margin * 2.0).max(px(0.0));
        area.size.height = (area.size.height + margin * 2.0).max(px(0.0));
        // A square corner stays square. A round one follows the moved edge.
        for corner in [
            &mut radii.top_left,
            &mut radii.top_right,
            &mut radii.bottom_right,
            &mut radii.bottom_left,
        ] {
            for radius in [&mut corner.horizontal, &mut corner.vertical] {
                if *radius > 0.0 {
                    *radius = (*radius + f32::from(margin)).max(0.0);
                }
            }
        }
    }
    (area, radii)
}

fn overflow_clip(node: &BoxNode, values: &Values, parent: Rect) -> Option<(Rect, EllipticalRadii)> {
    // CSS Containment 2 §containment-paint clips both axes as `overflow: clip` does.
    let contained = keyword(values, "containment")
        .is_some_and(|kinds| kinds.split(' ').any(|kind| kind == "paint"))
        || matches!(
            keyword(values, "contentVisibility"),
            Some("auto" | "hidden")
        );
    let mode = |axis| keyword(values, axis).or_else(|| keyword(values, "overflow"));
    // A box that scrolls along one axis cannot show what overflows the other: `visible` and
    // `clip` compute to `auto` and `hidden` there (CSS Overflow 3 §3.1).
    let scrolls = ["overflowX", "overflowY"]
        .iter()
        .any(|axis| matches!(mode(axis), Some("hidden" | "scroll" | "auto")));
    let clips = |axis| contained || scrolls || mode(axis) == Some("clip");
    let (x, y) = (clips("overflowX"), clips("overflowY"));
    if !x && !y {
        return None;
    }
    let rect = frame(node);
    // `overflowClipBox` and `overflowClipMargin` move the edge only for `clip`
    // (CSS Overflow 4 §overflow-clip-margin), never for a scrollable box.
    let (mut area, radii) = if scrolls {
        inset(rect, elliptical_radii(values, rect), edges(node.border))
    } else {
        clip_edge(node, values)
    };
    if !x {
        area.origin.x = parent.origin.x;
        area.size.width = parent.size.width;
    }
    if !y {
        area.origin.y = parent.origin.y;
        area.size.height = parent.size.height;
    }
    Some((
        area,
        if x && y {
            radii
        } else {
            EllipticalRadii::default()
        },
    ))
}

fn corner_inset(radius: EllipticalRadius, distance: f32) -> f32 {
    corner_shape::inset_at(radius, distance)
}

/// The device columns `[start, end)` of one device row that `with_clip` shows for `area`
/// rounded by `radii`. CPU painters use it to cut the same pixels.
pub(super) fn clip_row(area: Rect, radii: EllipticalRadii, row: i32, scale: f32) -> (i32, i32) {
    let snap = |p: Pixels| (f32::from(p) * scale).round() as i32;
    let y = px((row as f32 + 0.5) / scale);
    if y < area.top() || y >= area.bottom() {
        return (0, 0);
    }
    let top = f32::from(y - area.top());
    let bottom = f32::from(area.bottom() - y);
    let left = corner_inset(radii.top_left, top).max(corner_inset(radii.bottom_left, bottom));
    let right = corner_inset(radii.top_right, top).max(corner_inset(radii.bottom_right, bottom));
    (snap(area.left() + px(left)), snap(area.right() - px(right)))
}

// ContentMask is rectangular. Intersect first, then coalesce identical rows of
// the rounded padding box into disjoint device-pixel bands. Nested clips only
// visit rows still visible through the ancestor's mask.
pub(super) fn with_clip(
    window: &mut Window,
    area: Rect,
    radii: EllipticalRadii,
    mut paint: impl FnMut(&mut Window),
) {
    if crate::transform::clip(window, warp_contour(area, radii), &mut paint) {
        return;
    }
    let visible = area.intersect(&window.content_mask().bounds);
    if visible.is_empty() {
        return;
    }
    if radii == EllipticalRadii::default() {
        return window.with_content_mask(Some(ContentMask { bounds: area }), paint);
    }
    let scale = window.scale_factor();
    let snap = |p: Pixels| (f32::from(p) * scale).round() as i32;
    let first = snap(visible.top());
    let last = snap(visible.bottom());
    let mut start = first;
    let mut previous = (0, 0);
    for row in first..=last {
        let y = px((row as f32 + 0.5) / scale);
        let top = f32::from(y - area.top());
        let bottom = f32::from(area.bottom() - y);
        let left = corner_inset(radii.top_left, top).max(corner_inset(radii.bottom_left, bottom));
        let right =
            corner_inset(radii.top_right, top).max(corner_inset(radii.bottom_right, bottom));
        let span = (snap(area.left() + px(left)), snap(area.right() - px(right)));
        if row > first && (span != previous || row == last) {
            let bounds = Bounds::from_corners(
                contour_point(previous.0 as f32 / scale, start as f32 / scale),
                contour_point(previous.1 as f32 / scale, row as f32 / scale),
            );
            if !bounds.is_empty() {
                window.with_content_mask(Some(ContentMask { bounds }), &mut paint);
            }
            start = row;
        }
        previous = span;
    }
}

/// Gives a box the border and padding widths layout used. Layout resolves percentages and
/// font-relative lengths, snaps border widths and drops those of a side without a style.
fn use_edges(values: &mut Values, node: &BoxNode) {
    let (border, padding) = (node.border, node.padding);
    for (name, width) in [
        ("borderTopWidth", border.top),
        ("borderRightWidth", border.right),
        ("borderBottomWidth", border.bottom),
        ("borderLeftWidth", border.left),
        ("paddingTop", padding.top),
        ("paddingBottom", padding.bottom),
        ("paddingStart", padding.left),
        ("paddingEnd", padding.right),
    ] {
        let shorthand = name.starts_with("border") && values.contains_key("borderWidth");
        if width != 0. || shorthand || values.contains_key(name) {
            values.insert(
                name.to_owned(),
                crate::RValue::Length(crate::LengthValue::Px(width as f32)),
            );
        }
    }
}

/// The box that carries the background and borders of `node`: without the captions of a table.
fn decorated_box(node: &BoxNode) -> Cow<'_, BoxNode> {
    let Some(area) = node.decoration_area else {
        return Cow::Borrowed(node);
    };
    Cow::Owned(BoxNode {
        x: node.x + area.x,
        y: node.y + area.y,
        width: area.width,
        height: area.height,
        ..node.clone()
    })
}

/// Paints the border of a box everywhere but under the legend of a fieldset (HTML §15.3.13).
fn around_legend(node: &BoxNode, window: &mut Window, paint: &mut dyn FnMut(&mut Window)) {
    let legend = node
        .children
        .first()
        .filter(|child| {
            node.tag.as_deref() == Some("fieldset")
                && node.decoration_area.is_some()
                && child.tag.as_deref() == Some("legend")
        })
        .map(frame);
    let Some(legend) = legend else {
        return paint(window);
    };
    let whole = frame(node);
    let part =
        |left, top, right| Bounds::from_corners(point(left, top), point(right, whole.bottom()));
    for part in [
        part(whole.left(), whole.top(), legend.left()),
        part(legend.left(), legend.bottom(), legend.right()),
        part(legend.right(), whole.top(), whole.right()),
    ] {
        if part.size.width > px(0.0) && part.size.height > px(0.0) {
            with_clip(window, part, Default::default(), &mut *paint);
        }
    }
}
struct SharedPainter<'a> {
    scale: f32,
    context: &'a SharedPaintContext,
    env: &'a RenderEnv,
    coverage: &'a GlyphCoverage,
    /// The painted root's id and the colour painted below it: the backdrop of the page
    /// group (see `group::paint_page`).
    canvas: Option<(&'a str, u32)>,
    /// The styles of the boxes painted so far at another scale than 1.
    scaled: RefCell<BTreeMap<String, Rc<Values>>>,
    /// The inline boxes that are painted after the text around them.
    raised: RefCell<BTreeSet<String>>,
    /// What the CPU groups found out about the tree so far.
    groups: group::Memo,
}

fn collect_raised(steps: &[Step], out: &mut BTreeSet<String>) {
    for step in steps {
        match step {
            Step::Raised(of, _, _) => {
                out.insert(of.node.id.clone());
            }
            Step::Group(_, _, steps) => collect_raised(steps, out),
            Step::Decoration(..)
            | Step::TableLines(..)
            | Step::Content(..)
            | Step::Outline(..)
            | Step::Foreground(..) => {}
        }
    }
}

fn paints_own_style(node: &BoxNode) -> bool {
    node.kind != "text" && node.kind != "placeholder"
}

fn hidden(values: &Values) -> bool {
    matches!(keyword(values, "visibility"), Some("hidden" | "collapse"))
}

impl<'a> Styles<'a> for SharedPainter<'a> {
    fn style(&self, node: &'a BoxNode) -> Option<&'a Values> {
        // A text run lists the values it inherits; none of them places a box.
        paints_own_style(node)
            .then(|| self.context.styles.get(&node.id))
            .flatten()
    }

    fn opacity(&self, node: &'a BoxNode) -> Option<f32> {
        self.context.opacities.get(&node.id).copied()
    }

    fn affects_descendants(&self, node: &'a BoxNode) -> bool {
        self.style(node).is_some_and(|values| {
            keyword(values, "backgroundClip") == Some("text")
                || overflow_clip(node, values, frame(node)).is_some()
        })
    }

    fn is_leaf(&self, node: &'a BoxNode) -> bool {
        // An SVG image already includes its entire subtree, including text runs.
        self.is_image(node)
            || self
                .context
                .nodes
                .get(&node.id)
                .is_some_and(select_is_closed)
            || self
                .style(node)
                .is_some_and(|values| keyword(values, "contentVisibility") == Some("hidden"))
    }

    fn effect(&self, node: &'a BoxNode) -> Effect {
        let mut effect = self.base_effect(node);
        // A stacking context with blend modes inside, and a backdrop root with backdrop
        // filters inside, are drawn as CPU groups.
        effect.group |= group::pending_effect(self, node).is_some();
        effect
    }
}

impl SharedPainter<'_> {
    /// The effects of a box that do not depend on its descendants.
    fn base_effect(&self, node: &BoxNode) -> Effect {
        let Some(values) = paints_own_style(node)
            .then(|| self.context.styles.get(&node.id))
            .flatten()
        else {
            return Effect::default();
        };
        let mut effect = crate::effects::effect(values, self.env);
        effect.group |= self.context.clips.contains_key(&node.id);
        // Group opacity, mask borders, reflections, blend modes and backdrop filters are
        // drawn by the CPU group.
        effect.group |= group::own_effect(self, node).is_some() || group::layer(self, node);
        // A repeated copy is tinted as a whole.
        effect.group |= repeated_copy::tint(node).is_some();
        // An inline box with line fragments takes no transform (CSS Transforms 1 §3).
        if node.transform.is_some()
            || node.inline_fragments.is_empty() && crate::transform::forms_stacking_context(values)
        {
            effect.group = true;
            effect.holds_fixed = true;
        }
        effect
    }
}

impl<'a> SharedPainter<'a> {
    fn new(
        context: &'a SharedPaintContext,
        env: &'a RenderEnv,
        coverage: &'a GlyphCoverage,
        scale: f32,
    ) -> Self {
        Self {
            scale,
            context,
            env,
            coverage,
            scaled: RefCell::default(),
            raised: RefCell::default(),
            canvas: None,
            groups: group::Memo::default(),
        }
    }

    /// Records the root painted over the canvas colour `background`.
    fn with_canvas(mut self, root: &'a str, background: u32) -> Self {
        self.canvas = Some((root, background));
        self
    }

    fn is_image(&self, node: &BoxNode) -> bool {
        // The layout made an image without a picture into its words.
        self.context.nodes.get(&node.id).is_some_and(is_image)
            && (node.tag.as_deref() != Some("span") || self.tag(node) == "span")
    }

    fn tag(&self, node: &BoxNode) -> &'a str {
        self.context
            .nodes
            .get(&node.id)
            .and_then(|entry| entry.get("tag"))
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    fn paint_tree(&self, root: &'a BoxNode, window: &mut Window, cx: &mut App) {
        let steps = crate::paint_order::order(self, root);
        collect_raised(&steps, &mut self.raised.borrow_mut());
        self.paint_steps(&steps, window, cx);
        // Blend modes and backdrop filters whose backdrop is the page.
        self.paint_page(root, &steps, window, cx);
    }

    fn paint_steps(&self, steps: &[Step<'a>], window: &mut Window, cx: &mut App) {
        for step in steps {
            // A pass over one plane of a 3D scene leaves out what lies on the others.
            if !matches!(step, Step::Group(..)) && !crate::transform::in_plane() {
                continue;
            }
            match step {
                Step::Decoration(of, clips) => {
                    if self.decorates(of) {
                        self.within(clips, window, &mut |window| {
                            self.paint_decoration(of, window)
                        });
                    }
                }
                Step::TableLines(of, clips) => {
                    if of.opacity > 0.0 {
                        self.within(clips, window, &mut |window| {
                            self.paint_table_lines(of, window)
                        });
                    }
                }
                Step::Content(of, clips, inside) => {
                    if of.opacity <= 0.0 {
                        continue;
                    }
                    if self.is_image(of.node) {
                        self.within(clips, window, &mut |window| self.paint_image(of, window));
                    }
                    if self.has_content(of.node) {
                        self.within(inside, window, &mut |window| {
                            self.paint_content(of, window, cx)
                        });
                    }
                }
                Step::Raised(of, container, clips) => {
                    if of.opacity > 0.0 {
                        self.within(clips, window, &mut |window| {
                            self.paint_inline_box(of.node, of.opacity, window);
                            self.paint_inline_boxes(of.node, of.opacity, window);
                            self.paint_lines(container, Some(&of.node.id), of.opacity, window, cx);
                        });
                    }
                }
                Step::Outline(of, clips) => {
                    if of.opacity > 0.0 && of.node.scroll_indicators.is_some() {
                        self.within(clips, window, &mut |window| {
                            self.paint_scroll_indicators(of, window)
                        });
                    }
                    if of.opacity > 0.0
                        && self
                            .style(of.node)
                            .is_some_and(|values| values.contains_key("resizeHandle"))
                    {
                        self.within(clips, window, &mut |window| {
                            self.paint_resize_handle(of, window)
                        });
                    }
                    if of.opacity > 0.0
                        && self
                            .style(of.node)
                            .is_some_and(|values| values.contains_key("outlineStyle"))
                    {
                        self.within(clips, window, &mut |window| self.paint_outline(of, window));
                    }
                }
                Step::Foreground(of, clips) => {
                    if of.opacity > 0.0 {
                        self.within(clips, window, &mut |window| {
                            self.paint_foreground(of, window)
                        });
                    }
                }
                Step::Group(of, clips, steps) => {
                    if of.opacity > 0.0 {
                        self.within(clips, window, &mut |window| {
                            self.paint_planes(of, steps, window, cx)
                        });
                    }
                }
            }
        }
    }

    /// Paints under the clips and glyph backgrounds of the boxes around a step.
    fn within(&self, chain: &Chain<'a>, window: &mut Window, paint: &mut dyn FnMut(&mut Window)) {
        let Some(link) = chain else {
            return paint(window);
        };
        self.within(&link.outer, window, &mut |window| {
            let node = link.of.node;
            let values = self.values(node);
            let parts = fragment_parts::background_areas(node, &values);
            let _glyphs = crate::glyph_paint::enter(&node.id, parts, &values, link.of.opacity);
            match overflow_clip(node, &values, crate::transform::local_mask(window)) {
                Some((area, radii)) => match edge_cutout::clip(node, &values) {
                    Some(cut) => with_clip(window, area, radii, &mut |window: &mut Window| {
                        clip_path::with_all(window, std::slice::from_ref(&cut), &mut *paint)
                    }),
                    None => with_clip(window, area, radii, &mut *paint),
                },
                None => paint(window),
            }
        });
    }

    /// Paints a group once, or once for every plane of the 3D scene it is the root of, from
    /// back to front (CSS Transforms 2 §6).
    fn paint_planes(
        &self,
        of: &Painted<'a>,
        steps: &[Step<'a>],
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(order) = crate::transform::depth_order(of.node) else {
            return self.paint_transformed(of, steps, window, cx);
        };
        for index in 0..order.len() {
            crate::transform::with_plane(of.node, order, index, || {
                self.paint_transformed(of, steps, window, cx);
            });
        }
    }

    fn paint_transformed(
        &self,
        of: &Painted<'a>,
        steps: &[Step<'a>],
        window: &mut Window,
        cx: &mut App,
    ) {
        let node = of.node;
        crate::transform::enter_plane(node, |_| {
            let Some(transform) = &node.transform else {
                return self.paint_group(of, steps, window, cx);
            };
            // A transform layout placed on the box (a wheel row, a lens, a depth alignment
            // or a copy) is its own as well.
            let own = node.placed_transform.is_some()
                || self.style(node).is_some_and(crate::transform::has_own);
            // The text clip of an ancestor leaves out what has a transform of its own
            // (measured in Chrome); its own text clip still applies.
            let _glyphs = own.then(crate::glyph_paint::suspend);
            crate::transform::paint(
                node,
                transform,
                own,
                self.scale,
                window,
                cx,
                |target, scale, window, cx| {
                    if std::ptr::eq(target, node) {
                        return self.paint_group(of, steps, window, cx);
                    }
                    // The boxes moved, so the steps of the old ones no longer apply.
                    let painter = SharedPainter::new(self.context, self.env, self.coverage, scale);
                    let of = Painted {
                        node: target,
                        opacity: of.opacity,
                    };
                    let steps = crate::paint_order::order_inside(&painter, of);
                    collect_raised(&steps, &mut painter.raised.borrow_mut());
                    painter.paint_group(&of, &steps, window, cx);
                },
            );
        });
    }

    /// The effects of one box on everything it holds.
    fn paint_group(&self, of: &Painted<'a>, steps: &[Step<'a>], window: &mut Window, cx: &mut App) {
        let node = of.node;
        let areas = self
            .context
            .clips
            .get(&node.id)
            .map(|clips| group::clip_areas(self, node, clips));
        // A clip shape drawn by the CPU group has its antialiased edge and no row clip.
        if areas.is_some() && self.paint_cpu_group(of, steps, window, cx) {
            return;
        }
        let tried = areas.is_some();
        // A colour filter that never clamps is exact per painted colour; see `color_filter`.
        // The tint of a repeated copy multiplies what its own filter gives.
        let own = self
            .style(node)
            .and_then(|values| crate::effects::matrix(values, self.env));
        let matrix = match (repeated_copy::tint(node), own) {
            (Some(tint), Some(own)) => Some(tint.after(&own)),
            (tint, own) => tint.or(own),
        };
        let mut filtered = |window: &mut Window| {
            // Opacity, a filter or a mask over content may be drawn as one CPU group.
            if !tried && self.paint_cpu_group(of, steps, window, cx) {
                return;
            }
            match matrix {
                Some(matrix) => {
                    // The text inside takes the filter from here, not again from its line.
                    let _applied = crate::glyph_paint::applied(&node.id);
                    crate::color_filter::with(matrix, || self.paint_steps(steps, window, cx))
                }
                None => self.paint_steps(steps, window, cx),
            }
        };
        match areas {
            Some(areas) => clip_path::with_all(window, &areas, &mut filtered),
            None => filtered(window),
        }
    }

    /// Draw the shadow, background and borders of an inline box, one line at a time. The box
    /// is sliced where it wraps: its side borders and rounded corners are only at its real
    /// ends (CSS Fragmentation 3 §box-decoration-break `slice`), unless it is cloned.
    fn paint_inline_box(&self, node: &'a BoxNode, parent_opacity: f32, window: &mut Window) {
        let Some(last) = node.inline_fragments.len().checked_sub(1) else {
            return;
        };
        let values = self.values(node);
        let opacity = self.opacity(node).unwrap_or(parent_opacity);
        if opacity <= 0. || hidden(&values) {
            return;
        }
        // A cloned box is a whole box on every line (layout gave each fragment its edges).
        let clone = keyword(&values, "boxDecorationBreak") == Some("clone");
        for index in 0..=last {
            let (part, visible) = fragment_parts::inline_part(node, index, clone);
            let rect = frame(&part);
            let paint = |window: &mut Window| {
                let radii = elliptical_radii(&values, rect);
                let shadows = box_shadow::layers(&values, self.css_pixel(&node.id), opacity);
                let style = blur_style::BlurStyle::of(&values);
                box_shadow::paint_outer(window, (rect, radii), &shadows, style);
                // A text-clipped background paints through the glyphs; see `paint_fragment`.
                if !crate::glyph_paint::clips_text(&values) {
                    paint_fill(&part, &values, self.env, opacity, window);
                }
                let (padding, padding_radii) = inset(rect, radii, edges(part.border));
                box_shadow::paint_inset(window, padding, padding_radii, &shadows);
                self.paint_border_lines(&part, &values, opacity, window);
            };
            // A cloned part is a whole box with its own edges, so nothing is cut.
            if last == 0 || clone {
                paint(window);
                continue;
            }
            let mask = crate::transform::local_mask(window);
            let clip = fragment_parts::inline_clip(
                &node.inline_fragments[index],
                visible,
                mask,
                window.scale_factor(),
            );
            with_clip(window, clip, Default::default(), paint);
        }
    }

    /// Draw the shadow, background and borders of a block box split over columns, one
    /// fragment at a time (CSS Fragmentation 3 §box-decoration-break).
    fn paint_block_box(&self, node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
        let Some(last) = node.block_fragments.len().checked_sub(1) else {
            return;
        };
        let clone = keyword(values, "boxDecorationBreak") == Some("clone");
        for index in 0..=last {
            let (part, visible) = fragment_parts::block_part(node, index, clone);
            let mut clip = crate::transform::local_mask(window);
            if !clone && index > 0 {
                clip.size.height = clip.bottom() - visible.top();
                clip.origin.y = visible.top();
            }
            if !clone && index < last {
                clip.size.height = visible.bottom() - clip.top();
            }
            let rect = frame(&part);
            // The part has no children or lines of its own; the box's content counts.
            let content = !node.children.is_empty() || !node.text_lines.is_empty();
            with_clip(window, clip, Default::default(), |window| {
                let radii = elliptical_radii(values, rect);
                let shadows = box_shadow::layers(values, self.css_pixel(&node.id), opacity);
                let style = blur_style::BlurStyle::of(values);
                box_shadow::paint_outer(window, (rect, radii), &shadows, style);
                if !crate::effects::paint_background(
                    &part,
                    values,
                    self.env,
                    (opacity, self.scale),
                    content,
                    window,
                ) {
                    paint_fill(&part, values, self.env, opacity, window);
                }
                let (padding, padding_radii) = inset(rect, radii, edges(part.border));
                box_shadow::paint_inset(window, padding, padding_radii, &shadows);
                self.paint_border_lines(&part, values, opacity, window);
            });
        }
    }

    /// The borders that the cells of a table share. Each line looks like the side of the
    /// element it belongs to.
    fn paint_table_lines(&self, of: &Painted<'a>, window: &mut Window) {
        for line in of.node.collapsed_borders.iter().flatten() {
            let Some(values) = self.context.styles.get(&line.node_id) else {
                continue;
            };
            let mut widths = Edges::default();
            let side = match line.side {
                BorderSide::Top => {
                    widths.top = px(line.height as f32);
                    0
                }
                BorderSide::Right => {
                    widths.right = px(line.width as f32);
                    1
                }
                BorderSide::Bottom => {
                    widths.bottom = px(line.height as f32);
                    2
                }
                BorderSide::Left => {
                    widths.left = px(line.width as f32);
                    3
                }
            };
            let sides = border_sides(values, widths);
            let rect = Bounds::new(
                point(
                    px((of.node.x + line.x) as f32),
                    px((of.node.y + line.y) as f32),
                ),
                size(px(line.width as f32), px(line.height as f32)),
            );
            let Stroke { style, color, .. } = sides[side];
            let Some(halves) = line_style::shared_halves(style, color) else {
                paint_ring(rect, Default::default(), sides, of.opacity, window);
                continue;
            };
            let upright = matches!(line.side, BorderSide::Left | BorderSide::Right);
            for (index, color) in halves.into_iter().enumerate() {
                let mut half = rect;
                if upright {
                    half.size.width *= 0.5;
                    half.origin.x += half.size.width * index as f32;
                } else {
                    half.size.height *= 0.5;
                    half.origin.y += half.size.height * index as f32;
                }
                crate::transform::fill_rect(
                    window,
                    half,
                    Default::default(),
                    with_opacity(hsla(color), of.opacity),
                );
            }
        }
    }

    /// The border image when one is drawn, the border lines otherwise.
    fn paint_border_lines(
        &self,
        node: &BoxNode,
        values: &Values,
        opacity: f32,
        window: &mut Window,
    ) {
        if node.collapsed_borders.is_some() {
            return;
        }
        let border = [
            node.border.top,
            node.border.right,
            node.border.bottom,
            node.border.left,
        ]
        .map(|width| width as f32);
        let unit = self.css_pixel(&node.id);
        around_legend(node, window, &mut |window| {
            if !border_image::paint(
                window,
                frame(node),
                border,
                values,
                self.env,
                (opacity, unit),
            ) {
                paint_border(node, values, opacity, window);
            }
        });
    }

    /// The values of a box at the scale it is painted at.
    fn values(&self, node: &BoxNode) -> Rc<Values> {
        if let Some(values) = self.scaled.borrow().get(&node.id) {
            return values.clone();
        }
        let mut values = self
            .context
            .styles
            .get(&node.id)
            .cloned()
            .unwrap_or_default();
        let unit = self.css_pixel(&node.id);
        if unit != 1.0 {
            for (name, value) in &mut values {
                if let crate::RValue::Length(crate::LengthValue::Px(length)) = value {
                    *length *= unit;
                } else {
                    crate::fill_layers::scale_value(name, value, unit, self.env);
                }
            }
        }
        if paints_own_style(node) {
            use_edges(&mut values, node);
        }
        // A line without a color has the one of the text. Three-dimensional lines of other
        // boxes are gray then, those of a table are not (measured in Chrome).
        if matches!(node.tag.as_deref(), Some("table" | "td" | "th"))
            && !values.contains_key("borderColor")
        {
            let color = color_value(&values, "color").unwrap_or(0x000000ff);
            values.insert("borderColor".to_owned(), crate::RValue::Color(color));
        }
        let values = Rc::new(values);
        self.scaled
            .borrow_mut()
            .insert(node.id.clone(), values.clone());
        values
    }

    fn native(&self, node: &BoxNode, values: &Values) -> Option<&'a Value> {
        self.context
            .nodes
            .get(&node.id)
            .filter(|entry| control_native_chrome(entry, values))
    }

    /// Whether the box itself draws anything around its content.
    fn decorates(&self, of: &Painted<'a>) -> bool {
        let node = of.node;
        // The block container draws an inline box, line by line, under its text.
        of.opacity > 0.0
            && node.kind != "text"
            && node.inline_fragments.is_empty()
            // An empty box still casts its shadow.
            && (node.width > 0.0
                || node.height > 0.0
                || self.style(node).is_some_and(|values| values.contains_key("boxShadow")))
    }

    fn paint_decoration(&self, of: &Painted<'a>, window: &mut Window) {
        let opacity = of.opacity;
        let node = &*decorated_box(of.node);
        let rect = frame(node);
        if node.kind == "placeholder" {
            paint_missing(rect, window);
            return;
        }
        let values = self.values(node);
        let values = values.as_ref();
        if hidden(values) {
            return;
        }
        // Avoid submitting off-band boxes when a rounded clip has multiple bands.
        if !box_shadow::casts(values)
            && !values.contains_key("filter")
            && !values.contains_key("borderImage")
            && !values.contains_key("boxShape")
            && !rect.intersects(&crate::transform::local_mask(window))
        {
            return;
        }
        if box_extras::hidden_empty_cell(node, values, self.context) {
            return;
        }
        if !node.block_fragments.is_empty() && self.native(node, values).is_none() {
            self.paint_block_box(node, values, opacity, window);
            return;
        }
        if (box_shape::applies(values) || node.edge_cutout.is_some())
            && self.paint_box_shape(node, values, opacity, window)
        {
            return;
        }
        let radii = elliptical_radii(values, rect);
        let shadows = box_shadow::layers(values, self.css_pixel(&node.id), opacity);
        let style = blur_style::BlurStyle::of(values);
        box_shadow::paint_outer(window, (rect, radii), &shadows, style);
        // A value bar is painted between the background and an inset shadow.
        let bar = self
            .context
            .nodes
            .get(&node.id)
            .filter(|entry| control_value::is_bar(entry));
        if let Some(entry) = bar.filter(|entry| control_value::native(entry, values)) {
            let look = (self.env, self.dark(&node.id));
            control_value::paint(node, entry, values, look, opacity, window);
            box_shadow::paint_inset(window, rect, radii, &shadows);
            return;
        }
        if bar.is_none()
            && let Some(entry) = self.native(node, values)
        {
            self.paint_native_control(node, entry, values, opacity, window);
            return;
        }
        let content = !node.children.is_empty()
            || !node.text_lines.is_empty()
            || !node.inline_ellipses.is_empty()
            || bar.is_some()
            || self.is_image(node);
        let mut fill = |window: &mut Window| {
            if !crate::effects::paint_background(
                node,
                values,
                self.env,
                (opacity, self.scale),
                content,
                window,
            ) {
                paint_fill(node, values, self.env, opacity, window);
            }
        };
        match self.cells_of_row(node, values) {
            Some(cells) => {
                for cell in cells {
                    with_clip(window, cell, Default::default(), &mut fill);
                }
            }
            None => fill(window),
        }
        popover_arrow::paint(node, values, opacity, window);
        let (padding, padding_radii) = inset(rect, radii, edges(node.border));
        box_shadow::paint_inset(window, padding, padding_radii, &shadows);
        self.paint_border_lines(node, values, opacity, window);
        if let Some(entry) = bar {
            let look = (self.env, self.dark(&node.id));
            control_value::paint(node, entry, values, look, opacity, window);
        }
        // Gap decorations are painted just above the border (CSS Gaps 1).
        gap_rule::paint(node, values, (opacity, self.scale), window);
        if let Some(entry) = self.context.nodes.get(&node.id) {
            native_paint::paint_particles(node, entry, self.scale, opacity, window);
        }
    }

    fn paint_scroll_indicators(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        if !hidden(&values) {
            scroll_indicators::paint(of.node, &values, of.opacity, window);
        }
    }

    fn paint_resize_handle(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        if !hidden(&values) {
            box_extras::paint_resize_handle(of.node, &values, (of.opacity, self.scale), window);
        }
    }

    fn paint_image(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        if hidden(&values) || !frame(of.node).intersects(&crate::transform::local_mask(window)) {
            return;
        }
        if let Some(entry) = self.context.nodes.get(&of.node.id) {
            paint_image_node(self, of.node, entry, &values, of.opacity, window);
        }
    }

    fn has_content(&self, node: &'a BoxNode) -> bool {
        if self
            .style(node)
            .is_some_and(|values| keyword(values, "contentVisibility") == Some("hidden"))
        {
            return false;
        }
        let entry = self.context.nodes.get(&node.id);
        if entry.is_some_and(media_controls::has_panel) || broken_image::shows(self, node) {
            return true;
        }
        // An image is shown instead of the text and children.
        if self.is_image(node) {
            return false;
        }
        !node.text_lines.is_empty()
            || !node.inline_ellipses.is_empty()
            || node
                .children
                .iter()
                .any(|child| !child.inline_fragments.is_empty())
            || self.context.nodes.get(&node.id).is_some_and(|entry| {
                control_text::shown(entry).is_some()
                    || native_controls::has_parts(entry)
                    || caret::shows(entry)
            })
    }

    /// The inline boxes of a block container, outer ones first.
    fn paint_inline_boxes(&self, parent: &'a BoxNode, opacity: f32, window: &mut Window) {
        for child in &parent.children {
            if child.inline_fragments.is_empty() || self.raised.borrow().contains(&child.id) {
                continue;
            }
            self.paint_inline_box(child, opacity, window);
            let opacity = self.opacity(child).unwrap_or(opacity);
            self.paint_inline_boxes(child, opacity, window);
        }
    }

    /// The raised inline box of `container` that a text node is in.
    fn raised_box(&self, container: &BoxNode, text: Option<&str>) -> Option<String> {
        let raised = self.raised.borrow();
        if raised.is_empty() {
            return None;
        }
        let mut next = text;
        while let Some(id) = next.filter(|id| *id != container.id) {
            if raised.contains(id) {
                return Some(id.to_owned());
            }
            next = self.context.parents.get(id).map(String::as_str);
        }
        None
    }

    /// The lines of a block container that belong to one raised inline box, or to none.
    fn paint_lines(
        &self,
        container: &BoxNode,
        raised: Option<&str>,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        for fragment in &container.text_lines {
            if control_text::is_stand_in(fragment) {
                continue;
            }
            let mask = crate::transform::local_mask(window);
            let baseline = px((container.y + fragment.baseline) as f32);
            let extent = px((fragment.height + fragment.style.font.size) as f32);
            if !fragment.list_marker
                && (baseline + extent < mask.top() || baseline - extent > mask.bottom())
            {
                continue;
            }
            if self
                .raised_box(container, fragment.node_id.as_deref())
                .as_deref()
                == raised
            {
                self.paint_fragment(container, fragment, opacity, window, cx);
            }
        }
    }

    fn paint_content(&self, of: &Painted<'a>, window: &mut Window, cx: &mut App) {
        let Painted { node, opacity } = *of;
        // An inline box is drawn with the block container that holds its text.
        if node.inline_fragments.is_empty() {
            self.paint_inline_boxes(node, opacity, window);
        }
        self.paint_lines(node, None, opacity, window, cx);
        // Current layouts emit the measured ellipsis in textLines too.
        // Anchor-only trees still need a glyph, at the supplied baseline.
        for anchor in &node.inline_ellipses {
            if node.text_lines.iter().any(|f| {
                f.text == "…"
                    && f.line == anchor.line
                    && f.x == anchor.x
                    && f.baseline == anchor.baseline
            }) {
                continue;
            }
            let fragment = TextLineFragment {
                line: anchor.line,
                text: "…".into(),
                node_id: None,
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                x: anchor.x,
                y: anchor.y,
                width: anchor.available,
                height: anchor.height,
                baseline: anchor.baseline,
                style: anchor.style.clone(),
            };
            self.paint_fragment(node, &fragment, opacity, window, cx);
        }
        self.paint_broken_image(node, opacity, window);
        let values = self.values(node);
        if let Some(entry) = self.context.nodes.get(&node.id)
            && media_controls::has_panel(entry)
        {
            if !hidden(&values) {
                self.paint_media_controls((node, opacity), entry, &values, window, cx);
            }
            return;
        }
        let control = matches!(self.tag(node), "input" | "textarea" | "select")
            || self.native(node, &values).is_some();
        if node.text_lines.iter().all(control_text::is_stand_in)
            && control
            && !hidden(&values)
            && let Some(entry) = self.context.nodes.get(&node.id)
        {
            self.paint_control_content((node, opacity), entry, &values, window, cx);
        }
    }

    fn paint_outline(&self, of: &Painted<'a>, window: &mut Window) {
        let values = self.values(of.node);
        let rect = frame(of.node);
        // An empty box still has an outline (CSS UI 4 §5).
        if hidden(&values) || box_extras::hidden_empty_cell(of.node, &values, self.context) {
            return;
        }
        if keyword(&values, "outlineStyle") == Some("auto") {
            let shape = (&*values, rect, elliptical_radii(&values, rect));
            self.paint_focus_ring(of.node, shape, of.opacity, window);
            return;
        }
        if let Some((outer, radii, stroke)) = outline(
            &values,
            rect,
            elliptical_radii(&values, rect),
            self.css_pixel(&of.node.id),
        ) {
            paint_ring(outer, radii, [stroke; 4], of.opacity, window);
        }
    }
}

/// Element painting the shared-layout box tree. The canvas fills the viewport; every box
/// and text fragment is painted at its exact computed viewport coordinates, in the order
/// [`crate::paint_order`] gives.
pub fn render_shared_tree(
    tree: &BoxTree,
    context: &SharedPaintContext,
    env: &RenderEnv,
    coverage: GlyphCoverage,
    background: u32,
) -> gpui::AnyElement {
    let root = context.scrolled_root(&tree.root);
    let styles = context.clone();
    let env = env.clone();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, cx| {
            crate::raster::release(window);
            window.paint_quad(fill(bounds, hsla(background)));
            SharedPainter::new(&styles, &env, &coverage, 1.0)
                .with_canvas(&root.id, background)
                .paint_tree(&root, window, cx);
            crate::raster::forward(cx);
        },
    );
    canvas.size_full().into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_borders_are_exact_under_every_transform() {
        let mut values = Values::new();
        values.insert(
            "borderStyle".into(),
            crate::RValue::Keyword("dashed".into()),
        );
        values.insert(
            "transformDepthMode".into(),
            crate::RValue::Keyword("shared".into()),
        );
        for operation in [
            serde_json::json!({ "rotate": { "degrees": 30 } }),
            serde_json::json!({ "skew": { "x": 20, "y": 0 } }),
            serde_json::json!({ "rotate3d": { "x": 0, "y": 1, "z": 0, "degrees": 40 } }),
        ] {
            values.insert(
                "transform".into(),
                crate::RValue::Transforms(serde_json::json!({ "operations": [operation] })),
            );
            for property in ["transform", "perspectiveDistance", "transformDepthMode"] {
                assert!(paints_property(&values, property), "{property}");
            }
            let mut report = crate::RenderReport::default();
            leave_transform(enter_transform(&values, &RenderEnv::default(), &mut report));
            assert!(report.unrenderable.is_empty());
        }
    }

    #[test]
    #[cfg(not(target_family = "wasm"))]
    fn generic_families_are_the_fonts_chrome_draws() {
        // Chrome draws `system-ui` in the platform UI font, the generic `sans-serif` in
        // Arial, and text without an installed family in Times New Roman.
        assert_eq!(shared_family_names("system-ui", false), [".SystemUIFont"]);
        assert_eq!(
            shared_family_names("-apple-system, system-ui, sans-serif", false),
            [".SystemUIFont", "Arial"]
        );
        assert_eq!(shared_family_names("", false), ["Arial"]);
        assert_eq!(
            shared_family_names("Nonexistent", true),
            ["Nonexistent", "Times New Roman"]
        );
        // Chrome 1260 knows none of these names and draws its standard font: 237.03px for
        // "Hamburgefonstiv 0123 WMil" at 20px, as in Times New Roman.
        for unknown in ["-apple-system", "ui-monospace", "ui-sans-serif", "SF Mono"] {
            let families = shared_family_names(unknown, true);
            assert_eq!(families, ["Times New Roman"], "{unknown}");
        }
        assert_eq!(shared_family_names("", true), ["Times New Roman"]);
        assert_eq!(shared_family_names("serif", true), ["Times New Roman"]);
    }

    /// SVG text in Chrome inherits the page's family: `Arial` text in an inline SVG measured
    /// 80.06px wide where the standard Times measured 77.23px.
    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn svg_text_takes_the_families_of_the_page() {
        assert_eq!(svg_font_family("Arial"), "'Arial', 'Times New Roman'");
        assert_eq!(generic_family("sans-serif"), "Arial");
        assert_eq!(generic_family(""), "Times New Roman");
        let node = serde_json::json!({"kind": "element", "id": "s", "tag": "svg",
            "props": {}, "style": [], "children": [], "location": {}});
        let svg = serialized_inline_svg_in_box(
            &node,
            None,
            &RenderEnv::default(),
            (None, Some(svg_font_family("Arial"))),
        )
        .expect("serialize");
        assert!(
            svg.contains(r#"font-family="'Arial', 'Times New Roman'""#),
            "{svg}"
        );
    }

    #[test]
    fn insets_apply_at_the_edges_of_the_decorating_box_not_of_each_text_node() {
        // `<u>foo <b>bar</b> baz</u>`: three text nodes, one decorating box.
        let part = |id: &str, line: usize, x: f64| -> dui_layout::TextLineFragment {
            serde_json::from_value(serde_json::json!({
                "line": line, "text": id, "nodeId": id, "x": x, "y": 0.0, "width": 10.0,
                "height": 10.0, "baseline": 8.0,
                "style": {"font": {"family": "sans-serif", "size": 10.0, "weight": 400.0,
                    "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal",
                    "overflowWrap": "normal"}
            }))
            .unwrap()
        };
        let parts = [
            part("foo", 0, 0.0),
            part("bar", 0, 20.0),
            part("baz", 1, 0.0),
        ];
        let all = |_: &dui_layout::TextLineFragment| true;
        let reach = |left, right, first, last| crate::decoration::Reach {
            left,
            right,
            first,
            last,
        };
        assert_eq!(
            box_reach(&parts, &parts[0], all),
            reach(0.0, 30.0, true, false)
        );
        assert_eq!(
            box_reach(&parts, &parts[1], all),
            reach(-20.0, 10.0, true, false)
        );
        assert_eq!(
            box_reach(&parts, &parts[2], all),
            reach(0.0, 10.0, false, true)
        );
        // The bold box alone decorates only its own text.
        let bold = |other: &dui_layout::TextLineFragment| other.text == "bar";
        assert_eq!(
            box_reach(&parts, &parts[1], bold),
            reach(0.0, 10.0, true, true)
        );
    }

    #[test]
    fn a_right_to_left_bracket_on_its_own_is_mirrored() {
        let part = |text: &str, right_to_left: bool| -> dui_layout::TextLineFragment {
            serde_json::from_value(serde_json::json!({
                "line": 0, "text": text, "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
                "baseline": 8.0, "rightToLeft": right_to_left,
                "style": {"font": {"family": "Arial", "size": 10.0, "weight": 400.0,
                    "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal",
                    "overflowWrap": "normal"}
            }))
            .unwrap()
        };
        // `<div dir=rtl>(123) שלום</div>`: Chrome shows `שלום (123)`.
        assert_eq!(shown_text(&part("(", true)), ")");
        assert_eq!(shown_text(&part(") ", true)), " (");
        assert_eq!(shown_text(&part("(", false)), "(");
        // The font system mirrors a bracket beside a letter itself.
        assert_eq!(shown_text(&part("(שלום", true)), "(שלום");
    }

    #[test]
    fn stroked_text_lines_are_reported_where_they_are_not_exact() {
        let reported = |operation: Value, clips: bool| {
            let mut parent = Values::new();
            parent.insert(
                "transform".into(),
                crate::RValue::Transforms(serde_json::json!({ "operations": [operation] })),
            );
            if clips {
                parent.insert("overflowX".into(), crate::RValue::Keyword("hidden".into()));
            }
            let mut child = Values::new();
            child.insert(
                "textDecorationStyle".into(),
                crate::RValue::Keyword("wavy".into()),
            );
            let mut report = crate::RenderReport::default();
            let outer = enter_transform(&parent, &RenderEnv::default(), &mut report);
            assert!(report.unrenderable.is_empty());
            let inner = enter_transform(&child, &RenderEnv::default(), &mut report);
            leave_transform(inner);
            leave_transform(outer);
            assert_eq!(PLACED.with(std::cell::Cell::get), Placed::default());
            report.unrenderable.len()
        };
        let rotate = |degrees: f64| serde_json::json!({ "rotate": { "degrees": degrees } });
        let skew = serde_json::json!({ "skew": { "x": 20, "y": 0 } });
        assert_eq!(reported(skew, false), 1);
        // A rotation keeps the width of a stroke, but a rotated clip has slanted edges.
        assert_eq!(reported(rotate(20.0), false), 0);
        assert_eq!(reported(rotate(45.0), true), 1);
        assert_eq!(reported(rotate(90.0), true), 0);
        let double = serde_json::json!({ "scale": { "x": 2, "y": 2 } });
        assert_eq!(reported(double, true), 0);
    }

    fn glyph_run(indices: &[usize]) -> gpui::ShapedRun {
        gpui::ShapedRun {
            font_id: gpui::FontId(0),
            glyphs: indices
                .iter()
                .map(|&index| gpui::ShapedGlyph {
                    id: gpui::GlyphId(1),
                    index,
                    position: point(px(0.), px(0.)),
                    is_emoji: false,
                })
                .collect(),
        }
    }

    #[test]
    fn preserved_line_breaks_draw_no_glyph() {
        assert_eq!(super::line_glyphs("plain text"), "plain text");
        assert_eq!(super::line_glyphs("\n"), "");
        assert_eq!(super::line_glyphs("a\r\nb\n"), "ab");
    }

    #[test]
    fn word_spacing_moves_only_clusters_after_separators() {
        let layout = gpui::LineLayout {
            width: px(30.),
            runs: vec![glyph_run(&[0, 1]), glyph_run(&[2, 3, 5])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "a b\u{a0}c", 0., 3., None);
        assert_eq!(tracked.width, px(36.));
        assert_eq!(tracked.runs[0].glyphs[1].position.x, px(0.));
        assert_eq!(tracked.runs[1].glyphs[0].position.x, px(3.));
        assert_eq!(tracked.runs[1].glyphs[2].position.x, px(6.));
        assert_eq!(layout.runs[1].glyphs[2].position.x, px(0.));
    }

    #[test]
    fn negative_tracking_moves_glyphs_across_runs_and_keeps_cached_positions() {
        let layout = gpui::LineLayout {
            width: px(140.),
            runs: vec![glyph_run(&[0, 1, 2]), glyph_run(&[3, 4, 5, 6, 7, 8])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "123456789", -0.75, 0., None);
        assert_eq!(tracked.width, px(133.25));
        assert_eq!(tracked.runs[1].glyphs[0].position.x, px(-2.25));
        assert_eq!(tracked.runs[1].glyphs[5].position.x, px(-6.));
        assert_eq!(layout.runs[1].glyphs[5].position.x, px(0.));
    }

    #[test]
    fn tracking_preserves_combining_marks_and_follows_visual_order() {
        let layout = gpui::LineLayout {
            width: px(20.),
            runs: vec![glyph_run(&[3, 0, 1])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "a\u{301}b", 2., 0., None);
        assert_eq!(tracked.width, px(24.));
        assert_eq!(tracked.runs[0].glyphs[0].position.x, px(0.));
        assert_eq!(tracked.runs[0].glyphs[1].position.x, px(2.));
        assert_eq!(tracked.runs[0].glyphs[2].position.x, px(2.));
    }

    fn rect(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(width), px(height)),
        }
    }

    fn values_with_radius(value: crate::LengthValue) -> BTreeMap<String, crate::RValue> {
        BTreeMap::from([("borderRadius".to_owned(), crate::RValue::Length(value))])
    }

    #[test]
    fn percentage_radius_uses_border_box_width_and_height_by_axis() {
        let radii = elliptical_radii(
            &values_with_radius(crate::LengthValue::Fraction(0.05)),
            rect(300.0, 320.0),
        );
        assert_eq!(
            radii.top_left,
            EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            }
        );
        assert_eq!(circular_radii(rect(400., 300.), radii), None);
    }

    #[test]
    fn overflowing_radii_scale_all_corners_uniformly() {
        let radii = elliptical_radii(
            &values_with_radius(crate::LengthValue::Px(200.0)),
            rect(300.0, 320.0),
        );
        for corner in [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ] {
            assert_eq!(
                corner,
                EllipticalRadius {
                    horizontal: 150.0,
                    vertical: 150.0,
                    curve: None,
                    beyond: (0.0, 0.0),
                }
            );
        }
    }

    #[test]
    fn border_inner_radii_are_inset_by_edge_widths() {
        let outer = EllipticalRadii {
            top_left: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            top_right: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            bottom_right: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            bottom_left: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
        };
        let inner = inset_border_radii(outer, Edges::all(px(8.0)), 284.0, 304.0);
        assert_eq!(
            inner.top_left,
            EllipticalRadius {
                horizontal: 7.0,
                vertical: 8.0,
                curve: None,
                beyond: (0.0, 0.0),
            }
        );
    }

    use crate::{
        LengthValue::Px,
        RValue::{Color, Keyword, Length, Position},
    };
    use serde_json::json;

    #[test]
    fn every_border_visibility_combination_is_independent() {
        let widths = Edges {
            top: px(1.),
            right: px(2.),
            bottom: px(3.),
            left: px(4.),
        };
        for mask in 0..16 {
            let mut values = Values::new();
            for (i, name) in ["Top", "Right", "Bottom", "Left"].iter().enumerate() {
                let style = if mask & (1 << i) == 0 {
                    ["hidden", "none"][i % 2]
                } else {
                    ["solid", "dotted", "dashed", "solid"][i]
                };
                values.insert(format!("border{name}Style"), Keyword(style.into()));
                values.insert(format!("border{name}Color"), Color(i as u32 + 10));
            }
            for (i, side) in border_sides(&values, widths).iter().enumerate() {
                assert_eq!(
                    side.width,
                    px(if mask & (1 << i) == 0 {
                        0.
                    } else {
                        i as f32 + 1.
                    })
                );
                assert_eq!(side.color, i as u32 + 10);
                if side.width > px(0.) {
                    assert_eq!(side.style, ["solid", "dotted", "dashed", "solid"][i]);
                }
            }
        }
    }

    #[test]
    fn border_fallbacks_prioritize_side_then_shorthand_then_current_color() {
        let mut values = Values::from([
            ("borderStyle".into(), Keyword("solid".into())),
            ("borderTopStyle".into(), Keyword("none".into())),
            ("borderColor".into(), Color(0x001122ff)),
            ("borderRightColor".into(), Color(0xff1122ff)),
            ("color".into(), Color(0x112233ff)),
        ]);
        let sides = border_sides(&values, Edges::all(px(2.)));
        assert_eq!(sides.map(|s| s.width), [px(0.), px(2.), px(2.), px(2.)]);
        assert_eq!(sides[1].color, 0xff1122ff);
        assert_eq!(sides[2].color, 0x001122ff);
        values.remove("borderColor");
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0x112233ff
        );
        // Chrome, `border-left: 3px groove; color: #123456` draws the shades of `#eee`.
        values.insert("borderLeftStyle".into(), Keyword("groove".into()));
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0xeeeeeeff
        );
        values.insert("borderLeftColor".into(), Color(0x123456ff));
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0x123456ff
        );
    }

    #[test]
    fn outline_tracks_offset_and_rounding_outside_layout() {
        let base = rect(120., 40.);
        let mut values = values_with_radius(Px(6.));
        values.insert("outlineWidth".into(), Length(Px(3.)));
        values.insert("outlineColor".into(), Color(0x223344ff));
        let radii = elliptical_radii(&values, base);
        for style in ["solid", "dotted", "dashed"] {
            values.insert("outlineStyle".into(), Keyword(style.into()));
            for offset in [-5., 0., 4.] {
                values.insert("outlineOffset".into(), Length(Px(offset)));
                let (outer, r, s) = outline(&values, base, radii, 1.).expect("ring");
                assert_eq!(outer.dilate(-s.width), base.dilate(px(offset)));
                assert_eq!(r.top_left.horizontal, 9. + offset);
                assert_eq!(
                    s,
                    Stroke {
                        style,
                        width: px(3.),
                        color: 0x223344ff
                    }
                );
            }
        }
        values.insert("outlineStyle".into(), Keyword("none".into()));
        assert!(outline(&values, base, radii, 1.).is_none());
    }

    #[test]
    fn control_part_colors_paint_only_as_colors_or_auto() {
        let with = |value: crate::RValue| {
            let mut values = Values::new();
            values.insert("accentColor".into(), value);
            values
        };
        let accent = with(crate::RValue::Color(0xff0000ff));
        assert!(paints_property(&accent, "accentColor"));
        assert_eq!(control_part_color(&accent, "accentColor"), Some(0xff0000ff));
        let auto = with(crate::RValue::Keyword("auto".into()));
        assert!(paints_property(&auto, "accentColor"));
        assert_eq!(control_part_color(&auto, "accentColor"), None);
        assert!(!paints_property(
            &with(crate::RValue::Number(1.0)),
            "accentColor"
        ));
        // No thumb is drawn, so a thumb colour stays reported.
        assert!(!paints_property(&Values::new(), "controlThumbColor"));
    }

    #[test]
    fn shadows_keep_valid_siblings_and_inset_layers_in_paint_order() {
        let (shadows, issues) = crate::parse_box_shadow(
            "1px -2px 3px -4px #12345680, inset 0 0 2px 1px #ffffff, #aabbcc 0 4px, 1px #000000",
            2.,
            0.5,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(shadows.len(), 3);
        assert_eq!(shadows[0].offset, contour_point(0., 8.));
        assert_eq!(shadows[0].blur_radius, px(0.));
        assert!(!shadows[0].inset);
        assert!(shadows[1].inset);
        assert_eq!(shadows[1].blur_radius, px(4.));
        assert_eq!(shadows[1].spread_radius, px(2.));
        assert_eq!(shadows[2].offset, contour_point(2., -4.));
        assert_eq!(shadows[2].blur_radius, px(6.));
        assert_eq!(shadows[2].spread_radius, px(-8.));
        assert_eq!(shadows[2].color, hsla(0x12345680).opacity(0.5));
        // `inset` comes first in the canonical list and only once.
        for misplaced in ["0 inset 0 #ffffff", "inset inset 0 0 #ffffff"] {
            assert_eq!(
                crate::parse_box_shadow(misplaced, 1., 1.).1.len(),
                1,
                "{misplaced}"
            );
        }
        assert_eq!(crate::parse_box_shadow("none", 1., 1.).1.len(), 0);
        for invalid in [
            "1px #ffffff",
            "0 0 -1px #ffffff",
            "0 0 0 0 0 #ffffff",
            "0 0 #invalid",
            "NaNpx 0 #ffffff",
        ] {
            let (shadows, issues) = crate::parse_box_shadow(invalid, 1., 1.);
            assert!(shadows.is_empty() && issues.len() == 1, "{invalid}");
        }
    }

    #[test]
    fn all_image_fits_use_intrinsic_size_and_signed_free_space() {
        let area = rect(100., 100.);
        for (fit, intrinsic, w, h) in [
            ("fill", (80., 40.), 100., 100.),
            ("cover", (80., 40.), 200., 100.),
            ("contain", (80., 40.), 100., 50.),
            ("none", (80., 40.), 80., 40.),
            ("scale-down", (80., 40.), 80., 40.),
            ("scale-down", (400., 200.), 100., 50.),
            ("cover", (20., 50.), 100., 250.),
        ] {
            let values = Values::from([("replacedContentFit".into(), Keyword(fit.into()))]);
            let draw = fitted_rect(area, intrinsic, &values, &RenderEnv::default(), 1.)
                .expect("valid image");
            assert_eq!(draw.size, size(px(w), px(h)));
            assert_eq!(draw.center(), area.center());
        }
        assert!(fitted_rect(area, (0., 50.), &Values::new(), &RenderEnv::default(), 1.).is_none());
    }

    #[test]
    fn object_position_scales_lengths_and_uses_negative_free_space_for_percentages() {
        let mut values = Values::from([
            ("replacedContentFit".into(), Keyword("cover".into())),
            (
                "replacedContentPosition".into(),
                Position(json!({
                    "kind":"position","x":{"alignment":1,"offset":{"unit":"percent","value":-25}},
                    "y":{"alignment":0,"offset":{"unit":"px","value":-8}}
                })),
            ),
        ]);
        let area = Bounds {
            origin: contour_point(10., 20.),
            ..rect(100., 100.)
        };
        let draw = |values: &Values| {
            fitted_rect(area, (200., 100.), values, &RenderEnv::default(), 0.5).expect("fit")
        };
        assert_eq!(draw(&values).origin, contour_point(-65., 16.));
        values.insert("replacedContentFit".into(), Keyword("fill".into()));
        assert_eq!(draw(&values).origin, contour_point(10., 16.));
        values.insert("replacedContentFit".into(), Keyword("none".into()));
        assert_eq!(draw(&values).size, size(px(100.), px(50.)));
    }

    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQg0AD3oDfnfpf5cAAAAASUVORK5CYII=";

    #[test]
    fn data_images_decode_once_and_retain_straight_alpha() {
        let context = SharedPaintContext::default();
        let node = json!({"props":{"src":{"kind":"literal","value":PNG}}});
        let env = RenderEnv::default();
        let a = context.image(&node, &env, 0.5).expect("decoded PNG");
        let b = context.clone().image(&node, &env, 0.5).expect("cached");
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.as_bytes(0), Some(&[0, 0, 255, 128, 255, 0, 0, 64][..]));
        assert_eq!(
            context
                .image(&node, &env, 1.)
                .expect("opaque")
                .as_bytes(0)
                .expect("frame")[3],
            255
        );
        assert!(data_bytes("data:image/png;base64,??").is_none());
        assert_eq!(
            &*data_bytes("data:image/png,%89PNG").expect("URL escapes"),
            b"\x89PNG"
        );
    }

    #[test]
    fn svg_text_has_latin_and_hangul_fallback_for_missing_families() {
        for label in ["Tea", "쌀"] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><text x="1" y="22" font-family="Absent, serif">{label}</text></svg>"#
            );
            let image = Vector::read(svg.as_bytes())
                .and_then(|svg| svg.drawing(64, 32, 1.))
                .expect("visible SVG text");
            assert!(
                image
                    .as_bytes(0)
                    .expect("pixels")
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] > 0)
            );
        }
    }

    #[test]
    fn archived_svg_uses_verified_bytes_and_never_resolves_external_images() {
        let env = RenderEnv::default();
        let context = SharedPaintContext {
            archive_only: true,
            ..Default::default()
        };
        let node = json!({"props":{"assetSrc":{"kind":"literal","value":"asset-icon.svg"},"intrinsicWidth":{"kind":"literal","value":2}}});
        let svg=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 1"><rect width="1" height="1" fill="red"/><image href="file:///private" x="1" width="1" height="1"/></svg>"#;
        context.insert_image_asset("asset-icon.svg".into(), Arc::from(&svg[..]));
        let vector = context.vector_image(&node, &env).expect("SVG");
        let image = context
            .vector_pixels(vector, (2, 1), 1., image_content::FROM_IMAGE)
            .expect("pixels");
        assert_eq!(image.as_bytes(0), Some(&[0, 0, 255, 255, 0, 0, 0, 0][..]));
    }

    #[test]
    fn preloaded_assets_invalidate_misses_and_are_scoped_to_the_archive() {
        let env = RenderEnv::default();
        let context = SharedPaintContext::default();
        let node = json!({"props":{"assetSrc":{"kind":"literal","value":"asset-poster"}}});
        assert!(context.image(&node, &env, 1.).is_none());
        context.insert_image_asset("asset-poster".into(), data_bytes(PNG).expect("bytes"));
        assert_eq!(
            context
                .image(&node, &env, 1.)
                .expect("memory image")
                .size(0)
                .width
                .0,
            2
        );
        assert!(
            SharedPaintContext::default()
                .image(&node, &env, 1.)
                .is_none()
        );
        context.insert_image_asset("asset-poster".into(), Arc::from(&b"invalid"[..]));
        assert!(context.image(&node, &env, 1.).is_none());
    }

    #[test]
    fn zero_sized_wrapper_keeps_descendants_subject_to_overflow() {
        let node: BoxNode = serde_json::from_value(json!({
            "id":"wrapper","kind":"element","x":0,"y":0,"width":0,"height":0,
            "children":[{"id":"child","kind":"element","x":0,"y":0,"width":30,"height":20}]
        }))
        .expect("layout");
        let parent = rect(400., 300.);
        let mut values = BTreeMap::new();
        assert!(overflow_clip(&node, &values, parent).is_none());
        values.insert("overflow".into(), Keyword("hidden".into()));
        assert!(
            overflow_clip(&node, &values, parent)
                .expect("clip")
                .0
                .is_empty()
        );
    }

    #[test]
    fn overflow_uses_padding_box_and_preserves_the_visible_axis() {
        let node:BoxNode = serde_json::from_value(json!({"id":"a","kind":"element","x":10,"y":20,"width":100,"height":50,
            "border":{"left":1,"right":2,"top":3,"bottom":4},"padding":{"left":5,"right":5,"top":5,"bottom":5}})).expect("box");
        let mut values = values_with_radius(Px(10.));
        let parent = rect(400., 300.);
        assert!(overflow_clip(&node, &values, parent).is_none());
        for mode in ["hidden", "clip", "auto", "scroll"] {
            values.insert("overflow".into(), Keyword(mode.into()));
            let (area, r) = overflow_clip(&node, &values, parent).expect("clip");
            assert_eq!(area.origin, contour_point(11., 23.));
            assert_eq!(area.size, size(px(97.), px(43.)));
            assert_eq!(
                r.top_left,
                EllipticalRadius {
                    horizontal: 9.,
                    vertical: 7.,
                    curve: None,
                    beyond: (0.0, 0.0),
                }
            );
            assert_eq!(corner_inset(r.top_left, 0.), 9.);
            assert_eq!(corner_inset(r.top_left, 7.), 0.);
        }
        values.insert("overflowX".into(), Keyword("clip".into()));
        values.insert("overflowY".into(), Keyword("visible".into()));
        let (area, r) = overflow_clip(&node, &values, parent).expect("x clip");
        assert_eq!(area.origin, contour_point(11., 0.));
        assert_eq!(area.size, size(px(97.), px(300.)));
        assert_eq!(r, EllipticalRadii::default());
    }

    #[test]
    fn selected_component_clips_flattened_text_only_for_proven_empty_insets() {
        let inset = |percent| {
            let edge = json!({"value":percent,"unit":"percent"});
            json!({"kind":"clipShape","clips":[{"shape":{"inset":{"left":edge,"right":edge,"top":edge,"bottom":edge}}}]})
        };
        for (value, expected) in [
            (inset(50), 0.),
            (inset(49), 1.),
            (
                json!({"kind":"unresolved","text":"inset(50%)","reason":"unknown winner"}),
                1.,
            ),
        ] {
            let model = json!({"components":[{"id":"other","root":{"kind":"element","id":"other"}},
                {"id":"selected","root":{"kind":"element","id":"parent","children":[
                    {"kind":"element","id":"inline","style":[{"property":"clipShape","value":value}],
                    "children":[{"kind":"text","id":"leaf"}]},
                    {"kind":"text","id":"sibling"}]}}]});
            let context =
                shared_component_paint_context(&model, &RenderEnv::default(), Some("selected"))
                    .expect("selected");
            assert_eq!(context.opacities["leaf"], expected);
            assert_eq!(context.opacities["sibling"], 1.);
            assert!(!context.nodes.contains_key("other"));
        }
    }

    #[test]
    fn a_rect_clip_without_a_width_hides_a_flattened_owner() {
        let zero = json!({"value":0,"unit":"px"});
        let clip: sm::ClipShapeClip = serde_json::from_value(
            json!({"shape":{"rect":{"left":zero,"right":zero,"top":"auto","bottom":"auto"}}}),
        )
        .expect("rect");
        assert!(always_empty(&clip));
    }

    #[test]
    fn the_first_line_colour_reaches_the_first_line_and_the_first_letter() {
        let color = |hex: &str| json!([{"property":"color","value":{"kind":"color","value":hex}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"p","tag":"p","children":[
            {"kind":"text","id":"t"},
            {"kind":"element","id":"own","tag":"span","style":color("#00ff00"),"children":[{"kind":"text","id":"u"}]}],
            "generatedBoxes":{
                "firstLetter":{"kind":"element","id":"p::first-letter","tag":"dui:first-letter","children":[]},
                "firstLine":{"kind":"element","id":"p::first-line","tag":"dui:first-line","style":color("#0000ff"),"children":[]}}}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment = |line: usize| -> dui_layout::TextLineFragment {
            serde_json::from_value(json!({"line":line,"text":"a","x":0,"y":0,"width":5,"height":12,
                "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
                "whiteSpace":"normal","overflowWrap":"normal"}}))
            .expect("fragment")
        };
        let blue = color_value(&context.styles["p::first-line"], "color");
        assert!(blue.is_some());
        assert_eq!(first_line_color(&context, &node, &fragment(0), "t"), blue);
        assert_eq!(
            first_line_color(&context, &node, &fragment(0), "p::first-letter/text"),
            blue
        );
        // Not the second line, and not an element that declares its own colour.
        assert_eq!(first_line_color(&context, &node, &fragment(1), "t"), None);
        assert_eq!(first_line_color(&context, &node, &fragment(0), "u"), None);
    }

    #[test]
    fn the_first_letter_inherits_from_the_element_that_holds_the_text() {
        // Chrome 160: `<p><b style="color:blue;opacity:.3">Hello</b> x</p>` with
        // `p::first-letter{font-size:30px}` and `p::first-line{color:red}` paints a faded
        // blue H: the letter sits in the <b>, and the <b>'s colour beats the first line's.
        let at = json!({"file":"app.html","line":1,"column":1,"start":0,"end":0});
        let text = |id: &str, value: &str| json!({"kind":"text","id":id,"location":at,"parts":[{"kind":"literal","value":value}]});
        let declare = |property: &str, value: Value| {
            json!({"property":property,"value":value,
            "from":{"syntax":"inline","text":"","location":at}})
        };
        let bold = json!({"kind":"element","id":"b","tag":"b","location":at,
            "style":[declare("color", json!({"kind":"color","value":"#0000ff"})),
                declare("opacity", json!({"kind":"number","value":0.3}))],
            "children":[text("hello", "Hello")]});
        let letter = json!({"kind":"element","id":"p::first-letter","tag":sm::GENERATED_FIRST_LETTER_TAG,
            "location":at,"children":[]});
        let line = json!({"kind":"element","id":"p::first-line","tag":sm::GENERATED_FIRST_LINE_TAG,
            "location":at,"style":[declare("color", json!({"kind":"color","value":"#ff0000"}))],"children":[]});
        let host = json!({"kind":"element","id":"p","tag":"p","location":at,
            "children":[bold, text("x", " x")],
            "generatedBoxes":{"firstLetter":letter,"firstLine":line}});
        assert!(
            attached_first_letter(&host).is_some(),
            "a source model node"
        );
        let model = json!({"components":[{"root":host}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let letter_text = "p::first-letter/text";
        assert_eq!(context.parents["p::first-letter"], "b");
        assert_eq!(
            color_value(&context.styles[letter_text], "color"),
            color_value(&context.styles["b"], "color")
        );
        assert!((context.opacities[letter_text] - 0.3).abs() < 1e-6);
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment: dui_layout::TextLineFragment = serde_json::from_value(json!({"line":0,"text":"H","x":0,"y":0,"width":5,"height":12,
            "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
            "whiteSpace":"normal","overflowWrap":"normal"}}))
        .expect("fragment");
        assert_eq!(
            first_line_color(&context, &node, &fragment, letter_text),
            None
        );
        assert!(first_line_color(&context, &node, &fragment, "x").is_some());
    }

    #[test]
    fn the_first_line_colour_does_not_recolour_a_link() {
        // Chrome 160: `p::first-line{color:red}` on `<p><a href=x>Link</a> after</p>` keeps
        // the link #0000ee and paints only ` after` red.
        let model = json!({"components":[{"root":{"kind":"element","id":"p","tag":"p","children":[
            {"kind":"element","id":"a","tag":"a","props":{"href":{"kind":"literal","value":"x"}},
                "children":[{"kind":"text","id":"link"}]},
            {"kind":"text","id":"after"}],
            "generatedBoxes":{"firstLine":{"kind":"element","id":"p::first-line","tag":"dui:first-line",
                "style":[{"property":"color","value":{"kind":"color","value":"#ff0000"}}],"children":[]}}}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        let node: BoxNode = serde_json::from_value(
            json!({"id":"p","kind":"element","x":0,"y":0,"width":100,"height":24}),
        )
        .expect("box");
        let fragment: dui_layout::TextLineFragment = serde_json::from_value(json!({"line":0,"text":"a","x":0,"y":0,"width":5,"height":12,
            "baseline":10,"style":{"font":{"family":"sans-serif","size":10,"weight":400,"italic":false,"letterSpacing":0,"wordSpacing":0},
            "whiteSpace":"normal","overflowWrap":"normal"}}))
        .expect("fragment");
        assert_eq!(first_line_color(&context, &node, &fragment, "link"), None);
        assert!(first_line_color(&context, &node, &fragment, "after").is_some());
    }

    #[test]
    fn text_visibility_inherits_but_descendants_can_restore_it() {
        let style = |v| json!([{"property":"visibility","value":{"kind":"keyword","value":v}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","style":style("hidden"),"children":[
            {"kind":"element","id":"span","children":[{"kind":"text","id":"hidden"}]},
            {"kind":"element","id":"override","style":style("visible"),"children":[{"kind":"text","id":"shown"}]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            keyword(&context.styles["hidden"], "visibility"),
            Some("hidden")
        );
        assert_eq!(
            keyword(&context.styles["shown"], "visibility"),
            Some("visible")
        );
    }

    #[test]
    fn horizontal_input_requires_proven_overflow_and_clamps_without_moving_the_port() {
        let root: BoxNode = serde_json::from_value(
            json!({"id":"port","kind":"element","x":10,"y":20,"width":390,"height":60,
            "children":[{"id":"row","kind":"element","x":10,"y":20,"width":760,"height":60}]}),
        )
        .expect("scroll fixture");
        let at = point(px(50.), px(40.));
        for mode in ["hidden", "clip", "visible", "auto", "scroll"] {
            let mut context = SharedPaintContext::default();
            context
                .styles
                .entry("port".into())
                .or_default()
                .insert("overflowX".into(), Keyword(mode.into()));
            assert!(!context.scroll_horizontal(&root, point(px(0.), px(0.)), -100.));
            if !matches!(mode, "auto" | "scroll") {
                assert!(!context.scroll_horizontal(&root, at, -100.));
                continue;
            }
            assert!(context.scroll_horizontal(&root, at, -500.));
            let projected = context.scrolled_root(&root);
            assert_eq!(projected.x, 10.);
            assert_eq!(projected.children[0].x, -360.);
            assert!(!context.scroll_horizontal(&root, at, -1.));
            assert!(context.scroll_horizontal(&root, at, 500.));
            assert_eq!(context.scrolled_root(&root).children[0].x, 10.);
        }
        assert!(!SharedPaintContext::default().scroll_horizontal(&root, at, -1.));
    }

    #[test]
    fn the_painted_frame_starts_at_the_initial_scroll_offset() {
        let root: BoxNode = serde_json::from_value(json!({
            "id":"port","kind":"element","x":0,"y":0,"width":100,"height":40,
            "scrollOffset":{"x":0,"y":30},
            "children":[{"id":"item","kind":"element","x":0,"y":60,"width":100,"height":20,
                "scrollShift":{"x":0,"y":-30}}]
        }))
        .expect("scrolled port");
        let projected = SharedPaintContext::default().scrolled_root(&root);
        assert_eq!(projected.y, 0.);
        assert_eq!(projected.children[0].y, 30.);
    }

    #[test]
    fn viewer_scrolling_starts_at_the_initial_offset_and_reaches_the_start() {
        // A 390px `overflow-x: auto` port with 760px of content, at `scrollLeft = 300` from
        // layout. Chrome lets the user scroll back to 0 and on to the limit of 370.
        let root: BoxNode = serde_json::from_value(json!({
            "id":"port","kind":"element","x":0,"y":0,"width":390,"height":40,
            "scrollOffset":{"x":300,"y":0},
            "children":[{"id":"wide","kind":"element","x":0,"y":0,"width":760,"height":40,
                "scrollShift":{"x":-300,"y":0},
                "children":[{"id":"inner","kind":"element","x":400,"y":0,"width":100,"height":40,
                    "scrollShift":{"x":-300,"y":0},
                    "children":[{"id":"late","kind":"element","x":400,"y":0,"width":300,
                        "height":40,"scrollShift":{"x":-300,"y":0}}]}]}]
        }))
        .expect("scrolled port");
        let mut ctx = SharedPaintContext::default();
        for id in ["port", "inner"] {
            ctx.styles
                .entry(id.into())
                .or_default()
                .insert("overflowX".into(), Keyword("auto".into()));
        }
        let at = |x: f32| point(px(x), px(20.));
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -300.);
        // The nested port is painted at 100..200; the pointer there finds it.
        assert!(ctx.scroll_horizontal(&root, at(150.), -50.));
        assert_eq!(ctx.scroll_x.borrow()["inner"], 50.);
        assert!(!ctx.scroll_x.borrow().contains_key("port"));
        // Back to the start of the outer port, past the initial offset.
        assert!(ctx.scroll_horizontal(&root, at(20.), 300.));
        assert_eq!(ctx.scroll_x.borrow()["port"], 0.);
        assert_eq!(ctx.scrolled_root(&root).children[0].x, 0.);
        assert!(!ctx.scroll_horizontal(&root, at(20.), 10.));
        // And on to its limit.
        assert!(ctx.scroll_horizontal(&root, at(20.), -1000.));
        assert_eq!(ctx.scroll_x.borrow()["port"], 370.);
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -370.);
    }

    #[test]
    fn pointers_follow_the_painted_box() {
        // Chrome, a 400px scroller at `left: 50%` of 1200px with `translateX(-50%)`: its box
        // is at x 600 in layout and 400 on the screen. `elementFromPoint(450, 270)` is in the
        // scroller, `elementFromPoint(900, 270)` is not.
        let node = |transform: Value, extra: Value| {
            let mut node = serde_json::json!({
                "id": "port", "kind": "element", "x": 600, "y": 200, "width": 400, "height": 100,
                "children": [{"id": "wide", "kind": "element", "x": 600, "y": 200,
                    "width": 900, "height": 100, "children": []}],
                "transform": {"local": transform,
                    "page": [[1,0,0],[0,1,0],[0,0,1]],
                    "pageDepth": dui_layout::transform::IDENTITY}
            });
            for (name, value) in extra.as_object().into_iter().flatten() {
                node["transform"][name] = value.clone();
            }
            serde_json::from_value::<BoxNode>(serde_json::json!({
                "id": "root", "kind": "element", "x": 0, "y": 0, "width": 1200, "height": 500,
                "children": [node]
            }))
            .unwrap()
        };
        let context = || {
            let mut context = SharedPaintContext::default();
            context.styles.insert(
                "port".into(),
                BTreeMap::from([("overflowX".into(), crate::RValue::Keyword("auto".into()))]),
            );
            context
        };
        let at = |x: f32, y: f32| point(px(x), px(y));
        let moved = node(
            serde_json::json!([[1, 0, 0, -200], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        let hit = |tree: &BoxNode, x, y| paint.hit(tree, at(x, y)).map(|node| node.id.clone());
        assert_eq!(hit(&moved, 450., 270.).as_deref(), Some("wide"));
        assert_eq!(hit(&moved, 900., 270.).as_deref(), Some("root"));
        assert!(!paint.scroll_horizontal(&moved, at(900., 270.), -50.));
        assert!(paint.scroll_horizontal(&moved, at(450., 270.), -50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 50.);
        // Under `rotate(180deg)` around the centre the content moves against the gesture,
        // and under `scale(2)` by half of it.
        let turned = node(
            serde_json::json!([[-1, 0, 0, 400], [0, -1, 0, 100], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        assert!(!paint.scroll_horizontal(&turned, at(700., 250.), -50.));
        assert!(paint.scroll_horizontal(&turned, at(700., 250.), 50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 50.);
        let large = node(
            serde_json::json!([[2, 0, 0, -200], [0, 2, 0, -50], [0, 0, 1, 0], [0, 0, 0, 1]]),
            Value::Null,
        );
        let paint = context();
        assert!(paint.scroll_horizontal(&large, at(1150., 250.), -50.));
        assert_eq!(paint.scroll_x.borrow()["port"], 25.);
        // What does not show cannot be hit.
        let away = node(
            serde_json::json!([[-1, 0, 0, 400], [0, 1, 0, 0], [0, 0, -1, 0], [0, 0, 0, 1]]),
            serde_json::json!({"backFaceHidden": true}),
        );
        assert_eq!(
            context()
                .hit(&away, at(700., 250.))
                .map(|node| node.id.clone())
                .as_deref(),
            Some("root")
        );
    }

    #[test]
    fn nested_horizontal_scroll_chains_at_edges_and_tracks_zoom_and_inspection() {
        let mut root: BoxNode = serde_json::from_value(json!({
            "id":"outer","kind":"element","x":0,"y":0,"width":100,"height":40,
            "children":[{"id":"inner","kind":"element","x":0,"y":0,"width":150,"height":40,
                "children":[{"id":"late","kind":"element","x":150,"y":0,"width":100,"height":40}]}]
        }))
        .expect("nested ports");
        let mut ctx = SharedPaintContext::default();
        for id in ["outer", "inner"] {
            ctx.styles
                .entry(id.into())
                .or_default()
                .insert("overflowX".into(), Keyword("auto".into()));
        }
        let other = ctx.clone();
        let card = Bounds {
            origin: point(px(20.), px(10.)),
            size: size(px(200.), px(80.)),
        };
        let at = point(px(170.), px(30.));
        assert!(!ctx.scroll_card(&root, card, 2., point(px(0.), px(0.)), px(-200.)));
        assert!(ctx.scroll_card(&root, card, 2., at, px(-200.)));
        let projected = ctx.scrolled_root(&root);
        assert_eq!(projected.children[0].x, 0.);
        assert_eq!(projected.children[0].children[0].x, 50.);
        assert_eq!(
            ctx.hit(&projected, point(px(75.), px(10.)))
                .expect("visible")
                .id,
            "late"
        );
        assert!(ctx.hit(&projected, point(px(120.), px(10.))).is_none());
        assert_eq!(other.scrolled_root(&root).children[0].children[0].x, 150.);
        assert!(ctx.scroll_card(&root, card, 2., at, px(-100.)));
        assert_eq!(ctx.scrolled_root(&root).children[0].x, -50.);
        assert!(!ctx.scroll_card(&root, card, 2., at, px(-100.)));
        root.width = 300.;
        root.children[0].width = 300.;
        assert_eq!(ctx.scrolled_root(&root).children[0].children[0].x, 150.);
    }

    #[test]
    fn paint_cache_preserves_inspection_and_control_content_without_copying_ancestors() {
        let location = json!({"file":"app.tsx","line":7,"column":3});
        let leaf = json!({"kind":"text","id":"leaf","location":location});
        let select = json!({"kind":"element","id":"control","tag":"select","children":[leaf]});
        let svg = json!({"kind":"element","id":"icon","tag":"svg","children":[]});
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","tag":"div",
            "location":location,"children":[select,svg]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            context.nodes["parent"],
            json!({"tag":"div","location":location})
        );
        assert_eq!(context.nodes["leaf"]["location"], location);
        assert_eq!(context.nodes["control"], select);
        assert_eq!(context.nodes["icon"], svg);
    }

    #[test]
    fn a_top_layer_box_and_its_content_drop_the_opacity_of_their_ancestors() {
        // Chrome 159: a shown popover inside an `opacity: .5` or `opacity: 0` wrapper is drawn
        // opaque; its red child reads (255, 0, 0).
        let faded = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
        let top = json!([{"property":"topLayer","value":{"kind":"keyword","value":"auto"}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"wrapper","style":faded,
        "children":[{"kind":"element","id":"pop","style":top,"children":[
            {"kind":"element","id":"child","children":[]},
            {"kind":"text","id":"leaf"}
        ]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(context.opacities["wrapper"], 0.5);
        for id in ["pop", "child", "leaf"] {
            assert_eq!(context.opacities[id], 1., "{id}");
        }
    }

    #[test]
    fn nested_opacity_follows_inline_owners_without_double_applying_text_styles() {
        let style = json!([{"property":"opacity","value":{"kind":"number","value":0.5}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"parent","style":style,
            "children":[{"kind":"element","id":"span","style":style,"children":[{"kind":"text","id":"leaf"}]}]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(context.opacities["parent"], 0.5);
        assert_eq!(context.opacities["span"], 0.25);
        assert_eq!(context.opacities["leaf"], 0.25);
    }

    #[test]
    fn inline_text_clips_and_filters_reach_the_text_their_block_paints() {
        let clip = json!([
            {"property":"backgroundClip","value":{"kind":"keyword","value":"text"}}
        ]);
        let grey = json!([{"property":"filter","value":{"kind":"filters",
            "operations":[{"kind":"grayscale","amount":1}]}}]);
        let model = json!({"components":[{"root":{"kind":"element","id":"h1","tag":"h1",
        "children":[
            {"kind":"text","id":"build","value":"Build "},
            {"kind":"element","id":"span","tag":"span","style":clip,"children":[
                {"kind":"element","id":"inner","tag":"b","style":grey,"children":[
                    {"kind":"text","id":"fast","value":"fast"}
                ]}
            ]}
        ]}}]});
        let context = shared_paint_context(&model, &RenderEnv::default()).expect("context");
        assert_eq!(
            context.inline_effects.get("fast"),
            Some(&vec!["span".to_owned(), "inner".to_owned()])
        );
        assert!(!context.inline_effects.contains_key("build"));
        assert!(context.effect_chain.is_empty());
    }
}

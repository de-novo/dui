//! A browser can measure its UI face even when it cannot give GPUI the font file.
//! Use the host advance only for glyph runs selected by the unquoted generic.
//! Keep the substituted outlines visible in the report.
//!
//! The UI font of macOS has another spacing at each size. A zoomed card shows the text of the
//! page smaller or larger, not a text of another size, so its glyphs stand where the font puts
//! them at the size of the page.

use super::{text_font, text_runs::select_runs, web_line};
use dui_layout::{
    TextFont, TextStyle,
    font_matching::{WEB_FALLBACK, web_families},
};
use gpui::{GlyphId, Hsla, LineLayout, ShapedGlyphs, ShapedLine, TextRun, WindowTextSystem};
use std::{ops::Range, sync::Arc};

mod advances;
mod evidence;
#[cfg(target_family = "wasm")]
mod host;
pub(super) use evidence::evidence;
#[cfg(all(test, not(target_family = "wasm")))]
mod tests;

/// What the UI font of the system draws of a text.
#[derive(Default)]
pub(super) struct Selected {
    /// Byte ranges that took the system-ui slot, without any page or installed face override.
    pub(super) keyword: Vec<Range<usize>>,
    /// The installed UI font of macOS draws a part, on its own or from its file.
    pub(super) installed: bool,
}

impl Selected {
    /// Whether the advances of the text do not grow evenly with its size.
    fn spaced_by_size(&self) -> bool {
        self.installed || !self.keyword.is_empty()
    }
}

/// The first entry mapping to the packaged family owns that slot. An earlier
/// named Roboto or another generic can map to the same name.
pub(super) fn uses_keyword(stack: &str) -> bool {
    stack
        .split(',')
        .find(|raw| {
            web_families([*raw])
                .next()
                .is_some_and(|f| f.name().eq_ignore_ascii_case(WEB_FALLBACK))
        })
        .is_some_and(|raw| raw.trim().eq_ignore_ascii_case("system-ui"))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Substitution {
    #[default]
    None,
    HostAdvance,
    PackagedAdvance,
}

impl Substitution {
    pub(super) fn report(self, report: &mut crate::RenderReport) {
        let reason = match self {
            Self::None => return,
            Self::HostAdvance => {
                "the viewer uses the browser's system-ui advance but draws Roboto glyphs and uses their vertical metrics"
            }
            Self::PackagedAdvance => {
                "the viewer draws Roboto for system-ui and lacks equivalent metrics for at least one text run"
            }
        };
        let issue = crate::issue("fontFamily", "system-ui", reason, true);
        if !report.unrenderable.contains(&issue) {
            report.push(issue);
        }
    }
}

/// Select before shaping and check the font of the resulting glyphs afterwards.
/// Even an available face can yield part of a line to a platform fallback.
///
/// `zoom` is the painted size of a pixel of the layout, by which `style` is already scaled.
pub(super) fn shape(
    system: &WindowTextSystem,
    text: &str,
    (style, zoom): (&TextStyle, f32),
    web: bool,
    ink: Option<Hsla>,
) -> (Vec<TextRun>, ShapedLine, Substitution) {
    let (mut runs, mut selected) = select_runs(system, text, style, web);
    let unzoomed = (zoom != 1.0 && zoom.is_finite() && zoom > 0.0 && selected.spaced_by_size())
        .then(|| {
            let mut style = style.clone();
            style.font.size /= f64::from(zoom);
            style
        });
    let style = unzoomed.as_ref().unwrap_or(style);
    if unzoomed.is_some() {
        (runs, selected) = select_runs(system, text, style, web);
    }
    if let Some(color) = ink {
        for run in &mut runs {
            run.color = color;
        }
    }
    let size = text_font::glyph_size(style, web);
    let mut line = web_line::shape(system, text, size, &runs);
    let mut evidence = Substitution::None;
    if !selected.keyword.is_empty()
        && let Some(run) = runs.iter().find(|run| run.font.family == WEB_FALLBACK)
    {
        let id = system.resolve_font(&run.font);
        evidence = apply(&mut line, &selected.keyword, id, &style.font, |part| {
            advance(part, &style.font, size)
        });
    }
    if unzoomed.is_some() {
        **line = Arc::new(zoomed(&line, zoom));
    }
    (runs, line, evidence)
}

/// A line painted `zoom` times as large, with every glyph at its own place.
fn zoomed(line: &LineLayout, zoom: f32) -> LineLayout {
    let mut runs = line.runs.clone();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position = glyph.position.map(|at| at * zoom);
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    LineLayout {
        font_size: line.font_size * zoom,
        width: line.width * zoom,
        ascent: line.ascent * zoom,
        descent: line.descent * zoom,
        runs,
        len: line.len,
    }
}

fn apply(
    line: &mut ShapedLine,
    selected: &[Range<usize>],
    id: gpui::FontId,
    font: &TextFont,
    measure: impl FnMut(&str) -> Option<f32>,
) -> Substitution {
    let seen = line.runs.iter().any(|run| {
        run.font_id == id
            && run.glyphs.iter().any(|glyph| {
                let part = selected.partition_point(|range| range.end <= glyph.index);
                selected
                    .get(part)
                    .is_some_and(|range| range.contains(&glyph.index))
                    && glyph.id != GlyphId(0)
                    && !glyph.is_emoji
            })
    });
    if !seen {
        return Substitution::None;
    }
    if plain(font)
        && let Some(layout) = advances::measured(line, selected, id, measure)
    {
        **line = Arc::new(layout);
        Substitution::HostAdvance
    } else {
        Substitution::PackagedAdvance
    }
}

/// Whether two sizes are the same but for the noise of scaling one to a card and back.
fn same_size(one: f64, other: f64) -> bool {
    (one - other).abs() <= 1e-9 * other.abs()
}

fn plain(font: &TextFont) -> bool {
    use dui_core::source_model::FontVariationAxisOrigin as Origin;

    // The Web cascade records the normal matching axes even when the author
    // has set no variations. The CSS font shorthand implies the same choices.
    let implied = font
        .variation_axes
        .iter()
        .all(|axis| match (axis.origin, axis.tag.as_str()) {
            (Origin::OpticalSizing, "opsz") => same_size(axis.value, font.size),
            (Origin::FontMatching, "wdth") => axis.value == 100.0,
            (Origin::FontMatching, "wght") => axis.value == font.weight,
            (Origin::FontMatching, "ital") => axis.value == if font.italic { 1.0 } else { 0.0 },
            (Origin::OpticalSizing | Origin::FontMatching | Origin::Explicit, _) => false,
        });
    font.size.is_finite()
        && font.size > 0.0
        && (1.0..=1000.0).contains(&font.weight)
        && font.glyphs.is_none()
        && font.features.is_empty()
        && implied
        && font.variant_numeric.is_none()
        && font.synthesis.is_allowed()
}

#[cfg(target_family = "wasm")]
use host::advance;

#[cfg(all(test, not(target_family = "wasm")))]
use tests::advance;

#[cfg(all(not(test), not(target_family = "wasm")))]
fn advance(_: &str, _: &TextFont, _: f32) -> Option<f32> {
    None
}

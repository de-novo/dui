//! Splits text into runs of one font and places their glyphs.

use super::{
    font_families::{
        cascading_gpui_font, family_is_available, font_supports_char, platform_sans,
        shared_text_families,
    },
    text_font,
};
use crate::hsla;
use dui_layout::TextStyle;
use gpui::{Font, FontFeatures, GlyphId, LineLayout, ShapedLine, TextRun, WindowTextSystem, px};
use std::{cell::Cell, rc::Rc, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

/// The font that draws one character: an installed family, or a prepared page face with the
/// `font-feature-settings` of its rule.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    family: String,
    page_features: Option<Vec<(String, u32)>>,
    /// This choice came from the system-ui keyword, before family names were mapped.
    system_ui: bool,
}

/// Whether `family` is drawn from face files: a page family, or, outside of a web page, an
/// installed one the text system does not find. A browser does not find those either.
fn from_file(text_system: &WindowTextSystem, family: &str, web: bool) -> bool {
    crate::page_fonts::is_alias(family)
        || (!web
            && !family_is_available(text_system, family)
            && crate::page_fonts::is_hidden(family))
}

/// The font of `family` that draws `character`, if it has a glyph for it.
fn drawn_by(
    text_system: &WindowTextSystem,
    family: &str,
    request: Option<&crate::page_fonts::Request>, // of a family drawn from a face file
    font: &dui_layout::TextFont,
    character: char,
) -> Option<Drawn> {
    use crate::page_fonts::Choice;
    let installed = |name: &str| {
        font_supports_char(text_system, name, font.weight, font.italic, character).then(|| Drawn {
            family: name.to_owned(),
            page_features: None,
            system_ui: false,
        })
    };
    match request {
        Some(request) => match crate::page_fonts::choose(text_system, family, request, character) {
            Choice::Face { family, features } => Some(Drawn {
                family,
                page_features: Some(features),
                system_ui: false,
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
    selected: &mut super::system_ui::Selected,
) -> Vec<TextRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let families = shared_text_families(&font.family, web);
    let system_ui =
        web && crate::installed_fonts::web_fonts() && super::system_ui::uses_keyword(&font.family);
    let is_file = |family: &String| from_file(text_system, family, web);
    let request = families
        .iter()
        .any(is_file)
        .then(|| crate::page_fonts::Request::of(font));
    let system_request = crate::page_fonts::Request::of_system_font(font, web);
    let request_of = |family: &String| match &system_request {
        Some(request) if family == platform_sans() => Some(request),
        Some(_) | None => request.as_ref().filter(|_| is_file(family)),
    };
    let available_families: Vec<String> = families
        .iter()
        .filter(|candidate| is_file(candidate) || family_is_available(text_system, candidate))
        .cloned()
        .collect();
    let installed: Vec<String> = available_families
        .iter()
        .filter(|family| !is_file(family))
        .cloned()
        .collect();
    let default = Drawn {
        family: installed
            .first()
            .cloned()
            .unwrap_or_else(|| platform_sans().to_owned()),
        page_features: None,
        system_ui: false,
    };
    let mut pieces: Vec<(Drawn, String)> = Vec::new();
    let mut current: Option<Drawn> = None;
    let mut current_text = String::new();
    for character in text.chars() {
        let drawn = if crate::page_fonts::joins_neighboring_glyphs(character) && current.is_some() {
            current.clone()
        } else {
            available_families.iter().find_map(|family| {
                let mut chosen =
                    drawn_by(text_system, family, request_of(family), font, character)?;
                // Only macOS has a font of this name.
                selected.installed |=
                    cfg!(target_os = "macos") && family == crate::page_fonts::SYSTEM_FONT;
                chosen.system_ui =
                    system_ui && family == platform_sans() && chosen.page_features.is_none();
                Some(chosen)
            })
        };
        if drawn != current && !current_text.is_empty() {
            pieces.push((
                current.clone().unwrap_or_else(|| default.clone()),
                std::mem::take(&mut current_text),
            ));
        }
        current = drawn;
        current_text.push(character);
    }
    if !current_text.is_empty() {
        pieces.push((current.unwrap_or_else(|| default.clone()), current_text));
    }
    let variant_numeric = font.variant_numeric.as_deref();
    let mut offset = 0;
    pieces
        .into_iter()
        .map(|(drawn, piece)| {
            if drawn.system_ui {
                selected.keyword.push(offset..offset + piece.len());
            }
            offset += piece.len();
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

pub(super) fn styled_runs(
    system: &WindowTextSystem,
    text: &str,
    style: &TextStyle,
    web: bool,
) -> Vec<TextRun> {
    select_runs(system, text, style, web).0
}

pub(super) fn select_runs(
    system: &WindowTextSystem,
    text: &str,
    style: &TextStyle,
    web: bool,
) -> (Vec<TextRun>, super::system_ui::Selected) {
    let font = &style.font;
    let mut selected = super::system_ui::Selected::default();
    let mut runs = fallback_text_runs(system, text, font, web, &mut selected);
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
    (runs, selected)
}

/// Walk emitted clusters in visual order, including across font runs. A ligature
/// may consume several graphemes, while a base and its marks share one origin.
struct Tracking<'a> {
    starts: Vec<(usize, &'a str)>,
    previous: Option<usize>,
    shape: dui_layout::GlyphShape,
    spacing: f64,
    word_spacing: f64,
    shift: f64,
    next: f64,
}

impl<'a> Tracking<'a> {
    fn new(text: &'a str, spacing: f64, word_spacing: f64, shape: dui_layout::GlyphShape) -> Self {
        Self {
            starts: text.grapheme_indices(true).collect(),
            previous: None,
            shape,
            spacing,
            word_spacing,
            shift: 0.0,
            next: 0.0,
        }
    }

    /// Keep the offset of each mark from the first glyph of its cluster.
    fn place(&mut self, glyph: &gpui::ShapedGlyph) -> f64 {
        let at = f64::from(f32::from(glyph.position.x)) * self.shape.scale_x;
        let cluster = self.starts.partition_point(|&(i, _)| i <= glyph.index);
        if self.previous != Some(cluster) {
            let part = cluster
                .checked_sub(1)
                .and_then(|i| self.starts.get(i))
                .map_or("", |&(_, s)| s);
            self.previous = Some(cluster);
            self.shift = self.next;
            if let Some(advance) = self.shape.fixed_advance {
                self.shift -= at;
                // TextKit gives a zero-width break no slot. The shaper may
                // emit a placeholder when the break ends a measured piece.
                if part == "\u{200b}" {
                    return self.next;
                }
                self.next += advance;
            }
            self.next += self.spacing + dui_layout::word_spacing_advance(part, self.word_spacing);
        }
        at + self.shift
    }
}

pub(super) fn tracked_width(
    layout: &LineLayout,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<dui_layout::GlyphShape>,
) -> f64 {
    if let Some(fixed) = shape.filter(|shape| shape.fixed_advance.is_some()) {
        let mut tracking = Tracking::new(text, spacing, word_spacing, fixed);
        for glyph in layout.runs.iter().flat_map(|run| &run.glyphs) {
            tracking.place(glyph);
        }
        return tracking.next.max(0.0);
    }
    dui_layout::shaped_text::tracked_width(
        f64::from(f32::from(layout.width)),
        text,
        spacing,
        word_spacing,
        shape,
    )
}

/// Apply the same positions to ordinary text and the source image of a group.
pub(super) fn apply_tracking(line: &mut ShapedLine, text: &str, font: &dui_layout::TextFont) {
    let (spacing, word_spacing, shape) = (font.letter_spacing, font.word_spacing, font.glyphs);
    if spacing != 0.0 || word_spacing != 0.0 || shape.is_some() {
        **line = Arc::new(tracked_layout(line, text, spacing, word_spacing, shape));
    }
}

pub(super) fn scale_fixed_advance(font: &mut dui_layout::TextFont, scale: f64) {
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
    let mut tracking = Tracking::new(text, spacing, word_spacing, shape);
    let mut runs = layout.runs.clone();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position.x = px(tracking.place(glyph) as f32);
        }
        run.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
    }
    gpui::LineLayout {
        width: px(match shape.fixed_advance {
            Some(_) => tracking.next.max(0.0),
            None => tracked_width(layout, text, spacing, word_spacing, Some(shape)),
        } as f32),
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
    pub(super) fn count_line(&self, line: &gpui::LineLayout) {
        for run in &line.runs {
            for glyph in &run.glyphs {
                self.total.set(self.total.get() + 1);
                if glyph.id == GlyphId(0) {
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

pub(super) use dui_layout::shaped_text::line_glyphs;

#[cfg(test)]
mod tests {
    use super::tracked_layout;
    use gpui::{point, px};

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

    #[test]
    fn fixed_advances_follow_emitted_clusters_in_paint_order() {
        let shape = Some(dui_layout::GlyphShape {
            fixed_advance: Some(32.0),
            ..Default::default()
        });
        let check = |text: &str, runs: Vec<gpui::ShapedRun>, expected: &[f32], width: f64| {
            let layout = gpui::LineLayout {
                width: px(55.),
                runs,
                ..Default::default()
            };
            let tracked = tracked_layout(&layout, text, 0., 0., shape);
            let positions: Vec<_> = tracked
                .runs
                .iter()
                .flat_map(|run| &run.glyphs)
                .map(|g| f32::from(g.position.x))
                .collect();
            assert_eq!(positions, expected, "{text}");
            assert_eq!(super::tracked_width(&layout, text, 0., 0., shape), width);
            assert_eq!(tracked.width, px(width as f32));
        };
        check("fififi", vec![glyph_run(&[0, 2, 4])], &[0., 32., 64.], 96.);
        check("海\u{200b}辺", vec![glyph_run(&[0, 6])], &[0., 32.], 64.);
        check(
            "海\u{200b}辺",
            vec![glyph_run(&[0, 3, 6])],
            &[0., 32., 32.],
            64.,
        );
        check(
            "אבגד",
            vec![glyph_run(&[6, 4, 2, 0])],
            &[0., 32., 64., 96.],
            128.,
        );
        let mut mark = glyph_run(&[1]);
        let mut glyphs = mark.glyphs.into_vec();
        glyphs[0].position.x = px(4.);
        mark.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
        check(
            "q\u{301}xt",
            vec![glyph_run(&[0]), mark, glyph_run(&[3, 4])],
            &[0., 4., 32., 64.],
            96.,
        );
        check("\u{200b}", vec![], &[], 0.);
    }
}

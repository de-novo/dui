//! The web viewer starts with these faces, regardless of what is installed on the host.
//! Shape using the same HarfRust as GPUI's cosmic-text backend. A bundled measurement
//! describes the fallback picture only; it never proves that a page font loaded.

use super::{MAX_RUN_BYTES, MAX_SHAPES};
use damascene_fonts_roboto::{ROBOTO_BOLD, ROBOTO_ITALIC, ROBOTO_MEDIUM, ROBOTO_REGULAR};
use dui_layout::font_matching::{WEB_FALLBACK, WEB_MONO, packaged_family};
use dui_layout::{FontMetrics, TextFont, TextMeasure, TextStyle, shaped_text};
use harfrust::{Feature, FontRef, ShapePlan, ShaperData, UnicodeBuffer};
use std::{collections::HashMap, sync::LazyLock};
use ttf_parser::Face;

struct Font {
    face: Face<'static>,
    font: FontRef<'static>,
    data: ShaperData,
}

impl Font {
    fn new(bytes: &'static [u8]) -> Self {
        let font = FontRef::new(bytes).expect("bundled font");
        Self {
            face: Face::parse(bytes, 0).expect("bundled face"),
            data: ShaperData::new(&font),
            font,
        }
    }

    fn scale(&self, units: i16, size: f64) -> f64 {
        f64::from(f32::from(units) / f32::from(self.face.units_per_em()) * size as f32)
    }

    fn advance(&self, ch: char, size: f64) -> Option<f64> {
        let units = self.face.glyph_hor_advance(self.face.glyph_index(ch)?)?;
        Some(f64::from(
            f32::from(units) / f32::from(self.face.units_per_em()) * size as f32,
        ))
    }

    fn metrics(&self, style: &TextStyle) -> (f64, f64) {
        let size = style.font.size.max(0.);
        let metrics = (
            self.scale(self.face.ascender(), size),
            self.scale(self.face.descender(), size).abs(),
        );
        style
            .font
            .glyphs
            .unwrap_or_default()
            .font_extent(metrics, size)
    }

    fn line(&self, style: &TextStyle) -> (f64, f64) {
        let (over, under) = self.metrics(style);
        let shape = style.font.glyphs.unwrap_or_default();
        let gap = if shape.without_line_gap {
            0.
        } else {
            self.scale(self.face.line_gap(), style.font.size).max(0.)
        };
        let above = if shape.line_gap_below {
            0.
        } else {
            (gap.round() / 2.).floor()
        };
        let below = if shape.line_gap_below {
            gap
        } else {
            gap.round() - above
        };
        (
            shape.metrics.apply(over) + above,
            shape.metrics.apply(under) + below,
        )
    }
}

static FONTS: LazyLock<[Font; 4]> =
    LazyLock::new(|| [ROBOTO_REGULAR, ROBOTO_MEDIUM, ROBOTO_BOLD, ROBOTO_ITALIC].map(Font::new));
static FALLBACK: LazyLock<Font> = LazyLock::new(|| {
    Font::new(include_bytes!(
        "../../../../adapters/render-gpui/fonts/DroidSansFallback.ttf"
    ))
});

// This face has a constant hmtx advance, no HVAR deltas or MVAR and no
// pair adjustments. Weight and synthetic slant only change the outlines.
static MONO: LazyLock<Font> = LazyLock::new(|| {
    Font::new(include_bytes!(
        "../../../../adapters/render-gpui/fonts/RobotoMono.ttf"
    ))
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum FaceId {
    Sans(usize),
    Mono,
    Fallback,
}

impl FaceId {
    fn font(self) -> &'static Font {
        match self {
            Self::Sans(index) => &FONTS[index],
            Self::Mono => &MONO,
            Self::Fallback => &FALLBACK,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Sans(_) => WEB_FALLBACK,
            Self::Mono => WEB_MONO,
            Self::Fallback => "Droid Sans Fallback",
        }
    }

    fn for_char(self, font: &TextFont, ch: char) -> Self {
        if self.font().face.glyph_index(ch).is_some() {
            return self;
        }
        let sans = if self == Self::Mono {
            Self::Sans(sans_face(font))
        } else {
            self
        };
        if sans.font().face.glyph_index(ch).is_none() && FALLBACK.face.glyph_index(ch).is_some() {
            Self::Fallback
        } else {
            sans
        }
    }
}

fn primary(font: &TextFont) -> FaceId {
    if packaged_family(&font.family) == WEB_MONO {
        FaceId::Mono
    } else {
        FaceId::Sans(sans_face(font))
    }
}

/// Use CSS weight order even for a request exactly between two installed weights.
fn sans_face(font: &TextFont) -> usize {
    static FACES: LazyLock<[(u16, bool); 4]> = LazyLock::new(|| {
        FONTS
            .each_ref()
            .map(|f| (f.face.weight().to_number(), f.face.is_italic()))
    });
    dui_layout::font_matching::static_face(&*FACES, font.weight, font.italic)
        .expect("bundled faces")
}

// The packaged faces contain no color emoji. Leave a real glyph alone,
// including a page font (which is resolved before this fallback).
fn missing_emoji<'a>(
    text: &'a str,
    font: &'a TextFont,
) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
    let face = primary(font);
    shaped_text::emoji_clusters(text).filter(move |range| {
        text[range.clone()].chars().any(|ch| {
            face.for_char(font, ch)
                .font()
                .face
                .glyph_index(ch)
                .is_none()
        })
    })
}

pub(super) fn face_name(text: &str, font: &TextFont) -> &'static str {
    let main = primary(font);
    if text.is_ascii() {
        return main.name();
    }
    if missing_emoji(text, font).next().is_some() {
        return "a missing emoji placeholder";
    }
    let mut chars = text.chars().map(|ch| main.for_char(font, ch));
    let first = chars.next().unwrap_or(main);
    if chars.any(|face| first != face) {
        "multiple bundled faces"
    } else {
        first.name()
    }
}

pub(super) fn first(style: &TextStyle) -> (f64, f64) {
    primary(&style.font).font().metrics(style)
}

pub(super) fn field_widths(style: &TextStyle) -> Option<(f64, f64)> {
    let font = primary(&style.font).font();
    let advance = font.advance('x', style.font.size).filter(|x| *x > 0.)?;
    Some(shaped_text::field_character_widths(
        advance,
        font.metrics(style).0,
    ))
}

pub(super) fn metrics(style: &TextStyle) -> FontMetrics {
    let font = primary(&style.font).font();
    let size = style.font.size.max(0.);
    let (over, under) = font.line(style);
    FontMetrics {
        normal_line_height: Some(over + under),
        zero_advance: font.advance('0', size),
        x_height: font.face.x_height().map(|x| font.scale(x, size)),
        cap_height: font.face.capital_height().map(|cap| font.scale(cap, size)),
        water_advance: Some(font.advance('水', size).unwrap_or(size)),
        water_height: Some(size),
        ..Default::default()
    }
}

type Lines = HashMap<String, (f64, f64, f64)>;
#[derive(Default)]
pub(super) struct Bundled {
    // Cache by full style so spacing, features and numeric variants cannot leak.
    styles: Vec<(TextFont, Lines)>,
    count: usize,
    buffer: UnicodeBuffer,
    plans: Vec<(FaceId, harfrust::Script, harfrust::Direction, ShapePlan)>,
}

impl Bundled {
    fn advance(&mut self, index: FaceId, text: &str, size: f32, features: &[Feature]) -> f32 {
        let face = index.font();
        let shaper = face.data.shaper(&face.font).build();
        let mut buffer = std::mem::take(&mut self.buffer);
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let (script, dir) = (buffer.script(), buffer.direction());
        let glyphs = if features.is_empty() {
            let found = self
                .plans
                .iter()
                .position(|(i, s, d, _)| (*i, *s, *d) == (index, script, dir));
            let at = found.unwrap_or_else(|| {
                if self.plans.len() == 16 {
                    self.plans.remove(0);
                }
                self.plans.push((
                    index,
                    script,
                    dir,
                    ShapePlan::new(&shaper, dir, Some(script), None, features),
                ));
                self.plans.len() - 1
            });
            shaper.shape_with_plan(&self.plans[at].3, buffer, features)
        } else {
            shaper.shape(buffer, features)
        };
        let width = glyphs
            .glyph_positions()
            .iter()
            .map(|pos| pos.x_advance as f32 / shaper.units_per_em() as f32 * size)
            .sum();
        self.buffer = glyphs.clear();
        width
    }

    pub(super) fn shape(&mut self, text: &str, style: &TextStyle) -> (f64, f64, f64) {
        if text.is_empty() {
            return (0., 0., 0.);
        }
        let glyphs = shaped_text::line_glyphs(text);
        if glyphs.is_empty() {
            let (_, over, under) = self.shape(" ", style);
            return (0., over, under);
        }
        let text = glyphs.as_ref();
        let font = &style.font;
        let known = self.styles.iter().position(|(f, _)| f == font);
        if let Some(at) = known
            && let Some(line) = self.styles[at].1.get(text)
        {
            return *line;
        }
        let index = primary(font);
        let main = index.font();
        let (mut over, mut under) = main.line(style);
        let size = shaped_text::glyph_size(style, true);
        let mut features: Vec<_> = font
            .features
            .iter()
            .filter_map(|setting| {
                let bytes = setting.tag.as_bytes().try_into().ok()?;
                Some(Feature::new(harfrust::Tag::new(bytes), setting.value, ..))
            })
            .collect();
        if font.variant_numeric.as_deref() == Some("tabular-nums")
            && !font.features.iter().any(|f| f.tag == "tnum")
        {
            features.push(Feature::new(harfrust::Tag::new(b"tnum"), 1, ..));
        }
        let mut width = 0.;
        let (mut start, mut current) = (0, index);
        if !text.is_ascii() {
            let mut emoji = missing_emoji(text, font).peekable();
            for (i, ch) in text.char_indices() {
                if i < start {
                    continue;
                }
                if let Some(range) = emoji.next_if(|r| r.start == i) {
                    if i > start {
                        width += self.advance(current, &text[start..i], size, &features);
                    }
                    width += shaped_text::emoji_em(size.into()).round() as f32;
                    start = range.end;
                    current = index;
                    continue;
                }
                let next = index.for_char(font, ch);
                if next != index {
                    let (a, b) = next.font().line(style);
                    over = over.max(a);
                    under = under.max(b);
                }
                if next != current {
                    if i > start {
                        width += self.advance(current, &text[start..i], size, &features);
                    }
                    start = i;
                    current = next;
                }
            }
        }
        if start < text.len() {
            width += self.advance(current, &text[start..], size, &features);
        }
        let width = shaped_text::tracked_width(
            width.into(),
            text,
            font.letter_spacing,
            font.word_spacing,
            font.glyphs,
        );
        let line = (width, over, under);
        if self.count < MAX_SHAPES
            && text.len() <= MAX_RUN_BYTES
            && (known.is_some() || self.styles.len() < 64)
        {
            let at = known.unwrap_or_else(|| {
                self.styles.push((font.clone(), HashMap::new()));
                self.styles.len() - 1
            });
            self.styles[at].1.insert(text.to_owned(), line);
            self.count += 1;
        }
        line
    }
    pub(super) fn extent(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let (_, over, under) = self.shape(text, style);
        (over + under > 0.).then_some((over, under))
    }

    pub(super) fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        limit: Option<f64>,
    ) -> TextMeasure {
        shaped_text::measure(text, style, limit, |line| self.shape(line, style))
    }
}

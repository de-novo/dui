//! The web viewer starts with these faces, regardless of what is installed on the host.
//! Shape using the same HarfRust as GPUI's cosmic-text backend. A bundled measurement
//! describes the fallback picture only; it never proves that a page font loaded.

use super::{MAX_RUN_BYTES, MAX_SHAPES};
use damascene_fonts_roboto::{ROBOTO_BOLD, ROBOTO_ITALIC, ROBOTO_MEDIUM, ROBOTO_REGULAR};
use dui_layout::{FontMetrics, TextFont, TextMeasure, TextStyle, shaped_text};
use harfrust::{Feature, FontRef, ShapePlan, ShaperData, UnicodeBuffer};
use rustybuzz::ttf_parser::Face;
use std::{collections::HashMap, sync::LazyLock};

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

/// Use CSS weight order even for a request exactly between two installed weights.
fn primary(font: &TextFont) -> usize {
    static FACES: LazyLock<[(u16, bool); 4]> = LazyLock::new(|| {
        FONTS
            .each_ref()
            .map(|f| (f.face.weight().to_number(), f.face.is_italic()))
    });
    dui_layout::font_matching::static_face(&*FACES, font.weight, font.italic)
        .expect("bundled faces")
}

fn uses_fallback(main: &Font, ch: char) -> bool {
    main.face.glyph_index(ch).is_none() && FALLBACK.face.glyph_index(ch).is_some()
}

pub(super) fn face_name(text: &str, font: &TextFont) -> &'static str {
    use dui_layout::font_matching::WEB_FALLBACK;
    if text.is_ascii() {
        return WEB_FALLBACK;
    }
    let main = &FONTS[primary(font)];
    let mut chars = text.chars().map(|ch| uses_fallback(main, ch));
    let first = chars.next().unwrap_or(false);
    if chars.any(|fallback| first != fallback) {
        "Roboto and Droid Sans Fallback"
    } else if first {
        "Droid Sans Fallback"
    } else {
        WEB_FALLBACK
    }
}

pub(super) fn first(style: &TextStyle) -> (f64, f64) {
    FONTS[primary(&style.font)].metrics(style)
}

pub(super) fn metrics(style: &TextStyle) -> FontMetrics {
    let font = &FONTS[primary(&style.font)];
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
    plans: Vec<(usize, harfrust::Script, harfrust::Direction, ShapePlan)>,
}

impl Bundled {
    fn advance(&mut self, index: usize, text: &str, size: f32, features: &[Feature]) -> f32 {
        let face = FONTS
            .get(index)
            .unwrap_or_else(|| LazyLock::force(&FALLBACK));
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
        let main = &FONTS[index];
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
            for (i, ch) in text.char_indices() {
                let next = if uses_fallback(main, ch) {
                    let (a, b) = FALLBACK.line(style);
                    over = over.max(a);
                    under = under.max(b);
                    FONTS.len()
                } else {
                    index
                };
                if next != current {
                    if i > start {
                        width += self.advance(current, &text[start..i], size, &features);
                    }
                    start = i;
                    current = next;
                }
            }
        }
        width += self.advance(current, &text[start..], size, &features);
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

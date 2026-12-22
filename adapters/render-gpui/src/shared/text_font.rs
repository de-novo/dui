//! Which installed face draws text and how much room a line of it needs, as Chrome on macOS
//! decides both. GPUI picks faces with its own rules and gives raw metrics.

use super::{Values, exact_gpui_font, styled_runs};
use dui_layout::TextStyle;
use gpui::{Font, FontId, WindowTextSystem, px};
use std::{cell::RefCell, collections::BTreeMap};

/// The family of web text whose list names no installed family, and of web text without a
/// list: the browser's standard font.
pub(super) const STANDARD_FAMILY: &str = super::PLATFORM_SERIF_FAMILY;

/// Whether a model comes from web sources. Text without an installed family gets the
/// browser's standard font there, and the platform's own font in a native app.
pub(super) fn is_web(model: &serde_json::Value) -> bool {
    let native = |file: &serde_json::Value| {
        matches!(
            file.get("language").and_then(serde_json::Value::as_str),
            Some("swift" | "kotlin" | "dart")
        )
    };
    model
        .get("files")
        .and_then(serde_json::Value::as_array)
        .is_none_or(|files| !files.iter().any(native))
}

thread_local! {
    static AVAILABLE: RefCell<BTreeMap<String, bool>> = const { RefCell::new(BTreeMap::new()) };
    static WEIGHTS: RefCell<BTreeMap<(String, u32, bool), f32>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Whether a family that is not in the platform's font list still resolves to a font of its
/// own. macOS leaves Times, Courier and the UI font out of the list. GPUI resolves a missing
/// family to its fallback, so such a family gives another font than one that cannot exist.
pub(super) fn resolves(system: &WindowTextSystem, family: &str) -> bool {
    if cfg!(target_family = "wasm") {
        return false;
    }
    if let Some(known) = AVAILABLE.with(|known| known.borrow().get(family).copied()) {
        return known;
    }
    let font = |name: &str| exact_gpui_font(name, 400.0, false);
    let resolves = match crate::text_shadow::installed_fonts() {
        Some(fonts) => fonts.font_id(&font(family)).is_ok(),
        None => {
            system.resolve_font(&font(family)) != system.resolve_font(&font("dui missing family"))
        }
    };
    AVAILABLE.with(|known| known.borrow_mut().insert(family.to_owned(), resolves));
    resolves
}

/// The weight to ask GPUI for, so that it picks the face Chrome picks (CSS Fonts 4 §5.2).
///
/// Faces carry a Core Text weight that maps to a number near, but not at, their CSS weight:
/// Medium is about 530 and Heavy about 780. GPUI looks for 500 exactly and then prefers 400,
/// and for 800 takes the next heavier face. Asking for the number of the face finds it, and
/// is only right when the family has such a face: another number may give Bold.
pub(super) fn face_weight(
    weight: f32,
    face: impl Fn(f32) -> FontId, // the face GPUI picks for a weight
) -> f32 {
    let differs = |found: FontId, others: &[f32]| others.iter().all(|&other| face(other) != found);
    if (450.0..=500.0).contains(&weight) {
        let medium = 530.0;
        if face(weight) == face(400.0) && differs(face(medium), &[400.0, 600.0, 700.0]) {
            return medium;
        }
    } else if (750.0..850.0).contains(&weight) {
        let heavy = 780.0;
        if differs(face(heavy), &[700.0]) {
            return heavy;
        }
    }
    weight
}

/// The number of the face Chrome picks in the macOS families whose Core Text weights are a
/// step heavier than the ones Chrome goes by: it draws Hiragino Sans 400 with W4, which Core
/// Text calls Medium. The other families agree; compared for every family macOS 26 installs.
fn lighter_family(family: &str, weight: f32) -> Option<f32> {
    let numbers = match family {
        "Hiragino Sans" => [
            100.0, 150.0, 400.0, 530.0, 600.0, 700.0, 780.0, 810.0, 810.0,
        ],
        "Heiti SC" | "Heiti TC" => [
            400.0, 400.0, 400.0, 700.0, 700.0, 700.0, 700.0, 700.0, 700.0,
        ],
        _ => return None,
    };
    let step = (weight / 100.0).round().clamp(1.0, 9.0);
    numbers.get(step as usize - 1).copied()
}

pub(super) fn matched_weight(
    system: &WindowTextSystem,
    family: &str,
    weight: f64,
    italic: bool,
) -> f64 {
    let weight = weight as f32;
    let key = (family.to_owned(), weight.to_bits(), italic);
    if let Some(known) = WEIGHTS.with(|known| known.borrow().get(&key).copied()) {
        return known.into();
    }
    let matched = lighter_family(family, weight).unwrap_or_else(|| {
        face_weight(weight, |weight| {
            system.resolve_font(&exact_gpui_font(family, weight.into(), italic))
        })
    });
    WEIGHTS.with(|known| known.borrow_mut().insert(key, matched));
    matched.into()
}

/// The vertical metrics of one font at one size, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metrics {
    pub ascent: f64,
    pub descent: f64,
    pub gap: f64,
}

impl Metrics {
    /// The metrics the font tables give, with the correction Chrome makes on macOS: it adds
    /// 15% of the height to the ascent of the three families that Windows replaces with
    /// Arial, Times New Roman and Courier New, so that both take the same room.
    fn corrected(self, family: &str) -> Self {
        if !matches!(family, "Helvetica" | "Times" | "Courier") {
            return self;
        }
        let height = self.ascent.round() + self.descent.round();
        Self {
            ascent: self.ascent + (height * 0.15 + 0.5).floor(),
            ..self
        }
    }

    /// The part above and below the baseline of a line with `line-height: normal`. Chrome
    /// rounds the three metrics on their own and puts the larger half of the gap below.
    fn line(self) -> (f64, f64) {
        let gap = self.gap.round();
        let over = (gap / 2.0).floor();
        (
            self.ascent.round() + over,
            self.descent.round() + gap - over,
        )
    }
}

/// The metrics of a font. Without the platform's font tables the gap is unknown and zero.
pub(super) fn metrics(system: &WindowTextSystem, font: &Font, size: f64) -> Metrics {
    raw_metrics(system, system.resolve_font(font), size).corrected(&font.family)
}

fn raw_metrics(system: &WindowTextSystem, id: gpui::FontId, size: f64) -> Metrics {
    let pixels = px(size as f32);
    let gap = crate::text_shadow::installed_fonts()
        .map(|fonts| fonts.font_metrics(id))
        .filter(|metrics| metrics.units_per_em > 0)
        .map_or(0.0, |metrics| {
            f64::from(metrics.line_gap) / f64::from(metrics.units_per_em) * size
        });
    Metrics {
        ascent: f64::from(f32::from(system.ascent(id, pixels))),
        // The font tables measure the descent upwards, so it is negative.
        descent: f64::from(f32::from(system.descent(id, pixels))).abs(),
        gap: if gap.is_finite() { gap.max(0.0) } else { 0.0 },
    }
}

/// The metrics of the first available font, whatever text there is.
pub(super) fn first_metrics(system: &WindowTextSystem, style: &TextStyle, web: bool) -> Metrics {
    // A Latin letter stays in the first font of the list.
    let size = style.font.size.max(0.0);
    styled_runs(system, "x", style, web).first().map_or(
        Metrics {
            ascent: 0.0,
            descent: 0.0,
            gap: 0.0,
        },
        |run| metrics(system, &run.font, size),
    )
}

/// The room of text with `line-height: normal`, over and under the baseline: the most that
/// the first available font and each font of the text need (CSS Inline 3 §4.2). The shaped
/// `line` tells the fonts, because the font system finds one for a character on its own.
pub(super) fn line_extent(
    system: &WindowTextSystem,
    line: &gpui::LineLayout,
    runs: &[gpui::TextRun],
    style: &TextStyle,
    web: bool,
) -> (f64, f64) {
    let size = style.font.size.max(0.0);
    let parts = line.runs.iter().map(|shaped| {
        if cfg!(target_os = "macos") && shaped.glyphs.iter().any(|glyph| glyph.is_emoji) {
            return emoji_metrics(size);
        }
        let named = runs
            .iter()
            .find(|run| system.resolve_font(&run.font) == shaped.font_id);
        match named {
            Some(run) => metrics(system, &run.font, size),
            None => raw_metrics(system, shaped.font_id, size),
        }
    });
    joined(std::iter::once(first_metrics(system, style, web)).chain(parts))
}

/// The metrics of the emoji font of macOS. Its glyphs do not grow evenly: up to 16px they are
/// a quarter larger than the font size, from 24px on as large as it. GPUI scales the metrics
/// of one size.
fn emoji_metrics(size: f64) -> Metrics {
    let em = (size * 1.25).min(size.max(12.0 + size / 2.0));
    Metrics {
        ascent: em,
        descent: em * 0.3125,
        gap: 0.0,
    }
}

/// The room of a line without text of another font.
pub(super) fn first_line_extent(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> (f64, f64) {
    first_metrics(system, style, web).line()
}

/// Families without a usable average character width. Chrome gives a text field in one of
/// them the width of its `0`; measured with every family macOS 26 installs.
const NO_AVERAGE_WIDTH: [&str; 35] = [
    "American Typewriter",
    "Apple Braille",
    "Apple LiGothic",
    "Apple LiSung",
    "Apple Symbols",
    "AppleGothic",
    "AppleMyungjo",
    "Arial Hebrew",
    "Chalkboard",
    "Cochin",
    "Corsiva Hebrew",
    "Courier",
    "Diwan Kufi",
    "Diwan Thuluth",
    "Euphemia UCAS",
    "Farisi",
    "Geneva",
    "Gill Sans",
    "Hei",
    "Helvetica",
    "Hoefler Text",
    "InaiMathi",
    "Kai",
    "Lucida Grande",
    "Marker Felt",
    "Monaco",
    "Mshtakan",
    "New Peninim MT",
    "Noto Sans Kannada",
    "Osaka",
    "Raanana",
    "STHeiti",
    "Symbol",
    "Times",
    "Waseem",
];

/// The average and the largest width of a character of the first available font, by which a
/// text field is sized (HTML §15.5.6). Chrome on macOS takes the width of an `x`, at least
/// its whole pixels, and the rounded ascent.
pub(super) fn field_character_widths(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> Option<(f64, f64)> {
    let run = styled_runs(system, "x", style, web).into_iter().next()?;
    let id = system.resolve_font(&run.font);
    let size = style.font.size.max(0.0);
    let advance = |glyph: char| {
        let advance = system.advance(id, px(size as f32), glyph).ok()?;
        Some(f64::from(f32::from(advance.width))).filter(|width| *width > 0.0)
    };
    if NO_AVERAGE_WIDTH.contains(&run.font.family.as_ref()) {
        return advance('0').map(|width| (width, width));
    }
    let average = advance('x')?;
    let ascent = metrics(system, &run.font, size).ascent.round();
    Some((average.max(average.round()), ascent))
}

/// The size at which the glyphs of a style are drawn.
pub(super) fn glyph_size(style: &TextStyle) -> f32 {
    let part = style.font.glyphs.map_or(1.0, |shape| shape.size);
    (style.font.size * part).max(0.0) as f32
}

/// Whether an OpenType feature gives a character another glyph.
pub(super) fn has_glyph_for(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
    feature: &str,
    character: char,
) -> bool {
    let text = character.to_string();
    let glyphs = |style: &TextStyle| {
        let runs = styled_runs(system, &text, style, web);
        let line = system.shape_line(text.clone().into(), px(100.0), &runs, None);
        line.runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
            .collect::<Vec<_>>()
    };
    let mut asked = style.clone();
    asked
        .font
        .features
        .push(dui_core::source_model::FontFeatureSetting {
            tag: feature.into(),
            value: 1,
        });
    glyphs(style) != glyphs(&asked)
}

/// The left and right end of the ink of a character in the font that draws it, as parts of
/// its advance.
pub(super) fn ink_extent(
    system: &WindowTextSystem,
    line: &gpui::LineLayout,
    glyph: char,
) -> Option<(f64, f64)> {
    let font = line.runs.first()?.font_id;
    // The parts do not depend on the size.
    let size = px(1000.0);
    let advance = f64::from(f32::from(system.advance(font, size, glyph).ok()?.width));
    let ink = system.typographic_bounds(font, size, glyph).ok()?;
    let part = |value: gpui::Pixels| f64::from(f32::from(value)) / advance;
    (advance > 0.0).then(|| (part(ink.left()), part(ink.right())))
}

fn joined(parts: impl Iterator<Item = Metrics>) -> (f64, f64) {
    parts
        .map(Metrics::line)
        .fold((0.0, 0.0), |(over, under), part| {
            (over.max(part.0), under.max(part.1))
        })
}

/// What decoration lines need to know about the first available font of a box. `device` is
/// the number of device pixels in a painted pixel, to which Chrome rounds the ascent.
pub(super) fn face(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
    device: f32,
) -> crate::decoration::Face {
    let size = style.font.size.max(0.0) as f32;
    let Some(run) = styled_runs(system, "x", style, web).into_iter().next() else {
        return crate::decoration::Face::default();
    };
    let line = metrics(system, &run.font, size.into());
    let (ascent, descent) = (line.ascent as f32, line.descent as f32);
    let below = em_box(&run.font).unwrap_or(descent / (ascent + descent).max(f32::EPSILON));
    let underline = crate::text_shadow::installed_fonts()
        .map(|fonts| fonts.font_metrics(system.resolve_font(&run.font)))
        .filter(|metrics| metrics.units_per_em > 0)
        .map(|metrics| {
            let em = size / metrics.units_per_em as f32;
            (
                -metrics.underline_position * em,
                metrics.underline_thickness * em,
            )
        });
    crate::decoration::Face {
        size,
        ascent: (ascent * device).round() / device,
        em_bottom: below * size,
        underline,
    }
}

/// The distance from the baseline to the bottom of the em box of the first available font.
pub(super) fn em_box_descent(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> Option<f64> {
    let run = styled_runs(system, "x", style, web).into_iter().next()?;
    em_box(&run.font).map(|part| f64::from(part) * style.font.size.max(0.0))
}

/// How far the tallest and the deepest glyph of the first available font reach over and
/// under the baseline.
pub(super) fn glyph_extent(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> Option<(f64, f64)> {
    let run = styled_runs(system, "x", style, web).into_iter().next()?;
    let size = style.font.size.max(0.0);
    face_values(&run.font)
        .glyphs
        .map(|(over, under)| (f64::from(over) * size, f64::from(under) * size))
}

/// How far a text reaches over and under its baseline for what stands beside it: to its em
/// box, less than a pixel further out. Chrome takes the whole pixels between the em box and
/// the rounded ascent and descent off the text.
pub(super) fn em_extent(system: &WindowTextSystem, style: &TextStyle, web: bool) -> (f32, f32) {
    let font = first_metrics(system, style, web);
    let size = style.font.size.max(0.0);
    let content = font.ascent + font.descent;
    let under = em_box_descent(system, style, web).unwrap_or(if content > 0.0 {
        size * font.descent / content
    } else {
        0.0
    });
    let end = |edge: f64, em: f64| (edge.round() - (edge.round() - em).trunc()) as f32;
    (end(font.ascent, size - under), end(font.descent, under))
}

/// The em box of a line in one font over and under its baseline, at `size`. A font that the
/// font system found for the characters is known by its ascent and descent only.
pub(super) fn mark_extent(
    system: &WindowTextSystem,
    line: &gpui::LineLayout,
    style: &TextStyle,
    size: f32,
    web: bool,
) -> (f32, f32) {
    let own = styled_runs(system, "x", style, web).into_iter().next();
    let own = own.filter(|run| {
        line.runs
            .iter()
            .all(|part| part.font_id == system.resolve_font(&run.font))
    });
    let under = own.and_then(|run| em_box(&run.font)).unwrap_or_else(|| {
        // The line of the font system also has the metrics of the font asked for.
        let (over, under) =
            line.runs
                .first()
                .map_or((line.ascent.into(), line.descent.into()), |run| {
                    let font = raw_metrics(system, run.font_id, f64::from(size));
                    (font.ascent as f32, font.descent as f32)
                });
        under / (over + under).max(f32::EPSILON)
    });
    (size * (1.0 - under), size * under)
}

/// The part of the em box below the baseline, from the typographic metrics of the font's
/// `OS/2` table scaled to one em (CSS Inline 3 §A.1).
fn em_box(font: &Font) -> Option<f32> {
    face_values(font).em_box
}

/// How far one `水` moves the next one down in vertical text, in CSS pixels (CSS Fonts 5
/// §2.6 `ic-height`). `None` when the font does not have it or its file is not known.
pub(super) fn water_height(font: &Font, size: f64) -> Option<f64> {
    face_values(font).water_height.map(|height| match height {
        Height::Own(part) => f64::from(part) * size,
        Height::Line(up, down) => (f64::from(up) * size).round() + (f64::from(down) * size).round(),
    })
}

/// The height of a glyph in vertical text: its own, or the ascent and descent of its font.
#[derive(Clone, Copy)]
enum Height {
    Own(f32),
    Line(f32, f32),
}

/// What GPUI does not tell about a font, as parts of its size.
#[derive(Clone, Copy, Default)]
struct FaceValues {
    em_box: Option<f32>,
    water_height: Option<Height>,
    glyphs: Option<(f32, f32)>,
}

#[cfg(not(target_family = "wasm"))]
fn face_values(font: &Font) -> FaceValues {
    use usvg::fontdb::{Database, Family, Query, Style, Weight};
    static FONTS: std::sync::OnceLock<Database> = std::sync::OnceLock::new();
    thread_local! {
        static KNOWN: RefCell<BTreeMap<String, FaceValues>> = const { RefCell::new(BTreeMap::new()) };
    }
    let key = format!("{}/{}/{:?}", font.family, font.weight.0, font.style);
    if let Some(known) = KNOWN.with(|known| known.borrow().get(&key).copied()) {
        return known;
    }
    let fonts = FONTS.get_or_init(|| {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        fonts
    });
    let values = fonts
        .query(&Query {
            families: &[Family::Name(&font.family)],
            weight: Weight(font.weight.0 as u16),
            stretch: Default::default(),
            style: match font.style {
                gpui::FontStyle::Normal => Style::Normal,
                gpui::FontStyle::Italic => Style::Italic,
                gpui::FontStyle::Oblique => Style::Oblique,
            },
        })
        .and_then(|id| {
            fonts.with_face_data(id, |data, index| FaceValues {
                em_box: typographic_descent(data, index),
                water_height: vertical_advance(data, index, '水'),
                glyphs: ttf_parser::Face::parse(data, index).ok().map(|face| {
                    let (all, em) = (face.global_bounding_box(), f32::from(face.units_per_em()));
                    (f32::from(all.y_max) / em, -f32::from(all.y_min) / em)
                }),
            })
        })
        .unwrap_or_default();
    KNOWN.with(|known| known.borrow_mut().insert(key, values));
    values
}

#[cfg(target_family = "wasm")]
fn face_values(_: &Font) -> FaceValues {
    FaceValues::default()
}

/// The advance of a glyph in vertical text: from the `vmtx` table, or else the height of the
/// font's line in whole pixels, as Chrome has it.
#[cfg(not(target_family = "wasm"))]
fn vertical_advance(data: &[u8], index: u32, glyph: char) -> Option<Height> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    let glyph = face.glyph_index(glyph)?;
    let em = f32::from(face.units_per_em());
    let (up, down) = (f32::from(face.ascender()), -f32::from(face.descender()));
    Some(match face.glyph_ver_advance(glyph) {
        Some(own) => Height::Own(f32::from(own) / em),
        None => Height::Line(up / em, down / em),
    })
}

/// `sTypoDescender` as a part of the typographic height (OpenType `OS/2` table).
#[cfg(not(target_family = "wasm"))]
fn typographic_descent(data: &[u8], index: u32) -> Option<f32> {
    let long = |at: usize| {
        let bytes = data.get(at..at + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
    };
    let short = |at: usize| {
        let bytes = data.get(at..at + 2)?;
        Some(i16::from_be_bytes(bytes.try_into().ok()?))
    };
    let start = if data.starts_with(b"ttcf") {
        long(12 + 4 * index as usize)?
    } else {
        0
    };
    let tables = short(start + 4)? as usize;
    let table = (0..tables)
        .map(|table| start + 12 + 16 * table)
        .find(|&at| data.get(at..at + 4) == Some(b"OS/2"))?;
    let table = long(table + 8)?;
    let (up, down) = (short(table + 68)?, short(table + 70)?);
    let (up, down) = (f32::from(up), -f32::from(down));
    (up + down > 0.0).then(|| down / (up + down))
}

/// The style of text that a box has no laid out line for, such as the value of a field.
/// `values` are at the painted scale.
pub(super) fn style_of(values: &Values) -> TextStyle {
    let size = super::length_px_value(values, "fontSize").map_or(16.0, f64::from);
    let spacing = |name: &str| match values.get(name) {
        Some(crate::RValue::Length(crate::LengthValue::Px(value))) => f64::from(*value),
        Some(crate::RValue::Length(crate::LengthValue::Fraction(part))) => f64::from(*part) * size,
        Some(_) | None => 0.0,
    };
    TextStyle {
        font: dui_layout::TextFont {
            family: super::keyword(values, "fontFamily")
                .unwrap_or_default()
                .to_owned(),
            size,
            weight: super::number(values, "fontWeight").unwrap_or(400.0),
            italic: super::keyword(values, "fontStyle") == Some("italic"),
            letter_spacing: spacing("letterSpacing"),
            word_spacing: spacing("wordSpacing"),
            ..Default::default()
        },
        line_height: match values.get("lineHeight") {
            Some(crate::RValue::Number(times)) => Some(times * size),
            Some(crate::RValue::Length(crate::LengthValue::Px(value))) => Some(f64::from(*value)),
            Some(crate::RValue::Length(crate::LengthValue::Fraction(part))) => {
                Some(f64::from(*part) * size)
            }
            Some(_) | None => None,
        },
        white_space: "pre".to_owned(),
        overflow_wrap: "normal".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_emoji_has_the_room_chrome_gives_it() {
        // Font size, height and baseline of a line of one emoji.
        for (size, height, baseline) in [
            (12.0, 20.0, 15.0),
            (14.0, 23.0, 18.0),
            (16.0, 26.0, 20.0),
            (18.0, 28.0, 21.0),
            (20.0, 29.0, 22.0),
            (24.0, 32.0, 24.0),
            (32.0, 42.0, 32.0),
            (48.0, 63.0, 48.0),
        ] {
            let (over, under) = emoji_metrics(size).line();
            assert_eq!((over + under, over), (height, baseline), "{size}");
        }
    }

    #[test]
    fn a_line_has_the_room_chrome_gives_it() {
        // hhea ascent, descent and gap per em.
        let per_em = |family: &str, ascent: f64, descent: f64, gap: f64, size: f64| {
            Metrics {
                ascent: ascent * size,
                descent: descent * size,
                gap: gap * size,
            }
            .corrected(family)
        };
        let arial = |size| per_em("Arial", 0.905273, 0.211914, 0.032715, size);
        let helvetica = |size| per_em("Helvetica", 0.77002, 0.22998, 0.0, size);
        let korean = |size| per_em("Apple SD Gothic Neo", 0.9, 0.3, 0.0, size);
        // Chrome: size, then height and baseline of `Hxg`.
        for (size, height, baseline) in [(14.0, 16.0, 13.0), (16.0, 18.0, 14.0), (48.0, 55.0, 44.0)]
        {
            for font in [arial(size), helvetica(size)] {
                let (over, under) = font.line();
                assert_eq!((over + under, over), (height, baseline), "{size} {font:?}");
            }
        }
        // `한국어` in 16px and 24px Arial: the gap of Arial does not add to the Korean font.
        for (size, height, baseline) in [(16.0, 19.0, 14.0), (24.0, 29.0, 22.0)] {
            let (over, under) = joined([arial(size), korean(size)].into_iter());
            assert_eq!((over + under, over), (height, baseline), "{size}");
        }
    }

    #[test]
    fn a_weight_finds_the_face_of_its_name_and_no_other() {
        // The faces GPUI picks in a family with Regular, Medium (530), Bold and Heavy (780),
        // and in one with Regular and Bold.
        let full = |weight: f32| match weight {
            w if w <= 500.0 => FontId(0),
            530.0 => FontId(1),
            w if w <= 700.0 => FontId(2),
            780.0 => FontId(3),
            _ => FontId(4),
        };
        let plain = |weight: f32| FontId(usize::from(weight > 500.0));
        assert_eq!(face_weight(500.0, full), 530.0);
        assert_eq!(face_weight(800.0, full), 780.0);
        assert_eq!(face_weight(400.0, full), 400.0);
        assert_eq!(face_weight(700.0, full), 700.0);
        // Chrome draws Arial 500 with the regular face.
        assert_eq!(face_weight(500.0, plain), 500.0);
        assert_eq!(face_weight(800.0, plain), 800.0);
    }

    #[test]
    fn hiragino_sans_and_heiti_take_the_faces_chrome_takes() {
        // W4 at 400, W3 at 300; Heiti has no regular face, and Chrome takes Medium.
        assert_eq!(lighter_family("Hiragino Sans", 400.0), Some(530.0));
        assert_eq!(lighter_family("Hiragino Sans", 300.0), Some(400.0));
        assert_eq!(lighter_family("Heiti SC", 400.0), Some(700.0));
        assert_eq!(lighter_family("Arial", 400.0), None);
    }

    #[test]
    fn only_native_sources_keep_the_platform_font() {
        let model = |language: &str| serde_json::json!({"files": [{"language": language}]});
        assert!(is_web(&model("typescript")) && is_web(&model("html")));
        assert!(!is_web(&model("swift")) && !is_web(&model("dart")));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_em_box_comes_from_the_typographic_metrics() {
        // OS/2 of Arial: 1491 up and 431 down.
        let below = em_box(&exact_gpui_font("Arial", 400.0, false)).unwrap();
        assert!((below - 431.0 / 1922.0).abs() < 1e-5, "{below}");
    }

    /// What Chrome gives for `font-size-adjust: ic-height from-font` at 40px.
    #[test]
    fn an_ideograph_is_as_high_as_the_font_says() {
        for (family, height) in [
            ("Arial", None),
            ("Hiragino Sans", Some(1.0)),
            ("Apple SD Gothic Neo", Some(1.2)),
            ("Arial Unicode MS", Some(1.35)),
        ] {
            let found = water_height(&exact_gpui_font(family, 400.0, false), 40.0);
            match (found, height) {
                (Some(found), Some(height)) => {
                    assert!((found - 40.0 * height).abs() < 0.05, "{family} {found}")
                }
                (found, height) => assert_eq!(found.is_some(), height.is_some(), "{family}"),
            }
        }
    }
}

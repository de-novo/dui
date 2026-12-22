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
    let matched = face_weight(weight, |weight| {
        system.resolve_font(&exact_gpui_font(family, weight.into(), italic))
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

/// The part of the em box below the baseline, from the typographic metrics of the font's
/// `OS/2` table scaled to one em (CSS Inline 3 §A.1). GPUI does not give these metrics.
pub(super) fn em_box(font: &Font) -> Option<f32> {
    thread_local! {
        static KNOWN: RefCell<BTreeMap<String, Option<f32>>> = const { RefCell::new(BTreeMap::new()) };
    }
    let key = format!("{}/{}/{:?}", font.family, font.weight.0, font.style);
    if let Some(known) = KNOWN.with(|known| known.borrow().get(&key).copied()) {
        return known;
    }
    let part = with_face_data(font, typographic_descent);
    KNOWN.with(|known| known.borrow_mut().insert(key, part));
    part
}

/// Reads the data of the installed face of `font`, as a font file and the index of the face
/// in it. GPUI gives no font tables.
#[cfg(not(target_family = "wasm"))]
pub(super) fn with_face_data<T>(
    font: &Font,
    read: impl FnOnce(&[u8], u32) -> Option<T>,
) -> Option<T> {
    use usvg::fontdb::{Database, Family, Query, Style, Weight};
    static FONTS: std::sync::OnceLock<Database> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        fonts
    });
    fonts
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
        .and_then(|id| fonts.with_face_data(id, read)?)
}

#[cfg(target_family = "wasm")]
pub(super) fn with_face_data<T>(_: &Font, _: impl FnOnce(&[u8], u32) -> Option<T>) -> Option<T> {
    None
}

/// Where the table `tag` of face `index` starts in a font file or collection.
pub(super) fn table_offset(data: &[u8], index: u32, tag: &[u8; 4]) -> Option<usize> {
    let long = |at: usize| {
        let bytes = data.get(at..at + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
    };
    let start = if data.starts_with(b"ttcf") {
        long(12 + 4 * index as usize)?
    } else {
        0
    };
    let count = data.get(start + 4..start + 6)?;
    let tables = usize::from(u16::from_be_bytes(count.try_into().ok()?));
    let record = (0..tables)
        .map(|table| start + 12 + 16 * table)
        .find(|&at| data.get(at..at + 4) == Some(tag.as_slice()))?;
    long(record + 8)
}

/// How far the bounding box of the first available font reaches above and below the
/// baseline at the style's size: `yMax` and `-yMin` of the OpenType `head` table over its
/// `unitsPerEm` (https://learn.microsoft.com/en-us/typography/opentype/spec/head).
pub(super) fn font_bounds(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
) -> Option<(f64, f64)> {
    let run = styled_runs(system, "x", style, web).into_iter().next()?;
    let (up, down) = with_face_data(&run.font, head_bounds)?;
    let size = style.font.size.max(0.0);
    Some((up * size, down * size))
}

/// `yMax` and `-yMin` of the `head` table, in ems.
fn head_bounds(data: &[u8], index: u32) -> Option<(f64, f64)> {
    let word = |at: usize| {
        data.get(at..at + 2)?
            .try_into()
            .ok()
            .map(u16::from_be_bytes)
    };
    let table = table_offset(data, index, b"head")?;
    let units = f64::from(word(table + 18)?);
    let y_min = f64::from(word(table + 38)?.cast_signed());
    let y_max = f64::from(word(table + 42)?.cast_signed());
    (units > 0.0).then(|| (y_max / units, -y_min / units))
}

/// `sTypoDescender` as a part of the typographic height (OpenType `OS/2` table).
fn typographic_descent(data: &[u8], index: u32) -> Option<f32> {
    let short = |at: usize| {
        let bytes = data.get(at..at + 2)?;
        Some(i16::from_be_bytes(bytes.try_into().ok()?))
    };
    let table = table_offset(data, index, b"OS/2")?;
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
}

//! Which installed face draws text and how much room a line of it needs, as Chrome on macOS
//! decides both. GPUI picks faces with its own rules and gives raw metrics.

use super::{font_families::exact_gpui_font, style_values::Values, text_runs::styled_runs};
use dui_layout::{MetricsRounding, TextStyle};
use gpui::{Font, FontId, WindowTextSystem, px};
use std::{cell::RefCell, collections::BTreeMap};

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
    if crate::installed_fonts::web_fonts() {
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
    let bundled =
        crate::installed_fonts::web_fonts() && family == super::font_families::platform_sans();
    let matched = if bundled {
        bundled_face(weight, italic).1
    } else {
        lighter_family(family, weight).unwrap_or_else(|| {
            face_weight(weight, |weight| {
                system.resolve_font(&exact_gpui_font(family, weight.into(), italic))
            })
        })
    };
    WEIGHTS.with(|known| known.borrow_mut().insert(key, matched));
    matched.into()
}

pub(super) fn bundled_face(weight: f32, italic: bool) -> (usize, f32) {
    static FACES: std::sync::LazyLock<[(u16, bool); 4]> = std::sync::LazyLock::new(|| {
        crate::web_faces().map(|data| {
            let face = ttf_parser::Face::parse(data, 0).expect("bundled face");
            (face.weight().to_number(), face.is_italic())
        })
    });
    let i = dui_layout::font_matching::static_face(&*FACES, weight.into(), italic)
        .expect("bundled faces");
    (i, f32::from(FACES[i].0))
}

/// The vertical metrics of one font at one size, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metrics {
    pub ascent: f64,
    pub descent: f64,
    pub gap: f64,
    pub rounding: MetricsRounding,
    /// Room under the line that is not rounded: the gap where `fontLeading` is `below`.
    pub below: f64,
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

    /// The metrics of the first available font of the style, which may put others in place of
    /// the ascent and the descent. The descriptors of a web font did so in its file already.
    fn overridden(self, style: &TextStyle) -> Self {
        let glyphs = style.font.glyphs.unwrap_or_default();
        let (ascent, descent) =
            glyphs.font_extent((self.ascent, self.descent), style.font.size.max(0.0));
        Self {
            ascent,
            descent,
            ..self
        }
    }

    /// The line gap as the style places it: nowhere (`fontLeading: none`), or whole and under
    /// the line (`below`). The other two metrics are rounded as the style says.
    fn styled(self, style: &TextStyle) -> Self {
        let glyphs = style.font.glyphs.unwrap_or_default();
        let (gap, below) = match (glyphs.without_line_gap, glyphs.line_gap_below) {
            (true, _) => (0.0, 0.0),
            (false, true) => (0.0, self.gap),
            (false, false) => (self.gap, 0.0),
        };
        Self {
            gap,
            below,
            rounding: glyphs.metrics,
            ..self
        }
    }

    /// The ascent and the descent as the lines of the text count them.
    pub fn rounded(self) -> (f64, f64) {
        (
            self.rounding.apply(self.ascent),
            self.rounding.apply(self.descent),
        )
    }

    /// The part above and below the baseline of a line with `line-height: normal`. Chrome
    /// rounds the three metrics on their own and puts the larger half of the gap below.
    fn line(self) -> (f64, f64) {
        let (ascent, descent) = self.rounded();
        let gap = self.gap.round();
        let over = (gap / 2.0).floor();
        (ascent + over, descent + gap - over + self.below)
    }
}

/// The metrics of a font. Without the platform's font tables the gap is unknown and zero.
pub(super) fn metrics(system: &WindowTextSystem, font: &Font, size: f64) -> Metrics {
    raw_metrics(system, system.resolve_font(font), size).corrected(&font.family)
}

/// The metrics of the first available font of a style.
fn own_metrics(system: &WindowTextSystem, font: &Font, style: &TextStyle) -> Metrics {
    metrics(system, font, style.font.size.max(0.0)).overridden(style)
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
        rounding: MetricsRounding::Nearest,
        below: 0.0,
    }
}

/// The metrics of the first available font, whatever text there is.
pub(super) fn first_metrics(system: &WindowTextSystem, style: &TextStyle, web: bool) -> Metrics {
    // A Latin letter stays in the first font of the list.
    styled_runs(system, "x", style, web).first().map_or(
        Metrics {
            ascent: 0.0,
            descent: 0.0,
            gap: 0.0,
            rounding: MetricsRounding::Nearest,
            below: 0.0,
        },
        |run| own_metrics(system, &run.font, style).styled(style),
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
    // Only a style that gives other metrics asks which of the fonts is its own.
    let own = (style.font.glyphs)
        .filter(|glyphs| glyphs.ascent.is_some() || glyphs.descent.is_some())
        .and_then(|_| styled_runs(system, "x", style, web).into_iter().next())
        .map(|run| system.resolve_font(&run.font));
    let parts = line.runs.iter().map(|shaped| {
        if cfg!(target_os = "macos")
            && !crate::installed_fonts::web_fonts()
            && shaped.glyphs.iter().any(|glyph| glyph.is_emoji)
        {
            return emoji_metrics(size);
        }
        let named = runs
            .iter()
            .find(|run| system.resolve_font(&run.font) == shaped.font_id);
        let font = match named {
            Some(run) => metrics(system, &run.font, size),
            None => raw_metrics(system, shaped.font_id, size),
        };
        if own == Some(shaped.font_id) {
            font.overridden(style).styled(style)
        } else {
            font.styled(style)
        }
    });
    let first = first_metrics(system, style, web);
    joined(std::iter::once(first).chain(parts))
}

/// The metrics of the emoji font of macOS. Its glyphs do not grow evenly: up to 16px they are
/// a quarter larger than the font size, from 24px on as large as it. GPUI scales the metrics
/// of one size.
fn emoji_metrics(size: f64) -> Metrics {
    let em = dui_layout::shaped_text::emoji_em(size);
    Metrics {
        ascent: em,
        descent: em * 0.3125,
        gap: 0.0,
        rounding: MetricsRounding::Nearest,
        below: 0.0,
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

/// The x-height of a font in px. Chrome 161 takes the top of the glyph `x`, which is not
/// always what the font's own table says (Times 44.87 of 100, its table 45.36); the platforms
/// read the table.
pub(super) fn x_height(system: &WindowTextSystem, id: FontId, size: f64, web: bool) -> Option<f64> {
    let size = px(size.max(0.0) as f32);
    let top = || {
        let ink = system.typographic_bounds(id, size, 'x').ok()?;
        ink_top(ink, system.advance(id, size, 'x').ok()?)
    };
    let height = web
        .then(top)
        .flatten()
        .unwrap_or_else(|| system.x_height(id, size));
    Some(f64::from(f32::from(height))).filter(|height| *height > 0.0)
}

/// The top of the ink of a glyph. The text system of the browser and of Linux gives the box of
/// its advance in place of the one of its ink, which says nothing about the ink.
fn ink_top(
    ink: gpui::Bounds<gpui::Pixels>,
    advance: gpui::Size<gpui::Pixels>,
) -> Option<gpui::Pixels> {
    let of_advance = ink.origin == gpui::Point::default() && ink.size.width == advance.width;
    Some(ink.origin.y + ink.size.height).filter(|top| !of_advance && *top > px(0.0))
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
    let ascent = own_metrics(system, &run.font, style).ascent;
    Some(dui_layout::shaped_text::field_character_widths(
        average, ascent,
    ))
}

pub(super) use dui_layout::shaped_text::glyph_size;

/// Only a change of face can justify a different caps strategy. A missing
/// glyph or a mark shaped separately is not proof of a replacement letter.
pub(super) fn fallback_lacks_alternate(
    system: &WindowTextSystem,
    style: &TextStyle,
    web: bool,
    feature: &str,
    sample: char,
    cluster: &str,
) -> bool {
    let shape = |text: &str, style: &TextStyle| {
        let runs = styled_runs(system, text, style, web);
        system.shape_line(text.to_owned().into(), px(100.0), &runs, None)
    };
    let primary = shape(&sample.to_string(), style);
    let actual = shape(cluster, style);
    let ([base], [fallback]) = (primary.runs.as_slice(), actual.runs.as_slice()) else {
        return false;
    };
    if base.font_id == fallback.font_id
        || fallback.glyphs.is_empty()
        || fallback.glyphs.iter().any(|glyph| glyph.id.0 == 0)
    {
        return false;
    }
    let mut requested = style.clone();
    requested
        .font
        .features
        .push(dui_core::source_model::FontFeatureSetting {
            tag: feature.into(),
            value: 1,
        });
    let alternate = shape(cluster, &requested);
    let [run] = alternate.runs.as_slice() else {
        return false;
    };
    run.glyphs
        .iter()
        .map(|glyph| glyph.id)
        .eq(fallback.glyphs.iter().map(|glyph| glyph.id))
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

/// How far the ink of the only character of a line reaches from its pen position, to the left
/// and to the right, in the font that draws it.
pub(super) fn glyph_ink(
    system: &WindowTextSystem,
    line: &gpui::LineLayout,
    glyph: char,
) -> Option<(gpui::Pixels, gpui::Pixels)> {
    let font = line.runs.first()?.font_id;
    let ink = system
        .typographic_bounds(font, line.font_size, glyph)
        .ok()?;
    Some((ink.left(), ink.right()))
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
    let line = own_metrics(system, &run.font, style);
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
pub(super) fn em_box(font: &Font) -> Option<f32> {
    face_values(font).em_box
}

/// What GPUI does not tell about a font, as parts of its size.
#[derive(Clone, Copy, Default)]
struct FaceValues {
    em_box: Option<f32>,
    glyphs: Option<(f32, f32)>,
}

/// Names the face of a font among those read from their files.
pub(super) fn face_key(font: &Font) -> String {
    format!("{}/{}/{:?}", font.family, font.weight.0, font.style)
}

/// The values of a font, read from its file once.
fn face_values(font: &Font) -> FaceValues {
    thread_local! {
        static KNOWN: RefCell<BTreeMap<String, FaceValues>> = const { RefCell::new(BTreeMap::new()) };
    }
    let key = face_key(font);
    if let Some(values) = KNOWN.with(|known| known.borrow().get(&key).copied()) {
        return values;
    }
    let values = with_face_data(font, |data, index| Some(read_values(data, index)));
    let values = values.unwrap_or_default();
    KNOWN.with(|known| known.borrow_mut().insert(key, values));
    values
}

fn read_values(data: &[u8], index: u32) -> FaceValues {
    FaceValues {
        em_box: typographic_descent(data, index),
        glyphs: ttf_parser::Face::parse(data, index).ok().map(|face| {
            let (all, em) = (face.global_bounding_box(), f32::from(face.units_per_em()));
            (f32::from(all.y_max) / em, -f32::from(all.y_min) / em)
        }),
    }
}

/// The fonts of the system, read once by [`crate::installed_fonts::database`].
#[cfg(not(target_family = "wasm"))]
pub(crate) fn installed_fonts() -> &'static usvg::fontdb::Database {
    crate::installed_fonts::database()
}

/// Reads the file of an installed font: `read` gets its bytes and the index of the face in
/// them. `None` when the font is not installed.
#[cfg(not(target_family = "wasm"))]
pub(super) fn with_face_data<T>(
    font: &Font,
    read: impl FnOnce(&[u8], u32) -> Option<T>,
) -> Option<T> {
    use usvg::fontdb::{Family, Query, Style, Weight};
    let fonts = installed_fonts();
    let id = fonts.query(&Query {
        families: &[Family::Name(&font.family)],
        weight: Weight(font.weight.0 as u16),
        stretch: Default::default(),
        style: match font.style {
            gpui::FontStyle::Normal => Style::Normal,
            gpui::FontStyle::Italic => Style::Italic,
            gpui::FontStyle::Oblique => Style::Oblique,
        },
    })?;
    fonts.with_face_data(id, read)?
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
    let size = super::style_values::length_px_value(values, "fontSize").map_or(16.0, f64::from);
    let spacing = |name: &str| match values.get(name) {
        Some(crate::RValue::Length(crate::LengthValue::Px(value))) => f64::from(*value),
        Some(crate::RValue::Length(crate::LengthValue::Fraction(part))) => f64::from(*part) * size,
        Some(_) | None => 0.0,
    };
    TextStyle {
        font: dui_layout::TextFont {
            family: super::style_values::keyword(values, "fontFamily")
                .unwrap_or_default()
                .to_owned(),
            size,
            weight: super::style_values::number(values, "fontWeight").unwrap_or(400.0),
            italic: super::style_values::keyword(values, "fontStyle") == Some("italic"),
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
    fn the_box_of_an_advance_is_not_the_ink_of_a_glyph() {
        let bounds = |x: f32, y: f32, width: f32, height: f32| gpui::Bounds {
            origin: gpui::point(px(x), px(y)),
            size: gpui::size(px(width), px(height)),
        };
        let advance = gpui::size(px(8.0), px(19.0));
        assert_eq!(ink_top(bounds(0.5, 0.0, 7.0, 8.7), advance), Some(px(8.7)));
        assert_eq!(ink_top(bounds(0.0, 0.0, 8.0, 19.0), advance), None);
    }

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
                rounding: MetricsRounding::Nearest,
                below: 0.0,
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
    fn a_style_replaces_the_ascent_and_the_descent_of_its_font() {
        // The font of the iPhone at 17 points: 0.952 and 0.241 of the size.
        let font = Metrics {
            ascent: 0.967 * 17.0,
            descent: 0.211 * 17.0,
            gap: 0.0,
            below: 0.0,
            rounding: MetricsRounding::Nearest,
        };
        let mut style = TextStyle::default();
        style.font.size = 17.0;
        assert_eq!(font.overridden(&style), font);
        style.font.glyphs = Some(dui_layout::GlyphShape {
            ascent: Some(0.952),
            metrics: MetricsRounding::None,
            ..dui_layout::GlyphShape::default()
        });
        let ascent = font.overridden(&style);
        assert_eq!(
            (ascent.ascent, ascent.descent),
            (0.952 * 17.0, 0.211 * 17.0)
        );
        style.font.glyphs = Some(dui_layout::GlyphShape {
            descent: Some(0.241),
            ..style.font.glyphs.unwrap_or_default()
        });
        let (over, under) = font.overridden(&style).styled(&style).line();
        assert!((over - 16.184).abs() < 1e-9 && (under - 4.097).abs() < 1e-9);
    }

    #[test]
    fn a_gap_below_the_line_is_not_rounded() {
        // Helvetica Neue in TextKit: at 17 points the baselines are 20.476 apart, the first
        // one 16 under the top.
        let font = Metrics {
            ascent: 0.952 * 17.0,
            descent: 0.213 * 17.0,
            gap: 0.0,
            below: 0.028 * 17.0,
            rounding: MetricsRounding::Nearest,
        };
        let (over, under) = font.line();
        assert_eq!(over, 16.0);
        assert!((over + under - 20.476).abs() < 1e-9);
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
    fn chrome_draws_glyphs_at_hundredths_of_a_pixel() {
        let size = |size: f64, web| {
            let mut style = TextStyle::default();
            style.font.size = size;
            glyph_size(&style, web)
        };
        for (own, chrome) in [
            (13.3333, 13.33),
            (13.31, 13.31),
            (13.35, 13.35),
            (15.678, 15.67),
            (100.777, 100.77),
            (16.0, 16.0),
        ] {
            assert_eq!(size(own, true), chrome);
        }
        assert_eq!(size(13.3333, false), 13.3333);
        // Chrome 161: text of 19.996px that fits at 16.0384px advances as 19.99px does, scaled.
        let mut fitted = TextStyle::default();
        fitted.font.size = 16.0384;
        fitted.font.fit_scale = Some(16.0384 / 19.996);
        let expected = 19.99 * 16.0384 / 19.996;
        assert!((f64::from(glyph_size(&fitted, true)) - expected).abs() < 1e-5);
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

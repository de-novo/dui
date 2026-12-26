use crate::math_font::{MathConstants, MathInk};
use crate::math_sign::{Sign, SignAxis};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};

pub(crate) fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

/// CSS Text 3 §7.1. Fixed-width spaces and zero-width breaks are not separators.
pub fn is_word_separator(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\u{a0}' | '\u{1361}' | '\u{10100}' | '\u{10101}' | '\u{1039f}' | '\u{1091f}'
    )
}

pub fn word_spacing_advance(text: &str, spacing: f64) -> f64 {
    if spacing == 0.0 {
        return 0.0;
    }
    text.chars().filter(|&ch| is_word_separator(ch)).count() as f64 * spacing
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFont {
    pub family: String,
    pub size: f64,
    pub weight: f64,
    pub italic: bool,
    pub letter_spacing: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub word_spacing: f64,
    /// Resolved glyph-shaping feature settings beyond the shaper defaults
    /// (CSS Fonts 4 §7 union of the font-variant and font-feature-settings
    /// inputs). Empty means no deviation from default shaping.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<sm::FontFeatureSetting>,
    /// Resolved font variation axis requests before font-specific clamping.
    /// Empty means no variation instantiation beyond the font's default instance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variation_axes: Vec<sm::FontVariationAxis>,
    /// OpenType numeric-figure selection when the caller proved it. Absent keeps the
    /// font's default numeric figures. This is measurement input, not a guessed
    /// rendering preference: platform measurers that cannot apply it must leave the
    /// dependent measurement unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_numeric: Option<String>,
    /// How the glyphs are stretched, slanted or spaced evenly. Absent draws them as the font
    /// has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyphs: Option<GlyphShape>,
    /// Whether a bold or slanted face may be faked where the font has none.
    #[serde(default, skip_serializing_if = "FontSynthesis::is_allowed")]
    pub synthesis: FontSynthesis,
    /// CSS Fonts 4 `font-palette` of a colour font: `light`, `dark` or the `--name` of an
    /// `@font-palette-values` rule. Absent is `normal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<String>,
    /// The scale that `textFit` gave the text. `size` holds it already. Absent is 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_scale: Option<f64>,
}

/// The unit that a length is a whole number of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WholeUnit {
    /// A pixel of the screen.
    DevicePixel,
    /// A CSS pixel, whatever the screen.
    Whole,
}

/// How the ascent and the descent of a font are rounded, each on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MetricsRounding {
    /// To the nearest px, as Chrome does.
    #[default]
    Nearest,
    /// Not at all.
    None,
    /// Up to a whole px.
    Whole,
}

impl MetricsRounding {
    fn is_nearest(&self) -> bool {
        *self == Self::Nearest
    }

    /// The room of a font over or under its baseline.
    pub fn apply(self, extent: f64) -> f64 {
        match self {
            Self::Nearest => extent.round(),
            Self::None => extent,
            Self::Whole => (extent - 1e-3).ceil(),
        }
    }
}

/// What `glyphScaleX`, `glyphSkewX`, `fixedGlyphAdvance`, `glyphPlacement`,
/// `glyphAdvanceRounding`, `fontMetricsRounding`, `fontAscentOverride`, `fontDescentOverride`,
/// `fontTracking` and `fontLeading` do to the glyphs and their lines.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphShape {
    /// A standalone mark painted in place of its original character.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<crate::invisible_marks::VisibleMark>,
    /// The horizontal stretch of the glyphs and their advances.
    pub scale_x: f64,
    /// The shift toward the line end per unit of height above the baseline.
    pub skew_x: f64,
    /// One advance for every glyph, before letter spacing.
    pub fixed_advance: Option<f64>,
    /// The size of the glyphs, as a part of the font size: less than one for small capitals
    /// the font does not have. The metrics of the line stay those of the font size.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub size: f64,
    /// Glyphs stand on whole device pixels (`glyphPlacement: pixel`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole_places: bool,
    /// What the advance of each glyph is rounded to (`glyphAdvanceRounding`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole_advances: Option<WholeUnit>,
    /// How the ascent and the descent of the font are rounded (`fontMetricsRounding`).
    #[serde(default, skip_serializing_if = "MetricsRounding::is_nearest")]
    pub metrics: MetricsRounding,
    /// On a laid-out fragment, how far its painted glyphs stand below the
    /// fractional line metric used for alignment and selection.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ink_offset: f64,
    /// The ascent of the first available font in place of its own, as a part of the font size
    /// (`fontAscentOverride`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascent: Option<f64>,
    /// The descent of the first available font in place of its own, as a part of the font size
    /// (`fontDescentOverride`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descent: Option<f64>,
    /// The letters stand without the spacing that the font brings for its size
    /// (`fontTracking: none`). A font whose spacing the measurer does not add has none to lose.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without_tracking: bool,
    /// The lines are as high as the ascent and the descent of their fonts, without the line gap
    /// (`fontLeading: none`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without_line_gap: bool,
    /// The line gap of the font lies under its line and is not rounded (`fontLeading: below`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_gap_below: bool,
}

fn one() -> f64 {
    1.0
}

fn is_one(value: &f64) -> bool {
    *value == 1.0
}

impl Default for GlyphShape {
    fn default() -> Self {
        Self {
            mark: None,
            scale_x: 1.0,
            skew_x: 0.0,
            fixed_advance: None,
            size: 1.0,
            whole_places: false,
            whole_advances: None,
            metrics: MetricsRounding::Nearest,
            ink_offset: 0.0,
            ascent: None,
            descent: None,
            without_tracking: false,
            without_line_gap: false,
            line_gap_below: false,
        }
    }
}

impl GlyphShape {
    /// The advance of a cluster of glyphs that the font gives `advance` at the size of the
    /// glyphs.
    pub fn advance(self, advance: f64) -> f64 {
        self.fixed_advance.unwrap_or(advance * self.scale_x)
    }

    /// The ascent and the descent of the first available font at `size`, whose own ones are
    /// `font`. Like `ascent-override` and `descent-override` of a web font, the style says
    /// nothing about a font that only stands in for a missing glyph.
    pub fn font_extent(self, font: (f64, f64), size: f64) -> (f64, f64) {
        let own = |part: Option<f64>, own: f64| part.map_or(own, |part| part * size);
        (own(self.ascent, font.0), own(self.descent, font.1))
    }
}

/// CSS Fonts 4 `font-synthesis-weight` and `font-synthesis-style`: whether a missing bold or
/// slanted face may be faked. Both may be by default.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontSynthesis {
    pub weight: bool,
    pub style: bool,
}

impl Default for FontSynthesis {
    fn default() -> Self {
        Self {
            weight: true,
            style: true,
        }
    }
}

impl FontSynthesis {
    pub fn is_allowed(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub font: TextFont,
    pub line_height: Option<f64>,
    pub white_space: String,
    pub overflow_wrap: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMeasure {
    pub width: f64,
    pub height: f64,
    pub ascent: f64,
}

/// Font-derived lengths in CSS pixels for one computed text style. Every field is
/// optional: a measurer that cannot prove a metric leaves it unknown rather than
/// approximating it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontMetrics {
    /// Advance width of U+0030 DIGIT ZERO (`ch`).
    pub zero_advance: Option<f64>,
    /// Font x-height (`ex`).
    pub x_height: Option<f64>,
    /// Font cap height (`cap`).
    pub cap_height: Option<f64>,
    /// Advance width of U+6C34 CJK UNIFIED IDEOGRAPH WATER (`ic`).
    pub water_advance: Option<f64>,
    /// Advance of the same character in vertical text.
    pub water_height: Option<f64>,
    /// The normal line height the measurer uses for this font.
    pub normal_line_height: Option<f64>,
    /// The part of the em box below the baseline (CSS Inline 3 §A.1): the font's typographic
    /// descent, scaled so that ascent and descent make one em. `None` when the measurer does
    /// not read those metrics.
    pub em_box_descent: Option<f64>,
    /// How far the tallest and the deepest glyph of the font reach over and under the
    /// baseline (OpenType `head` `yMax` and `yMin`).
    pub glyph_extent: Option<(f64, f64)>,
}

pub trait TextMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure;

    /// The measurer this one wraps. Every question a wrapper does not answer itself goes to
    /// that one, so a new method with a default needs no line in any wrapper.
    fn inner(&mut self) -> Option<&mut dyn TextMeasurer> {
        None
    }

    /// The measurer of horizontal text inside the vertical lines this one sets, when it sets
    /// vertical lines.
    fn horizontal(&mut self) -> Option<&mut dyn TextMeasurer> {
        self.inner()?.horizontal()
    }

    /// Whether the lines this measurer sets are vertical lines whose boxes align on the
    /// central baseline: in a vertical writing mode whose glyphs are not all sideways the
    /// dominant baseline is `central` (CSS Inline 3 §4.1, `dominant-baseline: auto`).
    fn central_baseline(&mut self) -> bool {
        match self.inner() {
            Some(inner) => inner.central_baseline(),
            None => false,
        }
    }

    /// The device pixels of the screen along one CSS pixel.
    fn device_scale(&mut self) -> f64 {
        self.inner().map_or(1.0, TextMeasurer::device_scale)
    }

    /// Whether the font draws a character in another way with an OpenType feature.
    fn has_glyph_for(&mut self, feature: &str, ch: char, style: &TextStyle) -> bool {
        match self.inner() {
            Some(inner) => inner.has_glyph_for(feature, ch, style),
            None => false,
        }
    }

    /// The selected fallback lacks the alternate that the primary face
    /// has for the sample. Check the whole grapheme, since a joining mark
    /// may move the base letter into a different font.
    fn fallback_lacks_alternate(
        &mut self,
        feature: &str,
        sample: char,
        cluster: &str,
        style: &TextStyle,
    ) -> bool {
        self.inner()
            .is_some_and(|inner| inner.fallback_lacks_alternate(feature, sample, cluster, style))
    }

    /// The places in a word, counted in characters, where the platform's own rules for this
    /// language tag allow a hyphen. `None` when the measurer has no such rules; the shared
    /// patterns decide then.
    fn hyphenation(&mut self, word: &str, language: &str) -> Option<Vec<usize>> {
        match self.inner() {
            Some(inner) => inner.hyphenation(word, language),
            None => None,
        }
    }

    /// Constant per-character advance for an entire ASCII word, when known.
    /// Contextual shapers keep the default so each prefix is measured in context. A wrapper
    /// answers this one itself: it may give characters another advance.
    fn uniform_ascii_advance(&self, _word: &str, _style: &TextStyle) -> Option<f64> {
        None
    }

    /// Ascent/descent contributions of the shaped text run for `line-height:
    /// normal`, when the platform measurer exposes them. Each used font's own
    /// leading is distributed before the contributions are united, so glyph
    /// fallback fonts can independently determine the maximum ascent and
    /// descent.
    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        match self.inner() {
            Some(inner) => inner.shaped_font_metrics(text, style),
            None => None,
        }
    }

    /// Raw ascent/descent metrics of the first available font in the style's
    /// font-family list, when the platform measurer exposes them. CSS explicit
    /// line-height layout uses only this font's metrics; glyph fallback fonts
    /// must not be mixed into the result. These metrics are independent of the
    /// CSS line-height and of the shaped text.
    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        match self.inner() {
            Some(inner) => inner.first_available_font_metrics(style),
            None => None,
        }
    }

    /// The horizontal ink of the glyph `text` shapes to, left and right of its pen origin in
    /// CSS px, when the measurer has the glyph's outline. A drop cap's box is its ink (CSS
    /// Inline 3 §7.5). Measurers without outlines keep the default `None`.
    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        match self.inner() {
            Some(inner) => inner.glyph_ink(text, style),
            None => None,
        }
    }

    /// Font-relative unit metrics for the same font data used by text measurement.
    /// Implementations leave metrics they cannot prove as `None`.
    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        match self.inner() {
            Some(inner) => inner.font_metrics(style),
            None => FontMetrics::default(),
        }
    }

    /// The average and the largest width of a character of the first available font, by which
    /// HTML §15.5.6 sizes a text field. `None` when the measurer does not know them.
    fn field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        match self.inner() {
            Some(inner) => inner.field_character_widths(style),
            None => None,
        }
    }

    /// Widths for drawing a field with a substitute face. They do not
    /// establish the intrinsic width of the original system control.
    fn fallback_field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner()?.fallback_field_character_widths(style)
    }

    /// The width and height in ems of a picture that only the operating system has. `None`
    /// when this platform does not have it.
    fn symbol_extent(
        &mut self,
        symbol: &dui_core::source_model::Symbol,
        weight: f64,
        variant: &str,
        scale: &str,
    ) -> Option<(f64, f64)> {
        match self.inner() {
            Some(inner) => inner.symbol_extent(symbol, weight, variant, scale),
            None => None,
        }
    }

    /// Reason the platform measurer cannot prove the normal line height for
    /// this style even though the style names font data it is responsible for.
    /// Measurers that are instead using their documented deterministic fallback
    /// keep the default `None`.
    fn normal_line_height_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        match self.inner() {
            Some(inner) => inner.normal_line_height_unknown_reason(style),
            None => None,
        }
    }

    /// Reason the platform measurer cannot prove the first available font's
    /// vertical metrics for this style even though the style names font data it
    /// is responsible for. The content area of a non-replaced inline box comes
    /// only from those metrics (CSS2 §10.6.1), so when the measurer exposes no
    /// proven value the box's rectangle cannot be proven either. Measurers that
    /// are instead using their documented deterministic fallback keep the
    /// default `None`.
    fn first_available_font_metrics_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        match self.inner() {
            Some(inner) => inner.first_available_font_metrics_unknown_reason(style),
            None => None,
        }
    }

    /// The advance of `ch` standing upright in a vertical line: the height of the font that
    /// draws it, its ascent and descent each rounded to whole pixels, as Chrome measures it.
    /// Measurers that cannot tell the font keep the default `None`.
    fn upright_advance(&mut self, ch: char, style: &TextStyle) -> Option<f64> {
        match self.inner() {
            Some(inner) => inner.upright_advance(ch, style),
            None => None,
        }
    }

    /// The formula constants of the first available font at the style's size, from its `MATH`
    /// table or made up from its other tables. Measurers that cannot read a font keep the
    /// default `None`.
    fn math_constants(&mut self, style: &TextStyle) -> Option<MathConstants> {
        self.inner()?.math_constants(style)
    }

    /// The forms the first available font of a style has for a sign of a formula along an axis,
    /// for a mirrored sign those of its pair. `None` without the glyph or the outlines.
    fn math_sign(
        &mut self,
        ch: char,
        style: &TextStyle,
        axis: SignAxis,
        right_to_left: bool,
    ) -> Option<Sign> {
        self.inner()?.math_sign(ch, style, axis, right_to_left)
    }

    /// The ink of `text` set on one line. Measurers without outlines keep the default `None`.
    fn math_ink(&mut self, text: &str, style: &TextStyle) -> Option<MathInk> {
        self.inner()?.math_ink(text, style)
    }

    /// How the vertical form of `ch` stands in its cell, when the face that draws it is known.
    fn upright_form(&mut self, ch: char, style: &TextStyle) -> Option<UprightForm> {
        self.inner()?.upright_form(ch, style)
    }
}

/// How a character stands in its cell of a vertical line, in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UprightForm {
    /// The horizontal advance of the form, which is centered on the line. It can differ from
    /// that of the form the character has in horizontal text.
    pub across: f64,
    /// How far it moves up in the form of half its length (`halt`): an opening bracket stands
    /// in the second half of its cell.
    pub rise: f64,
}

#[derive(Clone, Debug)]
pub struct DeterministicTextMeasurer {
    pub glyph_width_ratio: f64,
    pub wide_glyph_width_ratio: f64,
}

impl Default for DeterministicTextMeasurer {
    fn default() -> Self {
        Self {
            glyph_width_ratio: 0.52,
            wide_glyph_width_ratio: 1.0,
        }
    }
}

impl DeterministicTextMeasurer {
    fn grapheme_width(&self, ch: char, size: f64) -> f64 {
        let ratio = if ch.is_ascii() {
            self.glyph_width_ratio
        } else {
            self.wide_glyph_width_ratio
        };
        if ch.is_whitespace() {
            size * 0.28
        } else {
            size * ratio
        }
    }
}

impl TextMeasurer for DeterministicTextMeasurer {
    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        word.bytes().all(|b| b.is_ascii_graphic()).then(|| {
            let shape = style.font.glyphs.unwrap_or_default();
            let advance = self.grapheme_width('0', style.font.size.max(0.0) * shape.size);
            shape.advance(advance) + style.font.letter_spacing
        })
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let size = style.font.size.max(0.0);
        FontMetrics {
            zero_advance: Some(size * self.glyph_width_ratio),
            x_height: None,
            cap_height: None,
            water_advance: Some(size * self.wide_glyph_width_ratio),
            water_height: Some(size),
            normal_line_height: Some((size * 1.2).max(size)),
            em_box_descent: None,
            glyph_extent: None,
        }
    }

    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        let size = style.font.size.max(0.0);
        let spacing = style.font.letter_spacing;
        // A generic fixed-pitch face gives an ASCII space the same advance
        // as an ASCII glyph. This is still the deterministic estimate, never
        // evidence for any particular local or archived font.
        let family = style.font.family.split(',').next().unwrap_or("").trim();
        let fixed_pitch =
            family.eq_ignore_ascii_case("monospace") || family.eq_ignore_ascii_case("ui-monospace");
        let shape = style.font.glyphs.unwrap_or_default();
        let width_of = |value: &str| -> f64 {
            value
                .chars()
                .map(|ch| {
                    let glyph = if fixed_pitch && ch == ' ' { '0' } else { ch };
                    shape.advance(self.grapheme_width(glyph, size * shape.size)) + spacing
                })
                .sum()
        };
        measure_with_advances(text, style, available_width, |value| Some(width_of(value)))
            .expect("deterministic widths are always available")
    }
}

/// Distribute the leading of one inline font contribution over its ascent and
/// descent. The ascent half is floored and the descent receives the remainder,
/// matching the fixed-point line-layout behavior this model verifies against: Chrome 161
/// takes the line height in 1/64 px and drops what half of it has below that. Arial of 16px
/// moves down a pixel at 4.98px and 7px, not at 5px and 7px.
pub fn inline_leading_metrics(ascent: f64, descent: f64, line_height: f64) -> (f64, f64) {
    let leading = line_height - ascent - descent;
    let units = ((line_height * 64.0).round() - (ascent + descent) * 64.0) / 2.0;
    let ascent_leading = (units.trunc() / 64.0).floor();
    (ascent + ascent_leading, descent + leading - ascent_leading)
}

/// Keep whitespace, line heights and greedy word wrapping consistent for callers
/// supplying their own advances. Missing evidence invalidates the entire run.
pub fn measure_with_advances(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    width_of: impl FnMut(&str) -> Option<f64>,
) -> Option<TextMeasure> {
    let size = style.font.size.max(0.0);
    let line_height = (size * 1.2).max(size);
    measure_with_advances_impl(text, style, available_width, width_of, |_| {
        Some((line_height, line_height * 0.8))
    })
}

/// Variant of [`measure_with_advances`] for measurers that can prove the normal
/// line box of each final line. The callback receives the exact line text after
/// whitespace normalization, hard breaks and greedy wrapping, and returns its
/// normal line height and ascent. Explicit CSS line heights bypass the callback.
pub fn measure_with_advances_and_normal_metrics(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    width_of: impl FnMut(&str) -> Option<f64>,
    normal_line_metrics: impl FnMut(&str) -> Option<(f64, f64)>,
) -> Option<TextMeasure> {
    measure_with_advances_impl(text, style, available_width, width_of, normal_line_metrics)
}

fn measure_with_advances_impl(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    mut width_of: impl FnMut(&str) -> Option<f64>,
    mut normal_line_metrics: impl FnMut(&str) -> Option<(f64, f64)>,
) -> Option<TextMeasure> {
    let normalized = if style.white_space.starts_with("pre") || style.white_space == "break-spaces"
    {
        text.to_owned()
    } else {
        text.split([' ', '\t', '\n', '\r', '\x0c'])
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    // Callers supply shaped advances. Apply spacing after whitespace processing
    // to both tentative wraps and final lines, without changing cached glyphs.
    let mut width_of = |run: &str| {
        width_of(run)
            .map(|width| (width + word_spacing_advance(run, style.font.word_spacing)).max(0.0))
    };
    let mut lines: Vec<String> = Vec::new();
    let nowrap = style.white_space == "nowrap" || style.white_space == "pre";
    for hard_line in normalized.split('\n') {
        if nowrap || available_width.is_none() {
            lines.push(hard_line.to_owned());
            continue;
        }
        let limit = available_width.unwrap_or(f64::INFINITY);
        let mut current = String::new();
        for word in hard_line.split(' ') {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && width_of(&candidate)? > limit {
                lines.push(current);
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
    let explicit_line_height = style.line_height.map(|height| height.max(0.0));
    let mut max_width = 0.0f64;
    let mut height = 0.0;
    let mut ascent = 0.0f64;
    let mut uniform_line_height = None;
    let mut uniform_lines = true;
    for line in &lines {
        max_width = max_width.max(width_of(line)?);
        let (line_height, line_ascent) = if let Some(line_height) = explicit_line_height {
            (line_height, line_height * 0.8)
        } else {
            let (line_height, line_ascent) = normal_line_metrics(line)?;
            if !line_height.is_finite() || line_height < 0.0 || !line_ascent.is_finite() {
                return None;
            }
            (line_height, line_ascent)
        };
        match uniform_line_height {
            None => uniform_line_height = Some(line_height),
            Some(uniform) if uniform != line_height => uniform_lines = false,
            Some(_) => {}
        }
        height += line_height;
        ascent = ascent.max(line_ascent);
    }
    if uniform_lines && let Some(line_height) = uniform_line_height {
        height = line_height * lines.len() as f64;
    }
    Some(TextMeasure {
        width: max_width,
        height,
        ascent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_leading_is_counted_in_sixty_fourths_of_a_pixel() {
        // The top of 16px Arial over its line box in Chrome 161, with its ascent of 14 and
        // descent of 3.
        for (height, above) in [
            (4.5, -7.0),
            (4.96, -7.0),
            (4.98, -6.0),
            (5.0, -6.0),
            (7.0, -5.0),
        ] {
            assert_eq!(
                inline_leading_metrics(14.0, 3.0, height).0,
                14.0 + above,
                "{height}"
            );
        }
    }

    fn style(size: f64, line_height: f64) -> TextStyle {
        TextStyle {
            font: TextFont {
                family: "test".to_owned(),
                size,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
                word_spacing: 0.0,
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                ..Default::default()
            },
            line_height: Some(line_height),
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        }
    }

    #[test]
    fn word_spacing_uses_surviving_spaces_before_breaking_lines() {
        let mut m = DeterministicTextMeasurer::default();
        let mut s = style(10., 12.);
        let base = m.measure("a b", &s, None).width;
        s.font.word_spacing = 4.;
        assert_eq!(m.measure("a   b", &s, None).width, base + 4.);
        assert_eq!(m.measure("a b", &s, Some(base + 1.)).height, 24.);
        assert_eq!(m.measure("a\u{a0}b", &s, Some(base + 1.)).height, 12.);
        assert_eq!(word_spacing_advance("a\u{3000}b\u{200b}c", 4.), 0.);
        s.white_space = "pre".into();
        let expanded = m.measure("a  b", &s, None).width;
        s.font.word_spacing = -1.;
        assert!((expanded - m.measure("a  b", &s, None).width - 10.).abs() < 1e-6);
    }

    #[test]
    fn deterministic_measurer_wraps_at_words_not_inside_a_word() {
        let mut measurer = DeterministicTextMeasurer::default();
        let measured = measurer.measure("aa bb", &style(10.0, 12.0), Some(20.0));
        assert_eq!(measured.height, 24.0);
        assert!(measured.width <= 20.0);
        let one_line = measurer.measure("abcdef", &style(10.0, 12.0), Some(10.0));
        assert_eq!(one_line.height, 12.0);
    }

    #[test]
    fn deterministic_measurement_is_repeatable() {
        let mut first = DeterministicTextMeasurer::default();
        let mut second = DeterministicTextMeasurer::default();
        let style = style(13.0, 18.0);
        assert_eq!(
            first.measure("deterministic text", &style, Some(80.0)),
            second.measure("deterministic text", &style, Some(80.0))
        );
    }

    #[test]
    fn normal_metrics_apply_to_each_generated_line() {
        let mut text_style = style(10.0, 12.0);
        text_style.line_height = None;
        let measured = measure_with_advances_and_normal_metrics(
            "aa bb",
            &text_style,
            Some(25.0),
            |text| Some(text.chars().count() as f64 * 10.0),
            |line| {
                if line == "aa" {
                    Some((10.0, 8.0))
                } else {
                    Some((20.0, 16.0))
                }
            },
        )
        .expect("measurement");
        assert_eq!(measured.width, 20.0);
        assert_eq!(measured.height, 30.0);
        assert_eq!(measured.ascent, 16.0);
    }

    #[test]
    fn explicit_line_height_bypasses_normal_metrics() {
        let text_style = style(10.0, 12.0);
        let measured = measure_with_advances_and_normal_metrics(
            "aa bb",
            &text_style,
            Some(25.0),
            |text| Some(text.chars().count() as f64 * 10.0),
            |_| panic!("normal metrics are not needed for an explicit line height"),
        )
        .expect("measurement");
        assert_eq!(measured.height, 24.0);
        assert_eq!(measured.ascent, 12.0 * 0.8);
    }
}

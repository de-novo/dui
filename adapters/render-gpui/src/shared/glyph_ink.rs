//! The ink of a line of text: its fill and its stroke, in the order `paint-order` names (CSS
//! Fill and Stroke 3 §5 applies SVG 2 §13.8 to text).
//!
//! GPUI draws a glyph as its font has it. Glyphs in another form, strokes and text without
//! subpixel smoothing are drawn from the outlines of the glyphs where those are known, and
//! from their coverage elsewhere.

use super::style_values::{Values, color_value, keyword, with_opacity};
use crate::{
    glyph_hinting::Hinting,
    glyph_outline::{self, Form, Ink, Line, Placement, Synthesis},
    glyph_paint::Edges,
    glyph_tone::thickened_by_gpui,
    hsla,
};
use dui_layout::TextStyle;
use gpui::{App, Font, FontId, Pixels, Point, ShapedLine, TextRun, Window};

/// The largest text, in device pixels, that Chrome draws from cached glyphs with the tone of
/// text. It fills the outlines of larger glyphs like any other shape.
pub(crate) const LARGEST_GLYPH: f32 = 256.0;

#[derive(Clone, Copy)]
pub(super) struct GlyphInk<'a> {
    pub line: &'a ShapedLine,
    /// The runs the line was shaped from.
    pub runs: &'a [TextRun],
    pub style: &'a TextStyle,
    /// The style of the element the text belongs to.
    pub owner: &'a Values,
    pub origin: Point<Pixels>,
    pub opacity: f32,
    /// The text color, which a stroke without a color of its own takes.
    pub color: u32,
    pub fill: u32,
    /// The painted size of one CSS pixel.
    pub scale: f32,
}

/// The faces of the runs of a line, and the form each run is drawn in when it is not the
/// one of its face.
struct Outlines {
    fonts: Vec<(FontId, Font)>,
    forms: Option<Vec<Form>>,
}

impl Outlines {
    fn new(
        (line, runs): (&ShapedLine, &[TextRun]),
        style: &TextStyle,
        synthesis: Synthesis,
        device: f32,
        (window, cx): (&Window, &App),
    ) -> Self {
        let system = window.text_system();
        let fonts: Vec<_> = runs
            .iter()
            .map(|run| (system.resolve_font(&run.font), run.font.clone()))
            .collect();
        let font = &style.font;
        let wanted = (font.weight, font.italic);
        let forms = glyph_outline::forms(line, &fonts, font.glyphs, synthesis, wanted, device, cx);
        Self { fonts, forms }
    }
}

/// Whether a line may have glyphs in another form than the one of their face, whatever the
/// style lets a missing face be made up from.
pub(super) fn may_change_form(
    line: (&ShapedLine, &[TextRun]),
    style: &TextStyle,
    device: f32,
    window: (&Window, &App),
) -> bool {
    let any = Synthesis {
        bold: true,
        italic: true,
    };
    Outlines::new(line, style, any, device, window)
        .forms
        .is_some()
}

impl GlyphInk<'_> {
    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        let outlines = Outlines::new(
            (self.line, self.runs),
            self.style,
            synthesis(self.owner),
            window.scale_factor(),
            (window, cx),
        );
        let stroke_first = crate::effects::stroke_first(self.owner);
        if stroke_first {
            self.paint_stroke(&outlines, window, cx);
        }
        self.paint_fill(&outlines, window, cx);
        if !stroke_first {
            self.paint_stroke(&outlines, window, cx);
        }
    }

    fn paint_fill(&self, outlines: &Outlines, window: &mut Window, cx: &mut App) {
        if self.paint_own_fill(outlines, window, cx) {
            return;
        }
        let height = self.line.ascent + self.line.descent;
        let ink = with_opacity(hsla(self.fill), self.opacity);
        crate::transform::line(self.line, self.origin, height, ink, window, cx);
    }

    /// Fills each run in its own form, from the coverage of the plain glyphs. A run whose face
    /// has what the style asks for stays as it is.
    fn paint_forms(
        &self,
        fonts: &[(FontId, Font)],
        forms: &[Form],
        window: &mut Window,
        cx: &mut App,
    ) {
        let ink = self.packed(self.fill);
        for (at, form) in forms.iter().enumerate() {
            let line = glyph_outline::only_run(self.line, at);
            let part = GlyphInk {
                line: &line,
                ..*self
            };
            if *form == Form::default()
                || !glyph_outline::paint_coverage(&line, *form, self.origin, ink, window, cx)
            {
                let plain = Outlines {
                    fonts: fonts.to_vec(),
                    forms: None,
                };
                part.paint_fill(&plain, window, cx);
            }
        }
    }

    /// Fills the glyphs when they are not simply those of the font. Returns whether it did.
    fn paint_own_fill(&self, outlines: &Outlines, window: &mut Window, cx: &mut App) -> bool {
        let ink = self.packed(self.fill);
        if let Some(forms) = &outlines.forms {
            if !self.paint_outlines(outlines, Ink::Fill, ink, window, cx) {
                self.paint_forms(&outlines.fonts, forms, window, cx);
            }
            return true;
        }
        self.report_unknown_face(outlines, cx);
        // The toolkits that fit outlines fill them without the tone of macOS.
        if (self.hinting().is_some() || self.free())
            && keyword(self.owner, "glyphSmoothing") != Some("none")
            && !crate::transform::active()
            && self.paint_outlines(outlines, Ink::Fill, ink, window, cx)
        {
            return true;
        }
        if let Some(fill) = subpixel_fill(
            keyword(self.owner, "glyphPlacement"),
            keyword(self.owner, "glyphSmoothing"),
        ) && !crate::transform::active()
            && self.paint_placed(outlines, fill, Placement::Subpixel, ink, window, cx)
        {
            return true;
        }
        let edges = match keyword(self.owner, "glyphSmoothing") {
            Some("none") => Edges::Hard,
            Some("grayscale") => Edges::Plain,
            Some(_) | None
                if f32::from(self.line.font_size) * window.scale_factor() > LARGEST_GLYPH =>
            {
                Edges::Plain
            }
            Some(_) | None if thickened_by_gpui(ink) => Edges::Toned,
            Some(_) | None => return false,
        };
        if crate::transform::active() {
            return false;
        }
        (edges == Edges::Plain && self.paint_outlines(outlines, Ink::Fill, ink, window, cx))
            || crate::glyph_paint::paint_glyphs(self.line, edges, self.origin, ink, window, cx)
    }

    /// Names the values that need the outlines of the glyphs when the font file of one is not
    /// known. The browser viewer never knows it, and says so for every text.
    #[cfg(not(target_family = "wasm"))]
    fn report_unknown_face(&self, outlines: &Outlines, cx: &App) {
        let fitted = matches!(self.hinting(), Some(Hinting::Slight | Hinting::Full));
        let placed = matches!(
            keyword(self.owner, "glyphPlacement"),
            Some("free" | "subpixel")
        );
        if !(fitted || placed) || glyph_outline::knows_faces(self.line, &outlines.fonts, cx) {
            return;
        }
        for (asked, property) in [(fitted, "glyphHinting"), (placed, "glyphPlacement")] {
            if asked {
                crate::raster::report(property, "the font file of a glyph was not found");
            }
        }
    }

    #[cfg(target_family = "wasm")]
    fn report_unknown_face(&self, _: &Outlines, _: &App) {}

    fn paint_stroke(&self, outlines: &Outlines, window: &mut Window, cx: &App) {
        let width = match self.owner.get("textStrokeWidth") {
            Some(crate::RValue::Length(crate::LengthValue::Px(width))) if *width > 0.0 => {
                *width * self.scale
            }
            Some(_) | None => return,
        };
        let color = color_value(self.owner, "textStrokeColor").unwrap_or(self.color);
        let color = self.packed(color);
        if !self.paint_outlines(
            outlines,
            Ink::Stroke(Line::mitered(width)),
            color,
            window,
            cx,
        ) {
            crate::glyph_paint::paint_stroke(self.line, self.origin, width, color, window, cx);
        }
    }

    fn paint_outlines(
        &self,
        outlines: &Outlines,
        ink: Ink,
        color: u32,
        window: &mut Window,
        cx: &App,
    ) -> bool {
        let placement = if self.free() {
            Placement::Free
        } else {
            Placement::Normal
        };
        self.paint_placed(outlines, ink, placement, color, window, cx)
    }

    fn paint_placed(
        &self,
        outlines: &Outlines,
        ink: Ink,
        placement: Placement,
        color: u32,
        window: &mut Window,
        cx: &App,
    ) -> bool {
        glyph_outline::paint(
            self.line,
            &outlines.fonts,
            outlines.forms.as_deref(),
            (ink, self.hinting().unwrap_or_default(), placement),
            self.origin,
            color,
            window,
            cx,
        )
    }

    /// Whether the glyphs stand at their places on both axes.
    fn free(&self) -> bool {
        keyword(self.owner, "glyphPlacement") == Some("free")
    }

    fn hinting(&self) -> Option<Hinting> {
        Hinting::of(keyword(self.owner, "glyphHinting"))
    }

    /// A color with the opacity of the text in its alpha.
    fn packed(&self, color: u32) -> u32 {
        let alpha = f32::from(color as u8) * self.opacity.clamp(0.0, 1.0);
        (color & 0xffffff00) | alpha.round() as u32
    }
}

/// What the style lets a missing face be made up from.
fn synthesis(owner: &Values) -> Synthesis {
    Synthesis {
        bold: keyword(owner, "fontSynthesisWeight") != Some("none"),
        italic: match keyword(owner, "fontSynthesisStyle") {
            Some("none") => false,
            Some("oblique-only") => {
                keyword(owner, "fontStyle").is_some_and(|style| style != "italic")
            }
            Some(_) | None => true,
        },
    }
}

/// An exact horizontal origin does not imply that the glyph should be thickened.
fn subpixel_fill(placement: Option<&str>, smoothing: Option<&str>) -> Option<Ink> {
    (placement == Some("subpixel")).then_some(match smoothing {
        Some("grayscale") => Ink::Fill,
        Some("none") => Ink::Hard,
        Some(_) | None => Ink::Text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subpixel_placement_respects_the_selected_smoothing() {
        assert_eq!(subpixel_fill(None, None), None);
        assert_eq!(subpixel_fill(None, Some("grayscale")), None);
        assert_eq!(subpixel_fill(Some("free"), Some("grayscale")), None);
        let exact = Some("subpixel");
        assert_eq!(subpixel_fill(exact, None), Some(Ink::Text));
        assert_eq!(subpixel_fill(exact, Some("subpixel")), Some(Ink::Text));
        assert_eq!(subpixel_fill(exact, Some("grayscale")), Some(Ink::Fill));
        assert_eq!(subpixel_fill(exact, Some("none")), Some(Ink::Hard));
    }
}

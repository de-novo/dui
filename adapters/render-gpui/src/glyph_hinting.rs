//! `glyphHinting`: glyph outlines fitted to the pixels they are drawn on.
//!
//! GTK 4.24 draws `slight` as FreeType's light automatic fitting, which moves outlines only up
//! and down, and `medium` and `full` as its normal one, which fits stems across too. `skrifa`
//! does the same to an outline. The test compares it with pictures of GTK 4.24.1.

/// How far the outlines are fitted.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Hinting {
    #[default]
    None,
    Slight,
    Full,
}

impl Hinting {
    /// What a value of the property asks for, or `None` for the way of the text system.
    pub(crate) fn of(value: Option<&str>) -> Option<Self> {
        match value? {
            "none" => Some(Self::None),
            "slight" => Some(Self::Slight),
            "medium" | "full" => Some(Self::Full),
            _ => None,
        }
    }
}

/// Whether the painter draws a value, and why not.
pub(crate) fn support(value: Option<&str>) -> Result<(), &'static str> {
    if cfg!(target_family = "wasm") && Hinting::of(value).is_some() {
        return Err("the browser gives no glyph outlines to fit to the pixels");
    }
    Ok(())
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use fitted::Fitted;

#[cfg(not(target_family = "wasm"))]
mod fitted {
    use super::Hinting;
    use skrifa::{
        FontRef, GlyphId, MetadataProvider,
        instance::{LocationRef, Size},
        outline::{
            DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
        },
    };
    use ttf_parser::OutlineBuilder;

    /// A face at one size, ready to fit its glyphs.
    pub(crate) struct Fitted(HintingInstance);

    /// Hands an outline on to a builder of the other font library.
    struct To<'a>(&'a mut dyn OutlineBuilder);

    impl OutlinePen for To<'_> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to(x, y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to(x, y);
        }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            self.0.quad_to(cx, cy, x, y);
        }
        fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
            self.0.curve_to(cx0, cy0, cx1, cy1, x, y);
        }
        fn close(&mut self) {
            self.0.close();
        }
    }

    impl Fitted {
        /// `size` is in device pixels.
        pub(crate) fn new(data: &[u8], index: u32, size: f32, hinting: Hinting) -> Option<Self> {
            let (engine, mode) = match hinting {
                Hinting::None => return None,
                Hinting::Slight => (Engine::Auto(None), SmoothMode::Light),
                Hinting::Full => (Engine::AutoFallback, SmoothMode::Normal),
            };
            let font = FontRef::from_index(data, index).ok()?;
            let options = HintingOptions {
                engine,
                target: Target::from(mode),
            };
            let place = LocationRef::default();
            HintingInstance::new(&font.outline_glyphs(), Size::new(size), place, options)
                .ok()
                .map(Self)
        }

        /// The fitted outline of a glyph in device pixels, upwards from the baseline.
        pub(crate) fn outline(
            &self,
            data: &[u8],
            index: u32,
            glyph: u32,
            pen: &mut dyn OutlineBuilder,
        ) -> Option<()> {
            let font = FontRef::from_index(data, index).ok()?;
            let outline = font.outline_glyphs().get(GlyphId::new(glyph))?;
            let settings = DrawSettings::hinted(&self.0, false);
            outline.draw(settings, &mut To(pen)).ok()?;
            Some(())
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use ttf_parser::OutlineBuilder;

    /// Where the upright edges of an outline of straight lines stand, and how high its points.
    #[derive(Default)]
    struct Edges {
        at: (f32, f32),
        across: Vec<f32>,
        up: Vec<f32>,
    }

    impl OutlineBuilder for Edges {
        fn move_to(&mut self, x: f32, y: f32) {
            self.up.push(y);
            self.at = (x, y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            if x == self.at.0 {
                self.across.push(x);
            }
            self.up.push(y);
            self.at = (x, y);
        }
        fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
            self.at = (x, y);
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
            self.at = (x, y);
        }
        fn close(&mut self) {}
    }

    /// How far the sides, and the foot and the top, of an `H` are from whole pixels.
    fn off(hinting: Hinting) -> [f32; 2] {
        let data = damascene_fonts_roboto::ROBOTO_REGULAR;
        let glyph = ttf_parser::Face::parse(data, 0)
            .expect("font")
            .glyph_index('H')
            .expect("glyph");
        let mut edges = Edges::default();
        Fitted::new(data, 0, 14.4, hinting)
            .expect("face")
            .outline(data, 0, u32::from(glyph.0), &mut edges)
            .expect("outline");
        let off = |place: f32| (place - place.round()).abs();
        assert!(!edges.across.is_empty() && !edges.up.is_empty());
        // The baseline and the top; the crossbar may lie between two pixels.
        let top = edges.up.iter().copied().fold(0.0, f32::max);
        let foot = edges.up.iter().copied().fold(top, f32::min);
        let side = edges
            .across
            .iter()
            .copied()
            .fold(0.0, |most, at| off(at).max(most));
        [side, off(top).max(off(foot))]
    }

    #[test]
    fn slight_fitting_moves_edges_only_up_and_down() {
        let [across, up] = off(Hinting::Slight);
        assert!(up < 0.02 && across > 0.05, "{across} {up}");
        assert!(off(Hinting::Full)[1] < 0.02);
    }

    #[test]
    fn each_word_is_a_way_to_fit() {
        assert_eq!(Hinting::of(Some("medium")), Some(Hinting::Full));
        assert_eq!(Hinting::of(Some("none")), Some(Hinting::None));
        assert_eq!(Hinting::of(Some("auto")), None);
    }
}

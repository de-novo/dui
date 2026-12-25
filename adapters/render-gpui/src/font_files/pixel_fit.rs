//! Leaves the glyphs of a face as they were drawn, at every size.
//!
//! GPUI's text system for the browser always asks for glyphs that are fitted to whole pixels.
//! That rounds heights, such as the height of small letters, and leaves widths alone, so a
//! page that is shown smaller has letters pressed flat. Chrome on macOS does not fit glyphs and
//! neither does the text system of macOS, which draws for the native viewer.
//!
//! A face can say itself that it is not to be fitted: `INSTCTRL` with selector 1 in its control
//! value program turns the instructions of all glyphs off (OpenType, "The TrueType Instruction
//! Set", "Instruction execution control"). Outlines of a CFF table have no such program and are
//! written as TrueType outlines first.

use super::{
    outlines,
    sfnt::{Tables, set_u16, u16_at},
};
use std::borrow::Cow;

/// `PUSHB[1] 1 1`, then `INSTCTRL[]`: the value and the selector.
const NO_INSTRUCTIONS: [u8; 4] = [0xB1, 1, 1, 0x8E];

/// What only the instructions of glyphs use, so nothing any more.
const FOR_INSTRUCTIONS: [&[u8; 4]; 3] = [b"fpgm", b"cvt ", b"cvar"];

/// Where `maxp` has the most values that a program puts on the stack.
const STACK: usize = 24;

/// Keeps the glyphs of the face in `file`, which `tables` were read from, off the pixel grid.
/// A face of pictures only has nothing to fit.
pub(super) fn leave_out(file: &[u8], tables: &mut Tables) -> Result<(), String> {
    if tables.get(b"glyf").is_none() {
        if tables.get(b"CFF ").or(tables.get(b"CFF2")).is_none() {
            return Ok(());
        }
        outlines::as_truetype(file, tables)?;
    }
    for tag in FOR_INSTRUCTIONS {
        tables.tables.remove(tag);
    }
    let maxp = tables
        .get_mut(b"maxp")
        .ok_or("the font has no maxp table")?;
    let stack = u16_at(maxp, STACK).ok_or("the maxp table is too short for outlines")?;
    set_u16(maxp, STACK, stack.max(2));
    tables.tables.insert(*b"prep", NO_INSTRUCTIONS.to_vec());
    Ok(())
}

/// The font `file` with its glyphs left as they were drawn, for the text system of the browser.
/// A file that cannot be changed stays as it is: text that is pressed flat is better than none.
/// So does a collection, any face of which may have the characters that it was fetched for.
pub fn without_pixel_fit(file: Cow<'static, [u8]>) -> Cow<'static, [u8]> {
    if file.starts_with(b"ttcf") {
        return file;
    }
    let changed = Tables::read(&file, 0).and_then(|mut tables| {
        leave_out(&file, &mut tables)?;
        Ok(tables.write())
    });
    changed.map_or(file, Cow::Owned)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::font_files::tests::fixture;
    use skrifa::{
        FontRef, GlyphId, MetadataProvider,
        instance::{LocationRef, Size},
        outline::{DrawSettings, HintingInstance, HintingOptions, OutlinePen},
    };

    /// The heights that an outline reaches.
    #[derive(Default)]
    struct Heights(Vec<f32>);

    impl OutlinePen for Heights {
        fn move_to(&mut self, _: f32, y: f32) {
            self.0.push(y);
        }
        fn line_to(&mut self, _: f32, y: f32) {
            self.0.push(y);
        }
        fn quad_to(&mut self, _: f32, _: f32, _: f32, y: f32) {
            self.0.push(y);
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, y: f32) {
            self.0.push(y);
        }
        fn close(&mut self) {}
    }

    /// How high the small letter x of `file` is at `size`, for who asks for fitted glyphs and
    /// for who does not.
    fn heights(file: &[u8], size: f32) -> (f32, f32) {
        let font = FontRef::new(file).expect("a font");
        let glyphs = font.outline_glyphs();
        let letter = font.charmap().map('x').expect("the letter");
        let size = Size::new(size);
        let fitting = HintingInstance::new(
            &glyphs,
            size,
            LocationRef::default(),
            HintingOptions::default(),
        )
        .expect("an instance");
        let height = |settings: DrawSettings<'_>| {
            let mut heights = Heights::default();
            let glyph = glyphs.get(GlyphId::new(letter.to_u32())).expect("a glyph");
            glyph.draw(settings, &mut heights).expect("an outline");
            heights.0.into_iter().fold(0.0, f32::max)
        };
        let plain = DrawSettings::unhinted(size, LocationRef::default());
        (height((&fitting).into()), height(plain))
    }

    /// Checks 40 sizes and returns at how many of them the file as it is would be fitted.
    fn keeps_its_heights(file: Vec<u8>) -> usize {
        let changed = without_pixel_fit(Cow::Owned(file.clone()));
        assert_ne!(changed, file);
        let sizes = (0..40).map(|step| 6.0 + step as f32 * 0.35);
        sizes
            .filter(|&size| {
                let (before, plain) = heights(&file, size);
                let (asked, after) = heights(&changed, size);
                assert_eq!(asked, after, "at {size} pixels");
                assert!((after - plain).abs() < 0.05, "{after} for {plain}");
                (before - plain).abs() > 0.1
            })
            .count()
    }

    #[test]
    fn letters_keep_their_height_at_every_size() {
        for file in crate::web_faces() {
            assert!(keeps_its_heights(file.to_vec()) > 10);
        }
        assert!(keeps_its_heights(fixture("DuiTestSans-Regular.ttf")) > 10);
    }

    /// The letters of this face stand on whole pixels already: it is about the outlines only.
    #[test]
    fn letters_of_cff_outlines_keep_their_height_too() {
        keeps_its_heights(fixture("DuiTestCff.otf"));
    }

    #[test]
    fn a_file_that_is_no_single_font_stays_as_it_is() {
        for file in [&b"no font"[..], b"ttcf and its faces"] {
            assert_eq!(without_pixel_fit(Cow::Borrowed(file)), file);
        }
    }
}

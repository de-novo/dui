//! Cosmic text starts a new shaping buffer at each breakable space. Chrome shapes
//! DOM text through those spaces. Restore the missing pair advances before applying
//! tracking, both when fitting a line and when positioning its glyphs. Canvas text
//! keeps the platform's word-by-word advances.

use super::{font_families::platform_sans, text_font::bundled_face};
use crate::page_fonts::{prepared_face, prepared_file};
use gpui::{Font, LineLayout, ShapedGlyphs, ShapedLine, TextRun, WindowTextSystem, px};
use harfrust::{Feature, FontRef, ShaperData, Tag, UnicodeBuffer};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Weak},
};

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum Face {
    Bundled(usize),
    Page(usize),
}

impl Face {
    fn resolve(font: &Font) -> Option<Self> {
        if font
            .features
            .0
            .iter()
            .any(|(tag, value)| tag == "kern" && *value == 0)
        {
            return None;
        }
        if font.family == platform_sans() {
            let italic = font.style != gpui::FontStyle::Normal;
            Some(Self::Bundled(bundled_face(font.weight.0, italic).0))
        } else {
            prepared_face(&font.family).map(Self::Page)
        }
    }

    fn pair(self, left: char, right: char) -> Option<Pair> {
        let file;
        let bytes = match self {
            Self::Bundled(i) => crate::web_faces()[i],
            Self::Page(i) => {
                file = prepared_file(i)?;
                &file
            }
        };
        let font = FontRef::new(bytes).ok()?;
        let data = ShaperData::new(&font);
        let shaper = data.shaper(&font).build();
        let mut text = String::new();
        text.push(left);
        text.push(right);
        let shape = |features: &[Feature]| {
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&text);
            buffer.guess_segment_properties();
            shaper.shape(buffer, features)
        };
        let on = shape(&[]);
        let off = shape(&[Feature::new(Tag::new(b"kern"), 0, ..)]);
        let ids = |glyphs: &harfrust::GlyphBuffer| match glyphs.glyph_infos() {
            [a, b] if a.glyph_id != 0 && b.glyph_id != 0 => Some((a.glyph_id, b.glyph_id)),
            _ => None,
        };
        let glyphs = ids(&on)?;
        if ids(&off)? != glyphs {
            return None;
        }
        let a = on.glyph_positions();
        let b = off.glyph_positions();
        let em = shaper.units_per_em() as f32;
        let shift = (a[0].x_advance - b[0].x_advance) as f32 / em;
        let advance = shift + (a[1].x_advance - b[1].x_advance) as f32 / em;
        let first = (a[0].x_offset - b[0].x_offset) as f32 / em;
        let second = shift + (a[1].x_offset - b[1].x_offset) as f32 / em;
        (advance != 0. || first != 0. || second != 0.).then_some(Pair {
            glyphs,
            first,
            second,
            advance,
        })
    }
}

#[derive(Clone, Copy)]
struct Pair {
    glyphs: (u32, u32),
    first: f32,
    second: f32,
    advance: f32,
}

type Pairs = HashMap<(Face, char, char), Option<Pair>>;
thread_local! {
    static PAIRS: RefCell<Pairs> = RefCell::default();
}

pub(super) fn shape(
    system: &WindowTextSystem,
    text: &str,
    size: f32,
    runs: &[TextRun],
) -> ShapedLine {
    let mut line = system.shape_line(text.to_owned().into(), px(size), runs, None);
    mark_plain_outlines(&mut line, runs, system);
    position(&mut line, runs, system);
    super::emoji::reserve(&mut line);
    line
}

// Core Text may return a previous ID for the same face under a different
// cascade list. GPUI clears its reverse lookup when more fonts are added,
// but IDs still belong to the same platform text system.
#[derive(Default)]
struct ColourFaces {
    system: Weak<gpui::TextSystem>,
    layers: HashMap<gpui::FontId, Rc<[bool]>>,
}

impl ColourFaces {
    fn for_system(
        &mut self,
        system: &Arc<gpui::TextSystem>,
    ) -> &mut HashMap<gpui::FontId, Rc<[bool]>> {
        if !self.system.ptr_eq(&Arc::downgrade(system)) {
            self.layers.clear();
            self.system = Arc::downgrade(system);
        }
        &mut self.layers
    }
}

thread_local! {
    static COLOUR_FACES: RefCell<ColourFaces> = RefCell::default();
}

fn run_layers(
    system: &WindowTextSystem,
    source: &[TextRun],
    id: gpui::FontId,
) -> Option<Rc<[bool]>> {
    COLOUR_FACES.with_borrow_mut(|faces| {
        let known = faces.for_system(system);
        for run in source {
            let Some(layers) = crate::page_fonts::colour_layers(&run.font.family) else {
                continue;
            };
            let requested = system.resolve_font(&run.font);
            // A missing family can resolve to an installed fallback. Only
            // remember a direct match, never an inferred fallback ID.
            if let std::collections::hash_map::Entry::Vacant(entry) = known.entry(requested)
                && system
                    .get_font_for_id(requested)
                    .is_some_and(|font| font.family == run.font.family)
            {
                entry.insert(layers);
            }
        }
        known.get(&id).cloned().or_else(|| {
            let actual = system.get_font_for_id(id)?;
            crate::page_fonts::colour_layers(&actual.family)
        })
    })
}

// A platform may flag a whole colour font as emoji. A glyph with no
// layers needs the usual text fill and subpixel placement. Never apply a
// source face's glyph indices to a substituted font.
fn mark_plain_outlines(line: &mut ShapedLine, source: &[TextRun], system: &WindowTextSystem) {
    let mut changed = None;
    for (i, run) in line.runs.iter().enumerate() {
        if !run.glyphs.iter().any(|g| g.is_emoji) {
            continue;
        }
        let Some(layers) = run_layers(system, source, run.font_id) else {
            continue;
        };
        let plain =
            |g: &gpui::ShapedGlyph| g.is_emoji && layers.get(g.id.0 as usize) == Some(&false);
        if run.glyphs.iter().any(plain) {
            let runs = changed.get_or_insert_with(|| line.runs.clone());
            let mut glyphs = std::mem::take(&mut runs[i].glyphs).into_vec();
            for glyph in &mut glyphs {
                if plain(glyph) {
                    glyph.is_emoji = false;
                }
            }
            runs[i].glyphs = ShapedGlyphs::from_vec(glyphs);
        }
    }
    if let Some(runs) = changed {
        **line = Arc::new(LineLayout {
            width: line.width,
            runs,
            font_size: line.font_size,
            ascent: line.ascent,
            descent: line.descent,
            len: line.len,
        });
    }
}

fn position(line: &mut ShapedLine, runs: &[TextRun], system: &WindowTextSystem) {
    if !crate::installed_fonts::web_fonts() || !line.text.contains(' ') {
        return;
    }
    // Look up only the font of the source run containing the glyph. The
    // platform can substitute another font, in which case leave it alone.
    let mut end = 0;
    let ends: Vec<_> = runs
        .iter()
        .map(|r| {
            end += r.len;
            end
        })
        .collect();
    let mut changes = Vec::new();
    PAIRS.with_borrow_mut(|pairs| {
        for (i, run) in line.runs.iter().enumerate() {
            let Some(first) = run.glyphs.first() else {
                continue;
            };
            let index = ends.partition_point(|end| *end <= first.index);
            let Some(face) = runs
                .get(index)
                .filter(|r| system.resolve_font(&r.font) == run.font_id)
                .and_then(|r| Face::resolve(&r.font))
            else {
                continue;
            };
            for (j, pair) in run.glyphs.windows(2).enumerate() {
                let (a, b) = (&pair[0], &pair[1]);
                if b.index >= ends[index]
                    || a.index >= b.index
                    || (line.text.as_bytes().get(a.index) != Some(&b' ')
                        && line.text.as_bytes().get(b.index) != Some(&b' '))
                {
                    continue;
                }
                let Some(left) = line.text.get(..b.index).and_then(|s| s.chars().next_back())
                else {
                    continue;
                };
                let Some(right) = line.text.get(b.index..).and_then(|s| s.chars().next()) else {
                    continue;
                };
                if a.index + left.len_utf8() != b.index {
                    continue;
                }
                if pairs.len() == 4096 {
                    pairs.clear();
                }
                if let Some(p) = *pairs
                    .entry((face, left, right))
                    .or_insert_with(|| face.pair(left, right))
                    && p.glyphs == (a.id.0, b.id.0)
                {
                    changes.push(((i, j + 1), p));
                }
            }
        }
    });
    if changes.is_empty() {
        return;
    }
    let mut changes = changes.into_iter().peekable();
    let mut runs = line.runs.clone();
    let mut offset = 0.;
    let size = f32::from(line.font_size);
    for (i, run) in runs.iter_mut().enumerate() {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for j in 0..glyphs.len() {
            glyphs[j].position.x += px(offset);
            if let Some((_, p)) = changes.next_if(|(index, _)| *index == (i, j)) {
                glyphs[j - 1].position.x += px(p.first * size);
                glyphs[j].position.x += px(p.second * size);
                offset += p.advance * size;
            }
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    **line = Arc::new(LineLayout {
        width: line.width + px(offset),
        runs,
        font_size: line.font_size,
        ascent: line.ascent,
        descent: line.descent,
        len: line.len,
    });
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use gpui::{PlatformTextSystem, TextSystem};
    use std::borrow::Cow;

    fn web_system() -> WindowTextSystem {
        crate::installed_fonts::WEB_TEST.set(true);
        let platform = Arc::new(
            gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"),
        );
        platform
            .add_fonts(crate::web_faces().map(Cow::Borrowed).into())
            .expect("fonts");
        WindowTextSystem::new(Arc::new(TextSystem::new(platform)))
    }

    #[test]
    fn colour_glyph_ids_survive_font_registration_but_never_cross_text_systems() {
        let one = web_system();
        let two = web_system();
        let mut faces = ColourFaces::default();
        let id = gpui::FontId(7);
        faces.for_system(&one).insert(id, Rc::from([false, true]));
        one.add_fonts(Vec::new()).expect("refresh font cache");
        assert_eq!(
            faces.for_system(&one).get(&id).map(Rc::as_ref),
            Some([false, true].as_slice())
        );
        assert!(!faces.for_system(&two).contains_key(&id));
        crate::installed_fonts::WEB_TEST.set(false);
    }

    #[test]
    fn a_missing_emoji_is_one_placeholder_at_the_shared_advance() {
        let system = web_system();
        let shape_text = |text: &str| {
            let style = dui_layout::TextStyle::default();
            let runs = super::super::text_runs::styled_runs(&system, text, &style, true);
            shape(&system, text, 14., &runs)
        };
        for text in ["👋🏼", "✌🏼", "👨‍👩‍👧‍👦", "🇰🇷", "😄"] {
            let line = shape_text(text);
            assert_eq!(line.width, px(18.), "{text} {line:?}");
            assert_eq!(line.runs.iter().flat_map(|r| &r.glyphs).count(), 1);
            assert_eq!(line.runs[0].glyphs[0].id, gpui::GlyphId(0));
        }
        let pair = shape_text("👋🏼✌🏼x");
        assert_eq!(pair.width, px(36.) + shape_text("x").width);
        assert_eq!(
            pair.runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .last()
                .expect("x")
                .position
                .x,
            px(36.)
        );
        crate::installed_fonts::WEB_TEST.set(false);
    }

    #[test]
    fn dom_pair_advances_move_the_glyph_and_the_rest_of_the_line() {
        let system = web_system();
        let shape = |text: &'static str, kern: bool| {
            let mut font = gpui::font(platform_sans());
            if !kern {
                font.features = gpui::FontFeatures(Arc::new(vec![("kern".into(), 0)]));
            }
            let runs = [TextRun {
                len: text.len(),
                font,
                color: gpui::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }];
            let mut line = system.shape_line(text.into(), px(16.), &runs, None);
            let original = (*line).clone();
            position(&mut line, &runs, &system);
            (original, line)
        };
        // Chrome 161, 16px bundled Roboto. Canvas splits the words, DOM keeps the pair.
        let (canvas, dom) = shape(" T", true);
        assert_eq!(canvas.width, px(13.515625));
        assert_eq!(dom.width, px(13.203125));
        assert_eq!(
            dom.runs[0].glyphs[1].position.x,
            canvas.runs[0].glyphs[1].position.x - px(0.3125)
        );
        assert_eq!(shape(" T", false).1.width, canvas.width);
        // The first T also kerns with the following space, giving three pairs.
        let (plain, moved) = shape(" T T.", true);
        assert_eq!(moved.width, plain.width - px(0.9375));
        assert_eq!(
            moved.runs[0].glyphs[4].position.x,
            plain.runs[0].glyphs[4].position.x - px(0.9375)
        );
        crate::installed_fonts::WEB_TEST.set(false);
    }
}

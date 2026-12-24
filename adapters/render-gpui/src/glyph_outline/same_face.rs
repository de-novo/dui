//! Whether an installed face is the one that GPUI's text system took for a font.

use gpui::{FontId, PlatformTextSystem, RenderGlyphParams, Size, point, px};
use ttf_parser::{Face, GlyphId};

/// Whether the face has the metrics and the glyph sizes of the font GPUI took.
pub(super) fn same(
    face: &Face,
    font: FontId,
    glyphs: &[u32],
    system: &dyn PlatformTextSystem,
) -> bool {
    let metrics = system.font_metrics(font);
    if metrics.units_per_em != u32::from(face.units_per_em())
        || (metrics.ascent - f32::from(face.ascender())).abs() > 1.0
    {
        return false;
    }
    glyphs.iter().all(|&glyph| {
        let id = GlyphId(glyph as u16);
        let Ok(advance) = system.advance(font, gpui::GlyphId(glyph)) else {
            return false;
        };
        let own = face.glyph_hor_advance(id).map_or(0.0, f32::from);
        if (advance.width - own).abs() > 1.0 {
            return false;
        }
        let Some(ink) = ink(system, font, gpui::GlyphId(glyph), advance) else {
            return false;
        };
        face.glyph_bounding_box(id).is_none_or(|own| {
            let own = [own.x_min, own.width(), own.height()].map(f32::from);
            let near = |(a, b): (f32, f32)| (a - b).abs() <= ink.slack;
            ink.sizes.into_iter().zip(own).all(near)
        })
    })
}

/// The box around the ink of a glyph, in units of its font.
struct Ink {
    /// Its left edge, its width and its height.
    sizes: [f32; 3],
    /// How far each may be off.
    slack: f32,
}

/// The size of the picture that a glyph is measured in, in pixels.
const PICTURE: f32 = 256.0;

/// The ink of a glyph. The text system of Linux gives the box of its advance in place of the
/// one of its ink; the ink is then measured in a large picture of the glyph.
fn ink(
    system: &dyn PlatformTextSystem,
    font: FontId,
    glyph: gpui::GlyphId,
    advance: Size<f32>,
) -> Option<Ink> {
    let bounds = system.typographic_bounds(font, glyph).ok()?;
    if bounds.origin != Default::default() || bounds.size != advance {
        return Some(Ink {
            sizes: [bounds.origin.x, bounds.size.width, bounds.size.height],
            slack: 2.0,
        });
    }
    let picture = RenderGlyphParams {
        font_id: font,
        glyph_id: glyph,
        font_size: px(PICTURE),
        subpixel_variant: point(0, 0),
        scale_factor: 1.0,
        is_emoji: false,
        subpixel_rendering: false,
        dilation: 0,
    };
    let bounds = system.glyph_raster_bounds(&picture).ok()?;
    if !bounds.is_empty() {
        // The text system keeps a measured picture until it is taken.
        system.rasterize_glyph(&picture, bounds).ok()?;
    }
    let units = system.font_metrics(font).units_per_em as f32 / PICTURE;
    let (left, size) = (bounds.origin.x.0, bounds.size);
    Some(Ink {
        sizes: [left, size.width.0, size.height.0].map(|pixels| pixels as f32 * units),
        // An edge inside a pixel takes all of it, on both sides, and hints move one.
        slack: 3.0 * units,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use damascene_fonts_roboto::{ROBOTO_BOLD, ROBOTO_ITALIC, ROBOTO_MEDIUM, ROBOTO_REGULAR};

    const FACES: [&[u8]; 4] = [ROBOTO_REGULAR, ROBOTO_MEDIUM, ROBOTO_BOLD, ROBOTO_ITALIC];

    #[cfg(target_os = "macos")]
    fn system() -> impl PlatformTextSystem {
        gpui_platform_apple::AppleTextSystem::new()
    }

    #[cfg(target_os = "linux")]
    fn system() -> impl PlatformTextSystem {
        gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("Roboto")
    }

    #[test]
    fn a_font_is_known_by_its_own_face_and_no_other() {
        let system = system();
        system
            .add_fonts(FACES.map(std::borrow::Cow::Borrowed).into())
            .expect("fonts");
        let plain = gpui::font("Roboto");
        let medium = gpui::Font {
            weight: gpui::FontWeight::MEDIUM,
            ..plain.clone()
        };
        let fonts = [plain.clone(), medium, plain.clone().bold(), plain.italic()];
        for (index, font) in fonts.iter().enumerate() {
            let id = system.font_id(font).expect("font");
            let glyphs: Vec<u32> = "Hag,"
                .chars()
                .map(|ch| system.glyph_for_char(id, ch).expect("glyph").0)
                .collect();
            let found = FACES.map(|data| {
                let face = Face::parse(data, 0).expect("face");
                same(&face, id, &glyphs, &system)
            });
            assert_eq!(found, [0, 1, 2, 3].map(|face| face == index), "{font:?}");
        }
    }
}

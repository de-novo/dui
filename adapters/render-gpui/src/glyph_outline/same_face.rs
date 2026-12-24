//! Whether an installed face is the one that GPUI's text system took for a font.

use gpui::{FontId, PlatformTextSystem};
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
        let Ok(bounds) = system.typographic_bounds(font, gpui::GlyphId(glyph)) else {
            return false;
        };
        face.glyph_bounding_box(id).is_none_or(|own| {
            (bounds.origin.x - f32::from(own.x_min)).abs() <= 2.0
                && (bounds.size.width - f32::from(own.width())).abs() <= 2.0
                && (bounds.size.height - f32::from(own.height())).abs() <= 2.0
        })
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

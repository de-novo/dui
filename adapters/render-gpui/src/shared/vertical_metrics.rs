//! How far a character standing upright in a vertical line advances, as Chrome on macOS
//! measures it: by the face's vertical advance (OpenType `vmtx`) when the face has one, and
//! otherwise by the height of the face, its ascent and descent each rounded.
//!
//! GPUI gives no vertical metrics, so the tables are read from the installed face. A face
//! the font system picked on its own for a missing glyph is not named by the style; its
//! advance stays unknown.

use super::{font_supports_char, styled_runs, text_font};
use dui_layout::TextStyle;
use gpui::{WindowTextSystem, px};

/// The vertical advance of `ch` at the style's font size, when the face that draws it is known.
pub(super) fn upright_advance(
    system: &WindowTextSystem,
    ch: char,
    style: &TextStyle,
    web: bool,
) -> Option<f64> {
    let text = ch.to_string();
    let size = style.font.size.max(0.0);
    let runs = styled_runs(system, &text, style, web);
    let font = &runs.first()?.font;
    // The family of the run draws the character only when it has a glyph for it; GPUI's
    // font ids do not tell, since a face loaded again with other features takes its name.
    let italic = font.style != gpui::FontStyle::Normal;
    if !font_supports_char(system, &font.family, f64::from(font.weight.0), italic, ch) {
        return None;
    }
    let line = system.shape_line(text.into(), px(size as f32), &runs, None);
    let glyph = line.runs.first()?.glyphs.first()?.id.0;
    match text_font::with_face_data(font, |data, index| {
        Some(vertical_advance(data, index, glyph))
    })? {
        Some(part) => Some(part * size),
        None => {
            let metrics = text_font::metrics(system, font, size);
            Some(metrics.ascent.round() + metrics.descent.round())
        }
    }
}

/// The advance of `glyph` from the `vhea` and `vmtx` tables, as a part of the em. `None`
/// when the face has no vertical metrics.
fn vertical_advance(data: &[u8], index: u32, glyph: u32) -> Option<f64> {
    let table = |tag: &[u8; 4]| text_font::table_offset(data, index, tag);
    let short = |at: usize| {
        let bytes = data.get(at..at + 2)?;
        Some(u16::from_be_bytes(bytes.try_into().ok()?))
    };
    let units = short(table(b"head")? + 18)?;
    let long_metrics = short(table(b"vhea")? + 34)?;
    let vmtx = table(b"vmtx")?;
    // Glyphs past the last long metric share its advance.
    let entry = glyph.min(u32::from(long_metrics.checked_sub(1)?)) as usize;
    let advance = short(vmtx + 4 * entry)?;
    (units > 0).then(|| f64::from(advance) / f64::from(units))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face with `head`, `vhea` and `vmtx` tables: two long metrics of 1000 and 800 units
    /// in an em of 1000.
    fn face() -> Vec<u8> {
        let tables: [(&[u8; 4], Vec<u8>); 3] = [
            (b"head", {
                let mut head = vec![0; 54];
                head[18..20].copy_from_slice(&1000u16.to_be_bytes());
                head
            }),
            (b"vhea", {
                let mut vhea = vec![0; 36];
                vhea[34..36].copy_from_slice(&2u16.to_be_bytes());
                vhea
            }),
            (
                b"vmtx",
                [1000u16, 0, 800, 0]
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect(),
            ),
        ];
        let mut data = vec![0, 1, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0];
        let mut offset = 12 + 16 * tables.len();
        for (tag, body) in &tables {
            data.extend_from_slice(*tag);
            data.extend_from_slice(&[0; 4]);
            data.extend_from_slice(&(offset as u32).to_be_bytes());
            data.extend_from_slice(&(body.len() as u32).to_be_bytes());
            offset += body.len();
        }
        for (_, body) in tables {
            data.extend(body);
        }
        data
    }

    #[test]
    fn glyphs_advance_by_their_long_vertical_metric() {
        let data = face();
        assert_eq!(vertical_advance(&data, 0, 0), Some(1.0));
        assert_eq!(vertical_advance(&data, 0, 1), Some(0.8));
        // Past the last long metric the advance is the last one.
        assert_eq!(vertical_advance(&data, 0, 7), Some(0.8));
        assert_eq!(vertical_advance(&data[..12], 0, 0), None);
    }
}

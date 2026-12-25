//! The outlines of a prepared face, rewritten when they must differ from the file's:
//!
//! - one instance of a variable font (OpenType §"Font variations"). GPUI draws a variable
//!   font only at its default instance, and CSS sets its axes from `font-weight`,
//!   `font-stretch` and `font-variation-settings`;
//! - the slanted or emboldened outlines of synthetic italic and bold (CSS Fonts 4 §5.3,
//!   `font-synthesis`). GPUI fakes neither for a face it has.
//!
//! The rewritten face holds TrueType outlines (`glyf`) without hinting or variation tables, and
//! keeps every advance: Chrome measures synthetic styles with the face's own advances.

mod contour;

use super::{
    pair_spacing,
    sfnt::{Tables, set_i16, set_u16},
};
use contour::Contour;
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

/// Tables that describe variations, hint the original outlines or hold outlines of another
/// kind; none of them is true of the rewritten face.
const DROPPED: [&[u8; 4]; 16] = [
    b"fvar", b"gvar", b"HVAR", b"MVAR", b"avar", b"STAT", b"cvar", b"VVAR", b"fpgm", b"prep",
    b"cvt ", b"hdmx", b"VDMX", b"CFF ", b"CFF2", b"VORG",
];

/// How synthetic styles change every outline, in font units of the face.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    /// The rightward shift per unit of height above the baseline (synthetic italic).
    pub slant: f32,
    /// How far every edge moves outward (synthetic bold).
    pub outset: f32,
}

impl Shape {
    fn is_plain(self) -> bool {
        self.slant == 0.0 && self.outset == 0.0
    }
}

/// Write the outlines of `file`'s first face at `axes` (tag, value), changed by `shape`, into
/// `tables`. Axes the font does not have are ignored, as a browser ignores them; values are
/// clamped to the axis. A static font without a shape stays as it is.
pub(crate) fn apply(
    file: &[u8],
    tables: &mut Tables,
    axes: &[([u8; 4], f32)],
    shape: Shape,
) -> Result<(), String> {
    let mut face =
        Face::parse(file, 0).map_err(|error| format!("the font does not parse: {error}"))?;
    let instanced = face.is_variable() && !axes.is_empty();
    if !instanced && shape.is_plain() {
        return Ok(());
    }
    for (tag, value) in axes {
        // An axis the font does not have is not an error: CSS ignores it.
        let _ = face.set_variation(Tag::from_bytes(tag), *value);
    }
    if instanced && let Some(glyph) = lost_glyph(file, &face) {
        return Err(format!("glyph {glyph} has no outline at the axes"));
    }
    let weight = instanced
        .then(|| axes.iter().find(|(tag, _)| tag == b"wght"))
        .flatten()
        .map(|(_, value)| value.clamp(1.0, 1000.0).round() as u16);
    if instanced && let Some(gpos) = tables.get_mut(b"GPOS") {
        pair_spacing::apply(&face, gpos);
    }
    rewrite(&face, tables, shape, weight)
}

/// Writes the outlines of `file`'s first face into `tables` as TrueType ones, unchanged.
pub(super) fn as_truetype(file: &[u8], tables: &mut Tables) -> Result<(), String> {
    let face = Face::parse(file, 0).map_err(|error| format!("the font does not parse: {error}"))?;
    rewrite(&face, tables, Shape::default(), None)
}

fn rewrite(
    face: &Face<'_>,
    tables: &mut Tables,
    shape: Shape,
    weight: Option<u16>,
) -> Result<(), String> {
    let mut extent = Extent::default();
    let (glyf, loca, hmtx) = glyphs(face, shape, &mut extent);
    let metrics = (face.ascender(), face.descender(), face.line_gap());
    for tag in DROPPED {
        tables.tables.remove(tag);
    }
    tables.version = [0, 1, 0, 0];
    tables.tables.insert(*b"glyf", glyf);
    tables.tables.insert(
        *b"loca",
        loca.iter().flat_map(|at| at.to_be_bytes()).collect(),
    );
    tables.tables.insert(*b"hmtx", hmtx);
    extent.write(tables, face.number_of_glyphs(), metrics, weight)
}

/// The first glyph that has an outline in the font of `file` and none in `face`, the same font at
/// other axes: one whose variations could not be read, which would be drawn as nothing.
fn lost_glyph(file: &[u8], face: &Face<'_>) -> Option<u16> {
    let plain = Face::parse(file, 0).ok()?;
    let inked = |face: &Face<'_>, id| {
        let mut outline = Outline::default();
        face.outline_glyph(GlyphId(id), &mut outline).is_some() && !outline.contours.is_empty()
    };
    (0..face.number_of_glyphs()).find(|&id| !inked(face, id) && inked(&plain, id))
}

/// The `glyf`, long `loca` and `hmtx` tables of every glyph.
fn glyphs(face: &Face<'_>, shape: Shape, extent: &mut Extent) -> (Vec<u8>, Vec<u32>, Vec<u8>) {
    let mut glyf = Vec::new();
    let mut loca = vec![0u32];
    let mut hmtx = Vec::new();
    for id in 0..face.number_of_glyphs() {
        let mut outline = Outline::default();
        face.outline_glyph(GlyphId(id), &mut outline);
        let contours = contour::shaped(outline.contours, shape);
        let bounds = contour::bounds(&contours);
        let advance = face.glyph_hor_advance(GlyphId(id)).unwrap_or_default();
        extent.add(advance, bounds, &contours);
        glyf.extend(encode(&contours, bounds));
        glyf.resize(glyf.len().div_ceil(4) * 4, 0);
        loca.push(glyf.len() as u32);
        hmtx.extend_from_slice(&advance.to_be_bytes());
        hmtx.extend_from_slice(&bounds.map_or(0, |bounds| bounds.0).to_be_bytes());
    }
    (glyf, loca, hmtx)
}

/// The sizes the glyph-wide tables (`head`, `hhea`, `maxp`) record.
#[derive(Default)]
struct Extent {
    advance_max: u16,
    bounds: Option<(i16, i16, i16, i16)>,
    min_left: Option<i16>,
    min_right: Option<i16>,
    max_extent: Option<i16>,
    points: u16,
    contours: u16,
}

impl Extent {
    fn add(&mut self, advance: u16, bounds: Option<(i16, i16, i16, i16)>, contours: &[Contour]) {
        self.advance_max = self.advance_max.max(advance);
        let points = contours.iter().map(Vec::len).sum::<usize>();
        self.points = self.points.max(points.min(usize::from(u16::MAX)) as u16);
        self.contours = self
            .contours
            .max(contours.len().min(usize::from(u16::MAX)) as u16);
        let Some((x0, y0, x1, y1)) = bounds else {
            return;
        };
        self.bounds = Some(self.bounds.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
            (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
        }));
        let right = (advance as i16).saturating_sub(x1);
        self.min_left = Some(self.min_left.map_or(x0, |value| value.min(x0)));
        self.min_right = Some(self.min_right.map_or(right, |value| value.min(right)));
        self.max_extent = Some(self.max_extent.map_or(x1, |value| value.max(x1)));
    }

    fn write(
        &self,
        tables: &mut Tables,
        glyphs: u16,
        (ascent, descent, gap): (i16, i16, i16),
        weight: Option<u16>,
    ) -> Result<(), String> {
        let missing = |table: &str| format!("the font has no usable {table} table");
        let head = tables.get_mut(b"head").ok_or_else(|| missing("head"))?;
        let (x0, y0, x1, y1) = self.bounds.unwrap_or_default();
        for (at, value) in [(36, x0), (38, y0), (40, x1), (42, y1), (50, 1), (52, 0)] {
            set_i16(head, at, value).ok_or_else(|| missing("head"))?;
        }
        let hhea = tables.get_mut(b"hhea").ok_or_else(|| missing("hhea"))?;
        for (at, value) in [
            (4, ascent),
            (6, descent),
            (8, gap),
            (12, self.min_left.unwrap_or_default()),
            (14, self.min_right.unwrap_or_default()),
            (16, self.max_extent.unwrap_or_default()),
        ] {
            set_i16(hhea, at, value).ok_or_else(|| missing("hhea"))?;
        }
        set_u16(hhea, 10, self.advance_max).ok_or_else(|| missing("hhea"))?;
        set_u16(hhea, 34, glyphs).ok_or_else(|| missing("hhea"))?;
        tables.tables.insert(*b"maxp", self.maxp(glyphs));
        if let (Some(os2), Some(weight)) = (tables.get_mut(b"OS/2"), weight) {
            set_u16(os2, 4, weight);
        }
        Ok(())
    }

    /// A version 1.0 `maxp` table for outlines without instructions or composite glyphs. CFF
    /// fonts carry version 0.5, which TrueType outlines cannot use.
    fn maxp(&self, glyphs: u16) -> Vec<u8> {
        let mut maxp = vec![0u8; 32];
        maxp[..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        // numGlyphs, maxPoints, maxContours; maxZones is 2 for TrueType outlines.
        for (at, value) in [(4, glyphs), (6, self.points), (8, self.contours), (14, 2)] {
            set_u16(&mut maxp, at, value);
        }
        maxp
    }
}

/// A glyph's contours as TrueType points: on-curve corners and off-curve quadratic controls.
/// Cubic curves become quadratic ones.
#[derive(Default)]
struct Outline {
    contours: Vec<Contour>,
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(vec![(x, y, true)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if let Some(contour) = self.contours.last_mut() {
            contour.push((x, y, true));
        }
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        if let Some(contour) = self.contours.last_mut() {
            contour.extend([(x1, y1, false), (x, y, true)]);
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        if let Some(contour) = self.contours.last_mut()
            && let Some(&(x0, y0, _)) = contour.last()
        {
            contour.extend(contour::cubic_as_quadratics([
                (x0, y0),
                (x1, y1),
                (x2, y2),
                (x, y),
            ]));
        }
    }

    fn close(&mut self) {
        if let Some(contour) = self.contours.last_mut()
            && contour.len() > 1
            && contour.first().map(|p| (p.0, p.1)) == contour.last().map(|p| (p.0, p.1))
        {
            contour.pop();
        }
    }
}

/// A simple glyph (`glyf` §"Simple glyph description") with word-sized coordinates and no
/// instructions; nothing for a glyph without contours.
fn encode(contours: &[Contour], bounds: Option<(i16, i16, i16, i16)>) -> Vec<u8> {
    let Some((x0, y0, x1, y1)) = bounds.filter(|_| !contours.is_empty()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for value in [contours.len() as i16, x0, y0, x1, y1] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    let mut end = 0u16;
    for contour in contours {
        end = end.saturating_add(contour.len() as u16);
        out.extend_from_slice(&end.saturating_sub(1).to_be_bytes());
    }
    out.extend_from_slice(&0u16.to_be_bytes());
    let points: Vec<_> = contours.iter().flatten().collect();
    out.extend(points.iter().map(|point| u8::from(point.2)));
    for axis in [0, 1] {
        let mut last = 0i16;
        for point in &points {
            let value = if axis == 0 { point.0 } else { point.1 };
            let value = value.round() as i16;
            out.extend_from_slice(&value.wrapping_sub(last).to_be_bytes());
            last = value;
        }
    }
    out
}

#[cfg(test)]
mod tests;

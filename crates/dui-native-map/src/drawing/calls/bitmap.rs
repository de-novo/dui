//! The pixels of an AppKit bitmap (`NSBitmapImageRep`). The recorder writes the properties of
//! the bitmap by their names. Measured by scripts/platforms/appkit-pictures.swift. A bitmap
//! that needs a color profile stays open here; AppKit itself writes it as a PNG
//! (`representation(using:properties:)`).
use crate::FactValue as V;

/// The bits of `bitmapFormat` in AppKit's header.
const ALPHA_FIRST: u32 = 1;
const STRAIGHT: u32 = 2;
const FLOATS: u32 = 4;
const BIG: u32 = 1024 | 2048;

struct Samples<'a> {
    bytes: &'a [u8],
    bits: usize,
    format: u32,
}
impl Samples<'_> {
    fn known(&self) -> Result<(), String> {
        if self.format & FLOATS != 0 {
            return if self.bits == 32 {
                Ok(())
            } else {
                Err("floating point samples of another length than 32 bits".into())
            };
        }
        if matches!(self.bits, 1 | 2 | 4 | 8 | 16) {
            Ok(())
        } else {
            Err(format!("samples of {} bits", self.bits))
        }
    }
    fn word<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        let mut word: [u8; N] = self.bytes.get(at / 8..at / 8 + N)?.try_into().ok()?;
        if self.format & BIG != 0 {
            word.reverse()
        }
        Some(word)
    }
    /// One sample as a share of the most, by the number of the bit where it begins.
    fn read(&self, at: usize) -> Option<f64> {
        if self.format & FLOATS != 0 {
            return Some(f64::from(f32::from_le_bytes(self.word(at)?)).clamp(0., 1.));
        }
        if self.bits == 16 {
            return Some(f64::from(u16::from_le_bytes(self.word(at)?)) / 65535.);
        }
        // A sample that runs into the next byte is not a layout AppKit documents.
        let rest = 8usize.checked_sub(self.bits + at % 8)?;
        let most = u8::MAX >> (8 - self.bits);
        let byte = self.bytes.get(at / 8)?;
        Some(f64::from((byte >> rest) & most) / f64::from(most))
    }
}

/// The pixels as rows of red, green, blue and alpha that is not multiplied in, or the reason
/// why they are not known.
pub fn pixels(bitmap: &V, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let unread = || "the bytes of the bitmap were not recorded".to_owned();
    let of = |key: &str| {
        bitmap
            .field(key)
            .and_then(V::number)
            .filter(|n| *n >= 0. && n.fract() == 0. && *n <= f64::from(u32::MAX))
            .map(|n| n as usize)
            .ok_or_else(|| format!("the {key} of the bitmap was not recorded"))
    };
    let has_alpha = bitmap.field("hasAlpha") == Some(&V::Bool(true));
    let samples = of("samplesPerPixel")?;
    let colors = samples.saturating_sub(usize::from(has_alpha));
    let space = bitmap
        .field("colorSpaceName")
        .and_then(V::text)
        .unwrap_or("undefined");
    if !matches!(
        (colors, space),
        (1, "NSDeviceWhiteColorSpace") | (3, "NSDeviceRGBColorSpace")
    ) {
        return Err(format!("the colors of {space} need its profile"));
    }
    let (row, plane, planes) = (
        of("bytesPerRow")?,
        of("bytesPerPlane")?,
        of("numberOfPlanes")?,
    );
    if plane
        .checked_mul(planes)
        .is_none_or(|all| bytes.len() < all)
    {
        return Err(unread());
    }
    let source = Samples {
        bytes,
        bits: of("bitsPerSample")?,
        format: of("bitmapFormat")? as u32,
    };
    source.known()?;
    let step = of("bitsPerPixel")?;
    let sample = |x: usize, y: usize, index: usize| {
        let (start, inner) = if planes > 1 {
            (index * plane, 0)
        } else {
            (0, index * source.bits)
        };
        source
            .read((start + y * row) * 8 + x * step + inner)
            .ok_or_else(unread)
    };
    let first = usize::from(has_alpha && source.format & ALPHA_FIRST != 0);
    let mut out = vec![];
    for y in 0..of("height")? {
        for x in 0..of("width")? {
            let alpha = if has_alpha {
                sample(x, y, if first == 1 { 0 } else { colors })?
            } else {
                1.
            };
            let share = if source.format & STRAIGHT != 0 || alpha == 0. {
                1.
            } else {
                1. / alpha
            };
            let mut push = |part: f64| out.push((part * 255.).round() as u8);
            for channel in 0..3 {
                let own = first + if colors == 1 { 0 } else { channel };
                push((sample(x, y, own)? * share).clamp(0., 1.))
            }
            push(alpha)
        }
    }
    Ok(out)
}

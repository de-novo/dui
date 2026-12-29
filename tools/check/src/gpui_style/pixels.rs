//! Measure order where the child actually crosses the border. A hidden or absent
//! border alone cannot distinguish painting behind descendants from painting last.
use super::Result;
use png::{BitDepth, ColorType, Decoder};
use std::io::Cursor;

pub(super) fn decode(png: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let mut reader = Decoder::new(Cursor::new(png)).read_info()?;
    let info = reader.info();
    if (info.width as usize, info.height as usize) != (w, h)
        || info.color_type != ColorType::Rgba
        || info.bit_depth != BitDepth::Eight
        || info.animation_control.is_some()
    {
        return Err("expected a single native-size RGBA8 capture".into());
    }
    let mut bytes = vec![0; 4 * w * h];
    reader.next_frame(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn compare(native: &[u8], model: &[u8]) -> Result {
    if native.len() != model.len()
        || native.is_empty()
        || native.iter().zip(model).any(|(a, b)| a.abs_diff(*b) > 2)
    {
        return Err("GPUI Style RGB or alpha mismatch".into());
    }
    Ok(())
}

const NAVY: [u8; 4] = [0x19, 0x37, 0x55, 255];
const TEAL: [u8; 4] = [0x13, 0x87, 0x83, 255];
const ORANGE: [u8; 4] = [0xe3, 0x81, 0x28, 255];

pub(super) fn order(
    width: usize,
    base: &[u8],
    without: &[u8],
    clear: &[u8],
    earlier: &[u8],
) -> Result {
    // The frame is centered in a 334px band. Its right border begins 186px
    // into the band. The child spans y=57..122 and the sibling covers 68..116.
    let left = (width - 334) / 2 + 186;
    let mut exposed = 0;
    let mut covered = 0;
    for y in 57..122 {
        for x in left..left + 12 {
            let offset = 4 * (y * width + x);
            let at = |bytes: &[u8]| -> [u8; 4] {
                bytes[offset..offset + 4].try_into().expect("one pixel")
            };
            let colors = (at(base), at(without), at(clear), at(earlier));
            if (68..116).contains(&y) {
                if colors != (ORANGE, ORANGE, ORANGE, NAVY) {
                    return Err(format!("later sibling lost at {x},{y}: {colors:?}").into());
                }
                covered += 1;
            } else {
                if colors != (NAVY, TEAL, TEAL, NAVY) {
                    return Err(
                        format!("foreground not distinguished at {x},{y}: {colors:?}").into(),
                    );
                }
                exposed += 1;
            }
        }
    }
    let changes = base
        .as_chunks::<4>()
        .0
        .iter()
        .zip(without.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    if exposed != 204 || covered != 576 || changes != exposed {
        return Err(format!(
            "unexpected border effect: {exposed} exposed, {covered} covered, {changes} changed"
        )
        .into());
    }
    Ok(())
}

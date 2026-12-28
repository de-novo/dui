//! The facts the header of a raster image states: its pixel size and its Exif orientation.

#[path = "image_header/raster.rs"]
pub mod raster;
#[path = "image_header/svg.rs"]
pub mod svg;

/// The natural size of a raster image as it is shown, and the Exif orientation that led to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NaturalSize {
    pub width: u32,
    pub height: u32,
    /// 1 when the stored pixels are upright.
    pub orientation: u16,
}

impl NaturalSize {
    /// The shown size of a picture stored as `width` by `height`. Orientations 5 to 8 turn
    /// it by a quarter (Exif 2.3 §4.6.4), so its sides change places (CSS Images 3
    /// §image-orientation).
    pub fn shown(width: u32, height: u32, orientation: u16) -> Self {
        let (width, height) = if orientation >= 5 {
            (height, width)
        } else {
            (width, height)
        };
        Self {
            width,
            height,
            orientation,
        }
    }
}

/// The natural size of a PNG or JPEG image.
pub fn natural_size(bytes: &[u8]) -> Option<NaturalSize> {
    let ((width, height), orientation) = if let Some(size) = png_dimensions(bytes) {
        (size, png_orientation(bytes))
    } else {
        (jpeg_dimensions(bytes)?, jpeg_orientation(bytes))
    };
    (width > 0 && height > 0).then(|| NaturalSize::shown(width, height, orientation))
}

/// The Exif orientation of a JPEG image, 1 when it states none.
pub fn jpeg_orientation(bytes: &[u8]) -> u16 {
    jpeg_exif(bytes).and_then(exif_orientation).unwrap_or(1)
}

/// The orientation an Exif block (a TIFF header and its directories) states, 1 when it
/// states none: for a picture whose decoder hands over its Exif block, as WebP's does.
pub fn exif_block_orientation(exif: &[u8]) -> u16 {
    exif_orientation(exif).unwrap_or(1)
}

/// The Exif orientation of a PNG image, 1 when it states none.
pub fn png_orientation(bytes: &[u8]) -> u16 {
    png_exif(bytes).and_then(exif_orientation).unwrap_or(1)
}

pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return None;
    }
    Some((
        u32::from_be_bytes(bytes[16..20].try_into().ok()?),
        u32::from_be_bytes(bytes[20..24].try_into().ok()?),
    ))
}

pub fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut offset = 2usize;
    while offset + 9 < bytes.len() {
        if bytes[offset] != 0xff {
            offset += 1;
            continue;
        }
        // A marker may be preceded by any number of 0xff fill bytes.
        while bytes.get(offset + 1) == Some(&0xff) {
            offset += 1;
        }
        let marker = *bytes.get(offset + 1)?;
        offset += 2;
        if matches!(marker, 0xd8 | 0x01) || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if offset + 2 > bytes.len() {
            return None;
        }
        let length = u16::from_be_bytes(bytes[offset..offset + 2].try_into().ok()?) as usize;
        if length < 2 || offset + length > bytes.len() {
            return None;
        }
        if matches!(
            marker,
            0xc0 | 0xc1
                | 0xc2
                | 0xc3
                | 0xc5
                | 0xc6
                | 0xc7
                | 0xc9
                | 0xca
                | 0xcb
                | 0xcd
                | 0xce
                | 0xcf
        ) && length >= 7
        {
            return Some((
                u16::from_be_bytes(bytes[offset + 5..offset + 7].try_into().ok()?) as u32,
                u16::from_be_bytes(bytes[offset + 3..offset + 5].try_into().ok()?) as u32,
            ));
        }
        offset += length;
    }
    None
}

/// The Exif block of a JPEG image, in an application segment before its picture data.
fn jpeg_exif(bytes: &[u8]) -> Option<&[u8]> {
    let mut at = 2usize;
    loop {
        // A marker may have any number of fill bytes before it.
        while bytes.get(at..at + 2)? == [0xff, 0xff] {
            at += 1;
        }
        let &[0xff, marker] = bytes.get(at..at + 2)? else {
            return None;
        };
        if marker == 0xda {
            return None;
        }
        let length = usize::from(u16::from_be_bytes(
            bytes.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let segment = bytes.get(at + 4..at + 2 + length)?;
        if marker == 0xe1
            && let Some(exif) = segment.strip_prefix(b"Exif\0\0")
        {
            return Some(exif);
        }
        at += 2 + length;
    }
}

/// The Exif block of a PNG image (PNG 3 §11.3.4.5), which is known before the picture data.
fn png_exif(bytes: &[u8]) -> Option<&[u8]> {
    let mut chunks = bytes.get(8..)?;
    loop {
        let (header, data) = chunks.split_first_chunk::<8>()?;
        let length = u32::from_be_bytes(header[..4].try_into().ok()?) as usize;
        match &header[4..] {
            b"IDAT" => return None,
            b"eXIf" => return data.get(..length),
            // Four bytes of checksum follow the data.
            _ => chunks = data.get(length.checked_add(4)?..)?,
        }
    }
}

/// The orientation in the first directory of an Exif block, 1 to 8 (Exif 2.3 §4.6.4).
fn exif_orientation(exif: &[u8]) -> Option<u16> {
    let little = match exif.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let short = |at: usize| -> Option<u16> {
        let bytes = exif.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    };
    let long = |at: usize| -> Option<u32> {
        let bytes = exif.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    };
    let directory = long(4)? as usize;
    (0..usize::from(short(directory)?))
        .map(|index| directory + 2 + index * 12)
        // Tag 0x0112 holds one 16-bit number.
        .find(|&entry| short(entry) == Some(0x0112))
        .filter(|&entry| short(entry + 2) == Some(3) && long(entry + 4) == Some(1))
        .and_then(|entry| short(entry + 8))
        .filter(|orientation| (1..=8).contains(orientation))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(orientation: u8) -> Vec<u8> {
        let mut bytes = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
        bytes.extend(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0");
        bytes.extend([orientation, 0, 0, 0, 0, 0, 0]);
        // A frame header of 40 by 20 pixels.
        bytes.extend([
            0xff, 0xc0, 0, 11, 8, 0, 20, 0, 40, 1, 1, 0x11, 0, 0xff, 0xda, 0, 2,
        ]);
        bytes
    }

    #[test]
    fn marker_fill_and_incomplete_chunks_do_not_imply_missing_exif() {
        let mut data = jpeg(6);
        data.splice(2..2, [0xff, 0xff]);
        assert_eq!(natural_size(&data), Some(NaturalSize::shown(40, 20, 6)));
        assert_eq!(
            jpeg_dimensions(&[
                0xff, 0xd8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff
            ]),
            None
        );
        assert_eq!(png_orientation(b"........\xff\xff\xff\xf2JUNK"), 1);
    }

    #[test]
    fn a_quarter_turn_exchanges_the_sides() {
        let size = |orientation| natural_size(&jpeg(orientation)).expect("a jpeg header");
        assert_eq!((size(1).width, size(1).height), (40, 20));
        assert_eq!((size(3).width, size(3).orientation), (40, 3));
        assert_eq!((size(6).width, size(6).height), (20, 40));
        // An orientation outside 1 to 8 is none.
        assert_eq!((size(9).width, size(9).orientation), (40, 1));
        assert_eq!(natural_size(b"no image"), None);
    }
}

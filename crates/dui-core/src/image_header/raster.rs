//! GIF logical screen and WebP canvas dimensions.

/// Read the logical screen shared by all GIF frames.
pub fn gif_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let (signature, rest) = bytes.split_first_chunk::<6>()?;
    if signature != b"GIF87a" && signature != b"GIF89a" {
        return None;
    }
    let [a, b, c, d] = *rest.first_chunk()?;
    positive(u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]))
}

fn positive(width: u16, height: u16) -> Option<(u32, u32)> {
    (width != 0 && height != 0).then_some((width.into(), height.into()))
}

fn chunk(kind: &[u8], data: &[u8]) -> Option<(u32, u32)> {
    match kind {
        b"VP8X" if data.len() >= 10 => {
            let side = |a, b, c| u32::from_le_bytes([a, b, c, 0]) + 1;
            Some((
                side(data[4], data[5], data[6]),
                side(data[7], data[8], data[9]),
            ))
        }
        b"VP8L" if data.len() >= 5 && data[0] == 0x2f => {
            let bits = u32::from_le_bytes(data[1..5].try_into().ok()?);
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8 " if data.len() >= 10 && data[3..6] == [0x9d, 1, 0x2a] => {
            let width = u16::from_le_bytes([data[6], data[7]]) & 0x3fff;
            let height = u16::from_le_bytes([data[8], data[9]]) & 0x3fff;
            Some((u32::from(width), u32::from(height)))
        }
        _ => None,
    }
}

/// The asset inspector can be given just a prefix and only reads the first
/// chunk's size fields. This says nothing about a load having succeeded.
pub fn webp_prefix_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 30 || !bytes.starts_with(b"RIFF") || &bytes[8..12] != b"WEBP" {
        return None;
    }
    chunk(&bytes[12..16], &bytes[20..]).filter(|&(w, h)| w > 0 && h > 0)
}

/// For an executed resource, walk complete chunks within the declared
/// container. Prefer the extended canvas over the first bitstream size
/// (RFC 9649 §2.5–§2.7).
pub fn webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let (size, body) = bytes.strip_prefix(b"RIFF")?.split_first_chunk::<4>()?;
    let limit = usize::try_from(u32::from_le_bytes(*size)).ok()?;
    let mut chunks = body[..body.len().min(limit)].strip_prefix(b"WEBP")?;
    let mut bitstream = None;
    while let Some((header, rest)) = chunks.split_first_chunk::<8>() {
        let (kind, size) = header.split_at(4);
        let len = usize::try_from(u32::from_le_bytes(size.try_into().ok()?)).ok()?;
        let (data, tail) = rest.split_at_checked(len)?;
        if let Some(dimensions) = chunk(kind, data) {
            if kind == b"VP8X" {
                return Some(dimensions);
            }
            bitstream.get_or_insert(dimensions);
        }
        // RIFF pads odd payloads to a word boundary. A sample may end before the pad.
        chunks = tail.get(len % 2..).unwrap_or_default();
    }
    bitstream.filter(|&(width, height)| width > 0 && height > 0)
}

#[cfg(test)]
mod tests {
    use super::{gif_dimensions, webp_dimensions};

    #[test]
    fn gif_requires_a_known_version_and_positive_screen() {
        assert_eq!(gif_dimensions(b"GIF87a\x01\x02\x03\0"), Some((513, 3)));
        assert_eq!(gif_dimensions(b"GIF89a\x1e\0\x14\0"), Some((30, 20)));
        assert_eq!(gif_dimensions(b"GIF90a\x01\0\x01\0"), None);
        assert_eq!(gif_dimensions(b"GIF89a\x01\0\x01"), None);
        assert_eq!(gif_dimensions(b"GIF89a\0\0\x01\0"), None);
    }

    #[test]
    fn a_prefix_can_describe_size_without_an_executable_container() {
        let sample = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x0b\0\0\x07\0\0";
        assert_eq!(super::webp_prefix_dimensions(sample), Some((12, 8)));
        assert_eq!(webp_dimensions(sample), None);
        assert_eq!(super::webp_prefix_dimensions(&sample[..29]), None);
    }

    const LOSSLESS: &[u8] = b"VP8L\x05\0\0\0\x2f\x16\0\x07\0\0";

    fn webp(chunks: &[&[u8]]) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
        for chunk in chunks {
            bytes.extend_from_slice(chunk);
        }
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        bytes
    }

    #[test]
    fn short_lossless_and_padded_unknown_chunks() {
        let odd = b"zzzz\x03\0\0\0abc\0";
        assert_eq!(webp_dimensions(&webp(&[LOSSLESS])), Some((23, 29)));
        assert_eq!(webp_dimensions(&webp(&[odd, LOSSLESS])), Some((23, 29)));
    }

    #[test]
    fn later_canvas_overrides_bitstream() {
        let canvas = b"VP8X\x0a\0\0\0\0\0\0\0\x01\x02\x03\x10\0\0";
        assert_eq!(
            webp_dimensions(&webp(&[LOSSLESS, canvas])),
            Some((0x030202, 17))
        );
    }

    #[test]
    fn lossy_requires_sync_and_masks_scale_bits() {
        let mut chunk = *b"VP8 \x0a\0\0\0\0\0\0\x9d\x01\x2a\x25\xc0\x17\x40";
        assert_eq!(webp_dimensions(&webp(&[&chunk])), Some((37, 23)));
        chunk[11] = 0;
        assert_eq!(webp_dimensions(&webp(&[&chunk])), None);
        chunk[11] = 0x9d;
        chunk[16] = 0;
        assert_eq!(webp_dimensions(&webp(&[&chunk])), None);
    }

    #[test]
    fn respects_riff_and_payload_bounds() {
        let mut bytes = webp(&[LOSSLESS]);
        for end in 0..25 {
            assert_eq!(webp_dimensions(&bytes[..end]), None);
        }
        bytes[4..8].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(webp_dimensions(&bytes), None);
        let oversized = b"JUNK\xff\xff\xff\xff";
        assert_eq!(webp_dimensions(&webp(&[LOSSLESS, oversized])), None);
        assert_eq!(webp_dimensions(&webp(&[b"VP8L\x05\0\0\0abcde\0"])), None);
    }
}

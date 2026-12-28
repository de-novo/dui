//! Image type evidence and dimensions. An unrecognised format and a
//! known failed load are different observations.
use super::{common, svg};

#[derive(Debug, PartialEq)]
pub(super) struct Dimensions {
    pub width: f64,
    pub height: f64,
    pub orientation: u16,
}

impl Dimensions {
    fn at_density(self, density: f64) -> Self {
        Self {
            width: (self.width / density).floor(),
            height: (self.height / density).floor(),
            ..self
        }
    }
    fn raster((width, height): (u32, u32)) -> Self {
        Self {
            width: f64::from(width),
            height: f64::from(height),
            orientation: 1,
        }
    }
}

/// Detect a raster by its encoded signature, including mislabeled responses.
/// A valid header supplies size evidence, not proof of pixel decoding.
pub(super) fn inspect(
    bytes: &[u8],
    media: &str,
    local: bool,
    density: f64,
) -> Result<Option<Dimensions>, ()> {
    if bytes.is_empty() {
        return Err(());
    }
    if let Some(s) = common::natural_size(bytes) {
        return Ok(Some(
            Dimensions {
                width: f64::from(s.width),
                height: f64::from(s.height),
                orientation: s.orientation,
            }
            .at_density(density),
        ));
    }
    if let Some(size) =
        common::raster::gif_dimensions(bytes).or_else(|| common::raster::webp_dimensions(bytes))
    {
        return Ok(Some(Dimensions::raster(size).at_density(density)));
    }

    // These formats can be recognized but have no dimension reader here.
    if bytes.starts_with(b"BM")
        || bytes.starts_with(b"\0\0\x01\0")
        || bytes.starts_with(b"\0\0\x02\0")
        || bytes.get(4..8) == Some(b"ftyp")
    {
        return Ok(None);
    }
    let essence = media.split(';').next().unwrap_or_default().trim();
    let known_raster = [
        "image/png",
        "image/gif",
        "image/jpeg",
        "image/jpg",
        "image/webp",
    ]
    .iter()
    .any(|t| essence.eq_ignore_ascii_case(t));
    if known_raster
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"\xff\xd8\xff")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
    {
        // The complete response cannot supply even the size of this raster.
        return Err(());
    }
    let image_type = essence
        .get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case("image/"));
    if local && !essence.is_empty() && !image_type {
        return Err(());
    }
    Ok(
        svg::dimensions(bytes, density).map(|(width, height)| Dimensions {
            width,
            height,
            orientation: 1,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(orientation: u8, late: bool) -> Vec<u8> {
        fn chunk(bytes: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            bytes.extend((data.len() as u32).to_be_bytes());
            bytes.extend(name);
            bytes.extend(data);
            bytes.extend([0; 4]);
        }
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(
            &mut png,
            b"IHDR",
            &[0, 0, 0, 30, 0, 0, 0, 20, 8, 6, 0, 0, 0],
        );
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        if late {
            chunk(&mut png, b"IDAT", &[0]);
        }
        chunk(&mut png, b"eXIf", &exif);
        if !late {
            chunk(&mut png, b"IDAT", &[0]);
        }
        png
    }

    #[test]
    fn dimensions_and_orientation_only_use_pre_image_exif() {
        for media in ["image/png", "", "application/octet-stream"] {
            assert_eq!(
                inspect(&png(1, false), media, true, 1.).expect("recognized PNG"),
                Some(Dimensions::raster((30, 20)))
            );
            assert_eq!(
                inspect(&png(6, false), media, true, 1.).expect("recognized PNG"),
                Some(Dimensions {
                    width: 20.,
                    height: 30.,
                    orientation: 6
                })
            );
            assert_eq!(
                inspect(&png(6, true), media, true, 1.).expect("recognized PNG"),
                Some(Dimensions::raster((30, 20)))
            );
            assert_eq!(
                inspect(&png(9, false), media, true, 1.).expect("recognized PNG"),
                Some(Dimensions::raster((30, 20)))
            );
        }
        assert_eq!(common::exif_block_orientation(b"II*\0\xff\xff\xff\xff"), 1);
    }

    #[test]
    fn a_signature_overrides_a_mislabeled_raster_type() {
        for media in [
            "image/png",
            "IMAGE/GIF",
            "image/jpeg",
            "image/webp; v=1",
            "text/plain",
        ] {
            assert_eq!(
                inspect(&png(1, false), media, true, 1.),
                Ok(Some(Dimensions::raster((30, 20))))
            );
            assert_eq!(
                inspect(b"GIF89a\x1e\0\x14\0", media, true, 1.),
                Ok(Some(Dimensions::raster((30, 20))))
            );
        }
    }

    #[test]
    fn a_broken_header_does_not_turn_an_answered_request_into_a_load() {
        for (bytes, media) in [
            (b"".as_slice(), "image/png"),
            (b"GIF90a\x01\0\x02\0", "IMAGE/GIF; charset=utf-8"),
            (b"\x89P......................", "image/png"),
            (b"GIF89a", "text/plain"),
            (b"GIF87a", ""),
            (b"\x89PNG\r\n\x1a\n", "application/octet-stream"),
            (b"\xff\xd8\xff", "image/jpeg"),
            (b"RIFF....WEBPVP", "image/webp"),
            (b"<!doctype html>", "image/png"),
        ] {
            for local in [false, true] {
                assert_eq!(inspect(bytes, media, local, 1.), Err(()), "{media}");
            }
        }
    }

    #[test]
    fn unmeasured_formats_and_local_non_images_are_distinct() {
        for bytes in [b"BM".as_slice(), b"....ftyp", b"\0\0\x01\0", b"\0\0\x02\0"] {
            assert_eq!(inspect(bytes, "text/plain", true, 1.), Ok(None));
        }
        assert_eq!(inspect(b"not an image", "text/plain", true, 1.), Err(()));
        assert_eq!(inspect(b"?", "image/avif", true, 1.), Ok(None));
        assert_eq!(inspect(b"?", "", false, 1.), Ok(None));
    }
}

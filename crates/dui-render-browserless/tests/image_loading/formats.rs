use super::{html, images, load, loaded, module, only_image};
use miniz_oxide::deflate::compress_to_vec_zlib;
use serde_json::{Value, json};

fn chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    bytes.extend((data.len() as u32).to_be_bytes());
    bytes.extend(kind);
    bytes.extend(data);
    let mut crc = u32::MAX;
    for byte in kind.iter().chain(data) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                0xedb88320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    bytes.extend((!crc).to_be_bytes());
}

pub(super) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut bytes, b"IHDR", &header);
    let mut row = vec![255; 1 + 4 * width as usize];
    row[0] = 0;
    chunk(
        &mut bytes,
        b"IDAT",
        &compress_to_vec_zlib(&row.repeat(height as usize), 6),
    );
    chunk(&mut bytes, b"IEND", &[]);
    bytes
}

fn gallery(files: &[(&str, Vec<u8>)]) -> Value {
    let body: String = files
        .iter()
        .map(|(name, _)| format!(r#"<img src="/{name}">"#))
        .collect();
    module(&body, "", files, 1024, json!({}))
}

fn exif(orientation: u8) -> [u8; 26] {
    let mut block = *b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\0\0\0\0\0\0\0";
    block[19] = orientation;
    block
}

fn jpeg(orientation: u8) -> Vec<u8> {
    let mut bytes = b"\xff\xd8\xff\xe1\x00\x22Exif\0\0".to_vec();
    bytes.extend(exif(orientation));
    bytes.extend([
        0xff, 0xc0, 0, 11, 8, 0, 5, 0, 4, 1, 1, 0x11, 0, 0xff, 0xda, 0, 2, 0xff, 0xd9,
    ]);
    bytes
}

#[test]
fn exif_quarter_turn_swaps_png_and_jpeg_dimensions() {
    let mut turned = png(4, 5);
    // Insert the original metadata fixture after IHDR, including its zero CRC.
    turned.splice(
        33..33,
        b"\0\0\0\x1aeXIf"
            .iter()
            .copied()
            .chain(exif(8))
            .chain([0; 4]),
    );
    let report = gallery(&[
        ("turned.jpg", jpeg(6)),
        ("half.jpg", jpeg(3)),
        ("upright.jpg", jpeg(1)),
        ("turned.png", turned),
    ]);
    let expected = [
        (5, 4, Some(6)),
        (4, 5, Some(3)),
        (4, 5, None),
        (5, 4, Some(8)),
    ];
    assert_eq!(images(&report).len(), expected.len());
    for (image, (width, height, orientation)) in images(&report).iter().zip(expected) {
        assert_eq!(image["naturalWidth"], width);
        assert_eq!(image["naturalHeight"], height);
        assert_eq!(
            image.get("orientation"),
            orientation.map(Value::from).as_ref()
        );
    }
}

#[test]
fn webp_dimensions_cover_lossy_lossless_extended_and_chunk_boundaries() {
    let lossless = include_bytes!("lossless.webp");
    let mut unknown = lossless.to_vec();
    // Odd-length unknown chunk and its pad byte precede VP8L.
    unknown.splice(12..12, *b"zzzz\x03\0\0\0\x01\x02\x03\0");
    let size = (unknown.len() - 8) as u32;
    unknown[4..8].copy_from_slice(&size.to_le_bytes());
    let mut short = b"RIFF\x12\0\0\0WEBPVP8L\x05\0\0\0\x2f".to_vec();
    short.extend(((28u32 << 14) | 22).to_le_bytes());
    short.push(0);
    let files = [
        ("lossy.webp", include_bytes!("lossy.webp").to_vec()),
        ("lossless.webp", lossless.to_vec()),
        ("extended.webp", include_bytes!("extended.webp").to_vec()),
        ("lossless-after-unknown.webp", unknown),
        ("lossless-short-container.webp", short),
    ];
    let report = gallery(&files);
    assert_eq!(images(&report).len(), files.len());
    for ((image, (name, _)), (width, height)) in
        images(&report)
            .iter()
            .zip(files)
            .zip([(37, 23), (19, 11), (41, 17), (19, 11), (23, 29)])
    {
        assert_eq!(image["url"], format!("https://generated.example/{name}"));
        loaded(image, width, height);
        assert_eq!(image["reason"], "loaded");
    }
}

#[test]
fn data_url_reports_intrinsic_size() {
    let script = r#"
    const image = new Image();
    image.src = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAFCAYAAABirU3bAAAAD0lEQVR4nGP4jwYYqCAAADvQT7HgmUHIAAAAAElFTkSuQmCC';
    image.onload = () => document.body.setAttribute('data-data-url-size', image.naturalWidth + 'x' + image.naturalHeight);
  "#;
    let report = load(script, &[]);
    loaded(only_image(&report), 4, 5);
    assert!(html(&report).contains(r#"data-data-url-size="4x5""#));
}

#[test]
fn density_correction_truncates_fractional_dimensions() {
    let script = r#"
    const image = new Image();
    image.srcset = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAUAAAAHCAYAAADAp4fuAAAAD0lEQVR4nGP4jwUwDKggAAy5i3W5sLbxAAAAAElFTkSuQmCC 2x';
    image.onload = () => document.body.setAttribute('data-density-size', image.naturalWidth + 'x' + image.naturalHeight);
  "#;
    let report = load(script, &[]);
    loaded(only_image(&report), 2, 3);
    assert!(html(&report).contains(r#"data-density-size="2x3""#));
}

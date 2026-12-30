//! Small pictures for the image cells, written into the fixture as data URLs so that the cells
//! need no asset files, and the CSS of the images of a float area or a list marker. The PNG
//! data is one stored zlib block written here, so the bytes do not depend on a compressor.
use crate::css::{gradient_css, kebab, position_css, text};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::Crc;
use serde_json::Value;

type Rgb = [u8; 3];

fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
    let body = [name.as_slice(), data].concat();
    let mut crc = Crc::new();
    crc.update(&body);
    [
        size.to_be_bytes().as_slice(),
        &body,
        &crc.sum().to_be_bytes(),
    ]
    .concat()
}

/// RFC 1950/1951: a zlib stream of one uncompressed block, of at most 65535 bytes.
fn stored_zlib(data: &[u8]) -> Vec<u8> {
    let size = u16::try_from(data.len()).unwrap_or(u16::MAX);
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    [
        [0x78, 0x01, 1].as_slice(),
        &size.to_le_bytes(),
        &(!size).to_le_bytes(),
        data,
        &((b << 16) | a).to_be_bytes(),
    ]
    .concat()
}

/// An opaque RGB PNG; `orientation` is the Exif orientation tag (0x0112) of an eXIf chunk.
fn png_data_url(
    (width, height): (u8, u8),
    pixel: impl Fn(u8, u8) -> Rgb,
    orientation: Option<u8>,
) -> String {
    let mut rows = Vec::new();
    for y in 0..height {
        rows.push(0);
        for x in 0..width {
            rows.extend(pixel(x, y));
        }
    }
    let header = [0, 0, 0, width, 0, 0, 0, height, 8, 2, 0, 0, 0];
    // A big-endian TIFF header with one IFD entry: the orientation, a SHORT of count 1.
    let exif = orientation.map_or_else(Vec::new, |turn| {
        let tag = [
            0x4d, 0x4d, 0, 0x2a, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, turn, 0, 0, 0, 0,
            0, 0,
        ];
        chunk(b"eXIf", &tag)
    });
    let png = [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", &header),
        exif,
        chunk(b"IDAT", &stored_zlib(&rows)),
        chunk(b"IEND", &[]),
    ];
    format!("data:image/png;base64,{}", STANDARD.encode(png.concat()))
}

/// A 4x3 checker of orange and blue, whose pixels show how an image is sampled.
pub fn checker() -> String {
    let pixel = |x, y| {
        if (x + y) % 2 == 1 {
            [255, 160, 0]
        } else {
            [0, 40, 160]
        }
    };
    png_data_url((4, 3), pixel, None)
}

/// Four colored quarters stored lying down; Exif 6 turns them a quarter clockwise.
pub fn turned() -> String {
    let pixel = |x, y| match (y < 2, x < 4) {
        (true, true) => [255, 0, 0],
        (true, false) => [0, 160, 0],
        (false, true) => [0, 0, 255],
        (false, false) => [255, 200, 0],
    };
    png_data_url((8, 4), pixel, Some(6))
}

/// A 50x50 picture with a 10px frame of red and blue around a green middle. Fifty pixels make
/// the crop shapes' percentages whole pixels: Chrome samples a fractional view box edge
/// differently at different heights of the page.
pub fn framed() -> String {
    let pixel = |x: u8, y: u8| {
        if (10..40).contains(&x) && (10..40).contains(&y) {
            [0, 160, 0]
        } else if (x + y) % 20 < 10 {
            [220, 0, 0]
        } else {
            [0, 0, 220]
        }
    };
    png_data_url((50, 50), pixel, None)
}

/// The CSS image of an image value, or `None` for a form the cells do not use. Its gradients'
/// stops all stand at percentages.
pub fn image_css(value: &Value) -> Option<String> {
    let paint = &value["paint"];
    let kind = paint["kind"].as_str()?;
    let at = || format!("at {}", position_css(&paint["center"]));
    let stops = || {
        let stop = |stop: &Value| {
            format!(
                "{} {}%",
                text(&stop["color"]),
                text(&stop["start"]["value"])
            )
        };
        let stops: Vec<String> = paint["stops"].as_array()?.iter().map(stop).collect();
        Some(stops.join(", "))
    };
    match kind {
        "linearGradient" => gradient_css(paint),
        "radialGradient" => Some(format!(
            "radial-gradient({} {} {}, {})",
            text(&paint["shape"]),
            kebab(paint["extent"].as_str()?),
            at(),
            stops()?
        )),
        "conicGradient" => Some(format!(
            "conic-gradient(from {}deg {}, {})",
            text(&paint["fromAngle"]),
            at(),
            stops()?
        )),
        // The check stages the cell pictures in `assets`, beside the folder of the page.
        "image" => {
            let asset = paint["reference"]["asset"].as_str()?;
            Some(format!("url(\"../assets/{asset}\")"))
        }
        _ => None,
    }
}

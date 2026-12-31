//! Count the pixels that differ between two opaque screens.
use crate::{Result, files};
use std::{io::Cursor, path::Path};

/// A channel may differ by this much, out of 255.
const TOLERANCE: u8 = 12;

pub(crate) struct Screen {
    pub(crate) width: u32,
    height: u32,
    pub(crate) rgba: Vec<[u8; 4]>,
}

fn differs(a: [u8; 4], b: [u8; 4]) -> bool {
    a.into_iter()
        .zip(b)
        .take(3)
        .any(|(a, b)| a.abs_diff(b) > TOLERANCE)
}

pub(crate) fn raster(bytes: &[u8]) -> Result<Screen> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("Oversized screen")?];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    let rgba = data
        .chunks_exact(info.color_type.samples())
        .map(|pixel| match *pixel {
            [gray] => [gray, gray, gray, 255],
            [gray, alpha] => [gray, gray, gray, alpha],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a, ..] => [r, g, b, a],
            [] => [0; 4],
        })
        .collect::<Vec<_>>();
    Ok(Screen {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn decode(bytes: &[u8]) -> Result<Screen> {
    let screen = raster(bytes)?;
    let rgba = &screen.rgba;
    ensure!(
        rgba.iter().all(|pixel| pixel[3] == 255),
        "Expected opaque viewport"
    );
    let first = *rgba.first().ok_or("Empty viewport")?;
    let ink = rgba.iter().filter(|pixel| differs(**pixel, first)).count();
    ensure!(ink * 1000 >= rgba.len(), "Empty viewport");
    Ok(screen)
}

/// Refuses a blank screen. A single screen has nothing to differ from.
pub(crate) fn measure(original: &[u8], result: Option<&[u8]>) -> Result<u64> {
    let original = decode(original)?;
    let Some(result) = result else { return Ok(0) };
    let result = decode(result)?;
    ensure!(
        (original.width, original.height) == (result.width, result.height),
        "Different viewport sizes"
    );
    Ok(original
        .rgba
        .iter()
        .zip(&result.rgba)
        .filter(|(a, b)| differs(**a, **b))
        .count() as u64)
}

pub(crate) fn run(args: &[String]) -> Result {
    let (original, result) = match args {
        [original] => (original, None),
        [original, result] => (original, Some(files::read(Path::new(result))?)),
        _ => return Err(crate::USAGE.into()),
    };
    println!(
        "{}",
        measure(&files::read(Path::new(original))?, result.as_deref())?
    );
    Ok(())
}

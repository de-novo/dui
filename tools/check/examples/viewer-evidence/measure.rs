//! Explicit offline verification of capture pairs. Neither a replay nor image similarity
//! proves visibility.
use crate::{
    Result,
    files::{hash, is_digest, parent},
    json::{Json, obj},
    proof::{require, text},
};
use flate2::{Crc, Decompress, FlushDecompress, Status};
use std::{collections::HashMap, fs, io::Cursor, os::unix::fs::MetadataExt, path::Path};

pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

const WINDOW: usize = 11;

/// A single scale, 11x11 Gaussian window, sigma 1.5.
fn kernel() -> [f64; WINDOW] {
    let weights: [f64; WINDOW] = std::array::from_fn(|i| (-(i as f64 - 5.0).powi(2) / 4.5).exp());
    let sum: f64 = weights.iter().sum();
    weights.map(|weight| weight / sum)
}

fn luminance(image: &Image) -> Result<Vec<f64>> {
    let Image {
        width,
        height,
        rgba,
    } = image;
    require(rgba.len() == width * height * 4, "Invalid RGBA buffer")?;
    let (pixels, _) = rgba.as_chunks::<4>();
    require(
        pixels.iter().all(|pixel| pixel[3] == 255),
        "Expected opaque captures",
    )?;
    let values: Vec<f64> = pixels
        .iter()
        .map(|[r, g, b, _]| {
            f64::from(299 * u32::from(*r) + 587 * u32::from(*g) + 114 * u32::from(*b)) / 1000.0
        })
        .collect();
    require(
        values.iter().any(|value| *value != values[0]),
        "Uniform capture has no comparable content",
    )?;
    Ok(values)
}

fn weigh(into: &mut [f64; 5], weight: f64, [x, y]: [f64; 2]) {
    into[0] += weight * x;
    into[1] += weight * y;
    into[2] += weight * x * x;
    into[3] += weight * y * y;
    into[4] += weight * x * y;
}

/// The mean structural similarity over every whole window. Computes separable means of
/// x, y, x*x, y*y and x*y while retaining just eleven horizontal rows.
pub fn similarity(left: &Image, right: &Image) -> Result<f64> {
    let (width, height) = (left.width, left.height);
    require(
        width == right.width && height == right.height && width >= WINDOW && height >= WINDOW,
        "Misaligned captures",
    )?;
    let (a, b) = (luminance(left)?, luminance(right)?);
    let kernel = kernel();
    let cols = width - (WINDOW - 1);
    let mut lines = vec![vec![[0.0; 5]; cols]; WINDOW];
    let (c1, c2) = (2.55_f64.powi(2), 7.65_f64.powi(2));
    let mut total = 0.0;
    for (row, (a, b)) in a.chunks(width).zip(b.chunks(width)).enumerate() {
        let windows = a.windows(WINDOW).zip(b.windows(WINDOW));
        for (cell, (a, b)) in lines[row % WINDOW].iter_mut().zip(windows) {
            *cell = [0.0; 5];
            for ((weight, x), y) in kernel.iter().zip(a).zip(b) {
                weigh(cell, *weight, [*x, *y]);
            }
        }
        if row + 1 < WINDOW {
            continue;
        }
        let mut means = vec![[0.0; 5]; cols];
        for (step, weight) in kernel.iter().enumerate() {
            for (means, cell) in means.iter_mut().zip(&lines[(row + 1 + step) % WINDOW]) {
                for (mean, value) in means.iter_mut().zip(cell) {
                    *mean += value * weight;
                }
            }
        }
        for [x, y, xx, yy, xy] in means {
            total += ((2.0 * x * y + c1) * (2.0 * (xy - x * y) + c2))
                / ((x * x + y * y + c1) * (xx - x * x + yy - y * y + c2));
        }
    }
    Ok((total / (cols * (height - (WINDOW - 1))) as f64).clamp(0.0, 1.0))
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes(word.try_into().ok()?))
}

/// Check the pinned dimensions before allocating decoded pixels. Do not silently
/// composite alpha, animation or a palette onto a chosen background. Returns the
/// compressed pixels.
fn inspect(bytes: &[u8], size: (u64, u64)) -> Result<Vec<u8>> {
    require(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "Invalid PNG signature",
    )?;
    let mut offset = 8;
    let mut pixels = Vec::new();
    let mut done = false;
    while offset < bytes.len() && !done {
        require(offset + 12 <= bytes.len(), "Incomplete PNG chunk")?;
        let length = word(bytes, offset).ok_or("Incomplete PNG chunk")? as usize;
        let end = offset + 8 + length;
        let name = &bytes[offset + 4..offset + 8];
        let checksum = bytes.get(offset + 4..end).map(|chunk| {
            let mut crc = Crc::new();
            crc.update(chunk);
            crc.sum()
        });
        require(
            checksum.is_some() && checksum == word(bytes, end),
            "Corrupt PNG",
        )?;
        if offset == 8 {
            let field = |at: usize| word(bytes, at).map(u64::from);
            require(
                name == b"IHDR"
                    && length == 13
                    && field(16) == Some(size.0)
                    && field(20) == Some(size.1)
                    && bytes[26..28] == [0, 0],
                "Capture viewport mismatch",
            )?;
        } else {
            require(
                ![b"IHDR", b"acTL", b"tRNS"].iter().any(|kind| name == *kind),
                "Unsupported PNG chunk",
            )?;
        }
        if name == b"IDAT" {
            pixels.extend_from_slice(&bytes[offset + 8..end]);
        }
        offset = end + 4;
        done = name == b"IEND" && length == 0;
        if name == b"IEND" {
            break;
        }
    }
    require(done && offset == bytes.len(), "Incomplete PNG")?;
    Ok(pixels)
}

/// The decoder ignores the checksum of the pixels and any extra row. A capture has
/// exactly the rows of its header.
fn inflates(pixels: &[u8], length: usize) -> bool {
    let mut row = vec![0; length + 1];
    let mut stream = Decompress::new(true);
    let end = stream.decompress(pixels, &mut row, FlushDecompress::Finish);
    matches!(end, Ok(Status::StreamEnd)) && stream.total_out() == length as u64
}

fn decode(bytes: &[u8], compressed: &[u8]) -> Result<Image> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
    let info = reader.info();
    let (width, height) = (info.width as usize, info.height as usize);
    let channels = match (info.bit_depth, info.color_type, info.interlaced) {
        (png::BitDepth::Eight, png::ColorType::Rgb, false) => 3,
        (png::BitDepth::Eight, png::ColorType::Rgba, false) => 4,
        (depth, color, interlaced) => {
            return Err(format!(
                "unsupported PNG format bitDepth={depth:?} colorType={color:?} interlace={interlaced}"
            )
            .into());
        }
    };
    require(
        inflates(compressed, height * (width * channels + 1)),
        "incomplete PNG: damaged or unexpected pixel data",
    )?;
    let mut pixels = vec![0; width * height * channels];
    reader
        .next_frame(&mut pixels)
        .map_err(|error| format!("incomplete PNG: {error}"))?;
    if channels == 3 {
        let (rgb, _) = pixels.as_chunks::<3>();
        pixels = rgb.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
    }
    Ok(Image {
        width,
        height,
        rgba: pixels,
    })
}

struct Capture {
    image: Image,
    file: (u64, u64),
}

fn capture(root: &Path, side: &Json, size: (u64, u64)) -> Result<Capture> {
    let name = side["image"].str().filter(|_| is_digest(&side["sha256"]));
    let name = name.ok_or("Missing image identity")?;
    let path = root.join(name).canonicalize()?;
    require(
        path.starts_with(root) && path != root,
        "Image outside measurement directory",
    )?;
    let info = fs::metadata(&path)?;
    require(
        info.is_file() && info.len() <= 16 * 1024 * 1024,
        "Invalid capture size",
    )?;
    let bytes = fs::read(&path)?;
    require(side["sha256"].is(&hash(&bytes)), "Changed capture")?;
    let compressed = inspect(&bytes, size)?;
    Ok(Capture {
        image: decode(&bytes, &compressed)?,
        file: (info.dev(), info.ino()),
    })
}

/// The one visible box of a probe. A duplicate or hidden box proves nothing.
fn rectangle(boxes: &[Json], id: &Json, size: (u64, u64)) -> Option<[f64; 4]> {
    let mut found = boxes.iter().filter(|item| item["id"] == *id);
    let item = found.next().filter(|_| found.next().is_none())?;
    let axis = |name: &str| item[name].num().filter(|value| value.is_finite());
    let [x, y] = [axis("x")?, axis("y")?];
    let [width, height] = [axis("width")?, axis("height")?];
    let visible = width > 0.0
        && height > 0.0
        && x < size.0 as f64
        && y < size.1 as f64
        && x + width > 0.0
        && y + height > 0.0;
    visible.then_some([x, y, width, height])
}

fn pair(item: &Json, pair: &Json, root: &Path) -> Result<Json> {
    let size = item["width"].count().zip(item["height"].count());
    let size = size
        .filter(|size| [(390, 844), (768, 1024), (1440, 920)].contains(size))
        .ok_or("Invalid viewport")?;
    let probes = item["probes"].items();
    let named = |probe: &Json| {
        probe
            .str()
            .is_some_and(|name| !crate::files::trim(name).is_empty())
    };
    let distinct = |(index, probe): (usize, &Json)| !probes[..index].contains(probe);
    require(
        !probes.is_empty() && probes.iter().all(named) && probes.iter().enumerate().all(distinct),
        "Expected preselected probes",
    )?;
    let (reference, viewer) = (&pair["reference"], &pair["viewer"]);
    let boxes = reference["boxes"].arr().zip(viewer["boxes"].arr());
    let (expected, actual) = boxes.ok_or("Missing box lists")?;
    let errors: Vec<Json> = probes
        .iter()
        .map(|id| {
            let boxes = rectangle(expected, id, size).zip(rectangle(actual, id, size));
            let delta = boxes.map(|(a, b)| {
                let deltas = a.iter().zip(&b).map(|(a, b)| (a - b).abs());
                deltas.fold(0.0, f64::max)
            });
            delta
                .filter(|delta| delta.is_finite())
                .map_or(Json::Null, Json::from)
        })
        .collect();
    let left = capture(root, reference, size)?;
    let right = capture(root, viewer, size)?;
    require(left.file != right.file, "Expected separate image files")?;
    Ok(obj! {
        "evidenceKey" => &pair["evidenceKey"],
        "probes" => &item["probes"],
        "geometryErrorsPx" => errors,
        "ssim" => similarity(&left.image, &right.image)?,
        "referenceSha256" => &reference["sha256"],
        "viewerSha256" => &viewer["sha256"],
    })
}

pub fn compare(assessment: &Json, pairs: &Json, directory: &Path) -> Result<Json> {
    require(
        assessment["version"].num() == Some(1.0)
            && pairs["version"].num() == Some(1.0)
            && is_digest(&assessment["campaign"])
            && assessment["campaign"] == pairs["campaign"],
        "Campaign mismatch",
    )?;
    let mut available = HashMap::new();
    for item in assessment["cases"].items() {
        if is_digest(&item["evidenceKey"]) {
            let fresh = available.insert(text(&item["evidenceKey"]), item).is_none();
            require(fresh, "Duplicate assessment case")?;
        }
    }
    let root = directory.canonicalize()?;
    require(!pairs["cases"].items().is_empty(), "Missing capture pairs")?;
    let mut cases = Vec::new();
    for entry in pairs["cases"].items() {
        let item = available
            .remove(&text(&entry["evidenceKey"]))
            .ok_or("Unknown or duplicate replay")?;
        cases.push(pair(item, entry, &root)?);
    }
    Ok(obj! {
        "version" => 1.0,
        "campaign" => &assessment["campaign"],
        "cases" => cases,
    })
}

pub fn directory(pairs: &Path) -> Result<std::path::PathBuf> {
    Ok(parent(&crate::files::absolute(pairs)?).into())
}

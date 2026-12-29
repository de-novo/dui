//! Similarity of capture pairs, bound to their exact bytes and replay.
use super::*;
use crate::{
    files::hash,
    measure::{Image, compare, similarity},
};
use std::io::Write;

/// Two halves of one shade each.
fn image(width: usize, height: usize, low: u8, high: u8) -> Image {
    let shade = |index: usize| {
        if (index % width) * 2 < width {
            low
        } else {
            high
        }
    };
    let rgba = (0..width * height)
        .flat_map(|index| [shade(index), shade(index), shade(index), 255])
        .collect();
    Image {
        width,
        height,
        rgba,
    }
}

fn png(width: usize, height: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_filter(png::Filter::NoFilter);
    encoder
        .write_header()?
        .write_image_data(&image(width, height, 0, 255).rgba)?;
    Ok(bytes)
}

fn chunk(kind: &[u8], payload: &[u8]) -> Vec<u8> {
    let body = [kind, payload].concat();
    let mut crc = flate2::Crc::new();
    crc.update(&body);
    let length = payload.len() as u32;
    [&length.to_be_bytes()[..], &body, &crc.sum().to_be_bytes()].concat()
}

/// A file with valid chunks around these compressed pixels.
fn packed(
    (width, height): (usize, usize),
    pack: impl FnOnce(Vec<u8>) -> Result<Vec<Vec<u8>>>,
) -> Result<Vec<u8>> {
    let mut header = [(width as u32).to_be_bytes(), (height as u32).to_be_bytes()].concat();
    header.extend([8, 6, 0, 0, 0]);
    let row = [&[0], &image(width, 1, 0, 255).rgba[..]].concat();
    let pixels = row.repeat(height);
    Ok([
        &b"\x89PNG\r\n\x1a\n"[..],
        &chunk(b"IHDR", &header),
        &pack(pixels)?.concat(),
        &chunk(b"IEND", &[]),
    ]
    .concat())
}

fn zlib(pixels: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(pixels)?;
    Ok(encoder.finish()?)
}

#[test]
fn similarity_checks_every_window_and_rejects_unusable_images() -> Result {
    let a = image(31, 32, 0, 255);
    assert!((similarity(&a, &a)? - 1.0).abs() < 1e-12);
    let mut b = image(31, 32, 255, 0);
    let score = similarity(&a, &b)?;
    assert!((0.0..0.95).contains(&score));
    assert_eq!(score, similarity(&b, &a)?);
    let mut last = image(31, 32, 0, 255);
    let blue = last.rgba.len() - 2;
    last.rgba[blue] = 0;
    assert!(similarity(&a, &last)? < 1.0);
    fails(similarity(&a, &image(32, 31, 0, 255)), "Misaligned");
    fails(similarity(&a, &image(31, 32, 1, 1)), "Uniform");
    b.rgba[3] = 20;
    fails(similarity(&a, &b), "opaque");
    Ok(())
}

#[test]
fn a_single_window_matches_the_analytic_constant_offset() -> Result {
    let score = similarity(&image(11, 11, 10, 60), &image(11, 11, 50, 100))?;
    let total: f64 = (0..11)
        .map(|i| (-(f64::from(i) - 5.0).powi(2) / 4.5).exp())
        .sum();
    let mean = 10.0 + 25.0 * (1.0 - 1.0 / total);
    let constant = 2.55_f64.powi(2);
    let expected =
        (2.0 * mean * (mean + 40.0) + constant) / (mean.powi(2) + (mean + 40.0).powi(2) + constant);
    assert!((score - expected).abs() < 1e-12);
    Ok(())
}

#[test]
fn pair_evidence_binds_exact_pixels_and_replay_and_leaves_unproved_probes_empty() -> Result {
    let folder = Folder::new()?;
    let (key, campaign) = ("e".repeat(64), "a".repeat(64));
    let file = |name: &str, bytes: &[u8], boxes: &str| {
        folder.write(name, bytes)?;
        Ok::<_, crate::Error>(
            obj! { "image" => name, "sha256" => hash(bytes), "boxes" => data(boxes)? },
        )
    };
    let assessment = obj! {
        "version" => 1.0,
        "campaign" => campaign.as_str(),
        "cases" => vec![obj! {
            "evidenceKey" => key.as_str(),
            "width" => 390.0,
            "height" => 844.0,
            "probes" => vec!["title", "absent", "ambiguous", "zero", "outside", "above"],
        }],
    };
    let shared = r#"{"id":"outside","x":390,"y":2,"width":80,"height":20},{"id":"above","x":-5,"y":-20,"width":80,"height":20}"#;
    let good = png(390, 844)?;
    let reference = file(
        "ref.png",
        &good,
        &format!(
            r#"[{{"id":"title","x":-5,"y":2,"width":80,"height":20}},{{"id":"ambiguous","x":-5,"y":2,"width":80,"height":20}},
                {{"id":"zero","x":-5,"y":2,"width":80,"height":20}},{shared}]"#
        ),
    )?;
    let boxes = format!(
        r#"[{{"id":"title","x":-4,"y":2,"width":80,"height":25}},{{"id":"ambiguous","x":-5,"y":2,"width":80,"height":20}},
            {{"id":"ambiguous","x":-5,"y":2,"width":80,"height":20}},{{"id":"zero","x":-5,"y":2,"width":0,"height":20}},{shared}]"#
    );
    let viewer = file("model.png", &good, &boxes)?;
    let pair = |viewer: &Json| {
        obj! { "evidenceKey" => key.as_str(), "reference" => &reference, "viewer" => viewer }
    };
    let input = |cases: Vec<Json>| {
        obj! { "version" => 1.0, "campaign" => campaign.as_str(), "cases" => cases }
    };
    let run = |input: &Json| compare(&assessment, input, folder.0.path());
    fails(run(&input(vec![pair(&reference)])), "separate image");
    let valid = input(vec![pair(&viewer)]);
    let result = run(&valid)?;
    let sample = &result["cases"][0];
    same(&sample["geometryErrorsPx"], "[5,null,null,null,null,null]")?;
    assert!((sample["ssim"].num().ok_or("No score")? - 1.0).abs() < 1e-12);
    assert!(!sample.has("rendered") && !sample.has("localeMatched"));
    let mut foreign = valid.clone();
    put(&mut foreign, "campaign", key.as_str());
    fails(run(&foreign), "Campaign");
    let mut unknown = valid.clone();
    put(&mut unknown, "cases.0.evidenceKey", campaign.as_str());
    fails(run(&unknown), "Unknown");
    fails(run(&input(vec![pair(&viewer), pair(&viewer)])), "duplicate");
    folder.write("model.png", "changed")?;
    fails(run(&valid), "Changed");
    let mut damaged = good.clone();
    damaged[40] ^= 1;
    let size = (390, 844);
    let whole = packed(size, |pixels| {
        let data = zlib(&pixels)?;
        let (first, second) = data.split_at(data.len() / 2);
        Ok(vec![chunk(b"IDAT", first), chunk(b"IDAT", second)])
    })?;
    assert_eq!(
        run(&input(vec![pair(&file("whole.png", &whole, &boxes)?)]))?["cases"][0]["ssim"],
        sample["ssim"]
    );
    let short = packed(size, |pixels| {
        Ok(vec![chunk(b"IDAT", &zlib(&pixels[..pixels.len() - 1])?)])
    })?;
    let long = packed(size, |mut pixels| {
        pixels.extend_from_within(..390 * 4 + 1);
        Ok(vec![chunk(b"IDAT", &zlib(&pixels)?)])
    })?;
    let checksum = packed(size, |pixels| {
        let mut data = zlib(&pixels)?;
        let last = data.len() - 1;
        data[last] ^= 1;
        Ok(vec![chunk(b"IDAT", &data)])
    })?;
    // The PNG specification requires consecutive IDAT chunks.
    let parted = packed(size, |pixels| {
        let data = zlib(&pixels)?;
        let (first, second) = data.split_at(data.len() / 2);
        let text = chunk(b"tEXt", b"a\0b");
        Ok(vec![chunk(b"IDAT", first), text, chunk(b"IDAT", second)])
    })?;
    for (name, bytes, expected) in [
        ("wrong.png", png(390, 843)?, "viewport"),
        ("short.png", short, "incomplete PNG"),
        ("long.png", long, "incomplete PNG"),
        ("checksum.png", checksum, "incomplete PNG"),
        ("parted.png", parted, "incomplete PNG"),
        ("broken.png", damaged, "Corrupt PNG"),
    ] {
        fails(
            run(&input(vec![pair(&file(name, &bytes, &boxes)?)])),
            expected,
        );
    }
    Ok(())
}

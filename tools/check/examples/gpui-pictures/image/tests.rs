use super::*;

fn picture(alpha: [u8; 4]) -> Image {
    Image {
        width: 2,
        height: 2,
        channels: 4,
        pixels: alpha.into_iter().flat_map(|a| [9, 9, 9, a]).collect(),
    }
}

#[test]
fn window_coverage() -> Result<()> {
    let mut image = picture([0, 18, 255, 18]);
    let past = |image: &Image, w, h, s| -> Result<[bool; 4]> {
        let end = window_end(image, w, h, s)?;
        Ok(std::array::from_fn(|i| end(i % 2, i / 2)))
    };
    assert_eq!(past(&image, 1.07, 2., 1.)?, [false, true, false, true]);
    assert_eq!(past(&image, 2., 1.5, 1.)?, [false, false, false, true]);
    assert_eq!(past(&image, 2., 2., 1.)?, [false; 4]);
    assert_eq!(past(&image, 2.0009, 2., 1.)?, [false; 4]);
    assert_eq!(past(&image, 1.5, 1., 2.)?, [false; 4]);
    image.pixels[11] = 0;
    assert_eq!(past(&image, 2., 2., 1.)?, [false; 4]);
    image.pixels[15] = 0;
    assert_eq!(past(&image, 2., 2., 1.)?, [false, false, true, true]);
    Ok(())
}

#[test]
fn reports() {
    let row = ReportRow {
        id: "button",
        scene: "light",
        skipped: 3,
        ..Default::default()
    };
    let other = ReportRow {
        id: "switch",
        scene: "dark",
        ..Default::default()
    };
    assert_eq!(
        report_skipped(&[
            row,
            other,
            ReportRow {
                id: "broken",
                ..other
            }
        ]),
        [
            "past the window's end: button (light) 3 px",
            "1 pictures with differing pixels past the window's end, not counted"
        ]
    );
    let half = ReportRow {
        id: "half",
        scene: "light",
        verdict: "near",
        pixels: 80,
        gap: Some(Gap {
            of: "host",
            what: "whole points",
        }),
        ..Default::default()
    };
    assert_eq!(
        report_gaps(&[half, other]),
        [
            "known difference of host: half (light) near, 80 px: whole points",
            "1 pictures show a known difference, counted as what they are"
        ]
    );
    assert!(!gaps_gone(&[half]));
    let gone = ReportRow {
        verdict: "equal",
        pixels: 0,
        ..half
    };
    assert_eq!(
        report_gaps(&[gone])[0],
        "known difference is gone: half (light)"
    );
    assert!(gaps_gone(&[gone]));
    assert!(
        report_gaps(&[ReportRow {
            verdict: "equal",
            ..other
        }])
        .is_empty()
    );
}

#[test]
fn bounds_threshold_and_alpha() -> Result<()> {
    let a = picture([0; 4]);
    let mut b = Image {
        width: 2,
        height: 2,
        channels: 3,
        pixels: vec![9; 12],
    };
    assert_eq!(difference(&a, &b, 0)?, (0, String::new()));
    assert_eq!(rgba_pixels(&b)?, picture([255; 4]).pixels);
    b.pixels[5] = 255;
    assert_eq!(marks(&a, &b, 246)?, [0; 4]);
    assert_eq!(marks(&a, &b, 245)?, [0, 1, 0, 0]);
    b.pixels[6] = 0;
    assert_eq!(difference(&b, &a, 8)?, (2, "2 pixels in 2x2 at 0,0".into()));
    b.pixels.swap(5, 11);
    let mut c = picture([255; 4]);
    c.pixels[2] = 255;
    c.pixels[4] = 0;
    assert_eq!(exact_marks(&b, &c, 0)?, [1; 4]);
    assert_eq!(marks(&b, &c, 0)?, [0; 4]);
    Ok(())
}

#[test]
fn png_and_invalid_inputs() -> Result<()> {
    let mut image = picture([0, 18, 255, 18]);
    let bytes = encode(2, 2, &image.pixels)?;
    assert_eq!(decode(&bytes)?, image);
    assert!(decode(&bytes[..bytes.len() / 2]).is_err());
    assert_eq!(pixel_at(&image, 1, 1)?, [9; 3]);
    assert!(pixel_at(&image, 2, 0).is_err());
    assert!(encode(usize::MAX, 2, &[]).is_err());
    assert!(encode(0, 1, &[]).is_err());
    assert!(encode(2, 2, &[]).is_err());
    image.width = 1;
    assert!(marks(&image, &picture([0; 4]), 0).is_err());
    assert!(marks(&image, &image, 0).is_err());
    image.channels = 8;
    assert!(image.validate().is_err());
    Ok(())
}

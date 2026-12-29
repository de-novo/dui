use super::{Image, Result};

/// Only translucent pixels in a fractional or entirely empty final strip qualify.
pub fn window_end(
    image: &Image,
    width: f64,
    height: f64,
    scale: f64,
) -> Result<impl Fn(usize, usize) -> bool + '_> {
    image.validate()?;
    let broken = |length: f64| {
        let pixels = length * scale;
        (pixels - pixels.round()).abs() > 1e-3
    };
    let alpha = move |x: usize, y: usize| {
        if image.channels == 4 {
            image.pixels[(y * image.width + x) * 4 + 3]
        } else {
            255
        }
    };
    let last_x = image.width - 1;
    let last_y = image.height - 1;
    let column = broken(width) || (0..image.height).all(|y| alpha(last_x, y) == 0);
    let row = broken(height) || (0..image.width).all(|x| alpha(x, last_y) == 0);
    Ok(move |x, y| {
        x <= last_x
            && y <= last_y
            && ((column && x == last_x) || (row && y == last_y))
            && alpha(x, y) < 255
    })
}

#[derive(Default, Clone, Copy)]
pub struct ReportRow<'a> {
    pub id: &'a str,
    pub scene: &'a str,
    pub skipped: usize,
    pub verdict: &'a str,
    pub pixels: usize,
    pub gap: Option<Gap<'a>>,
}
#[derive(Clone, Copy)]
pub struct Gap<'a> {
    pub of: &'a str,
    pub what: &'a str,
}

pub fn report_skipped(rows: &[ReportRow<'_>]) -> Vec<String> {
    let mut lines: Vec<_> = rows
        .iter()
        .filter(|r| r.skipped > 0)
        .map(|r| {
            format!(
                "past the window's end: {} ({}) {} px",
                r.id, r.scene, r.skipped
            )
        })
        .collect();
    lines.push(format!(
        "{} pictures with differing pixels past the window's end, not counted",
        lines.len()
    ));
    lines
}
pub fn report_gaps(rows: &[ReportRow<'_>]) -> Vec<String> {
    let mut lines: Vec<_> = rows
        .iter()
        .filter_map(|r| {
            let gap = r.gap?;
            Some(if r.verdict == "equal" {
                format!("known difference is gone: {} ({})", r.id, r.scene)
            } else {
                format!(
                    "known difference of {}: {} ({}) {}, {} px: {}",
                    gap.of, r.id, r.scene, r.verdict, r.pixels, gap.what
                )
            })
        })
        .collect();
    if !lines.is_empty() {
        lines.push(format!(
            "{} pictures show a known difference, counted as what they are",
            lines.len()
        ))
    }
    lines
}
pub fn gaps_gone(rows: &[ReportRow<'_>]) -> bool {
    rows.iter().any(|r| r.gap.is_some() && r.verdict == "equal")
}

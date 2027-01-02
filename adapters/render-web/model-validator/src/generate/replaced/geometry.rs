//! Independent expectations for the two quadrant images in a replaced-content scene.
//! Positions are measured in the target stage, before clipping to the content box.
use std::collections::BTreeMap;

const WIDTH: i32 = 56;
const HEIGHT: i32 = 40;

#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub(super) struct Image {
    pub name: &'static str,
    pub natural: (i32, i32),
    pub content: Rect,
    pub object: Rect,
}

pub(super) fn images(property: &str, kind: &str, value: &str) -> Option<[Image; 2]> {
    // Alignment in quarters of the remaining space, followed by pixel offsets.
    let (fit, ax, ay, dx, dy) = match (property, kind, value) {
        ("replacedContentFit", "keyword", "fill" | "contain" | "cover" | "none" | "scale-down") => {
            (value, 2, 2, 0, 0)
        }
        ("replacedContentPosition", "position", "keyword") => ("contain", 4, 4, 0, 0),
        ("replacedContentPosition", "position", "percentage") => ("contain", 1, 3, 0, 0),
        ("replacedContentPosition", "position", "length") => ("contain", 0, 0, 10, 20),
        ("replacedContentPosition", "position", "edge-offset") => ("contain", 4, 4, -10, -20),
        _ => return None,
    };
    let image = |name, x, w, h| {
        let content = Rect {
            x,
            y: 8,
            width: WIDTH,
            height: HEIGHT,
        };
        // Both source ratios divide the constrained dimensions exactly.
        let by_width = (WIDTH, h * WIDTH / w);
        let by_height = (w * HEIGHT / h, HEIGHT);
        let contain = by_width.min(by_height);
        let (width, height) = match fit {
            "fill" => (WIDTH, HEIGHT),
            "cover" => by_width.max(by_height),
            "contain" => contain,
            "scale-down" => contain.min((w, h)),
            _ => (w, h),
        };
        let object = Rect {
            x: x + ax * (WIDTH - width) / 4 + dx,
            y: content.y + ay * (HEIGHT - height) / 4 + dy,
            width,
            height,
        };
        Image {
            name,
            natural: (w, h),
            content,
            object,
        }
    };
    Some([image("landscape", 8, 48, 24), image("portrait", 88, 24, 48)])
}

// Quarter pixels let us compare centers, the 1/4 split and the 1.75 px exclusion exactly.
fn axis(center: i32, start: i32, size: i32, origin: i32, extent: i32) -> (i32, usize) {
    let local = center - 4 * start;
    let margin = [
        local,
        local - size,
        local - 4 * size,
        center - 4 * origin,
        center - 4 * (origin + extent),
    ]
    .into_iter()
    .map(i32::abs)
    .min()
    .expect("five edges");
    let band = if !(0..4 * size).contains(&local) {
        2
    } else {
        usize::from(local >= size)
    };
    (margin, band)
}

impl Image {
    /// Sample nearest each bin center and furthest from an edge for each visible color.
    /// Keep the first pixel in scan order on ties, then deduplicate in that same order.
    pub(super) fn samples(&self) -> impl Iterator<Item = (i32, i32, &'static str)> {
        let mut bins = [None; 16];
        let mut colors = [None; 5];
        let rect = self.object;
        let b = self.content;
        for row in 0..HEIGHT {
            let y = b.y + row;
            let (my, v) = axis(4 * y + 2, rect.y, rect.height, b.y, HEIGHT);
            for col in 0..WIDTH {
                let x = b.x + col;
                let (mx, u) = axis(4 * x + 2, rect.x, rect.width, b.x, WIDTH);
                let margin = mx.min(my);
                if margin < 7 {
                    continue;
                }
                let index = if u == 2 || v == 2 { 4 } else { 2 * v + u };
                let color = ["#ff0000", "#ffff00", "#0000ff", "#008000", "#dddddd"][index];
                let pixel = ((y, x), color);
                if colors[index].is_none_or(|(best, _)| margin > best) {
                    colors[index] = Some((margin, pixel));
                }
                let (bw, bh) = (WIDTH / 4, HEIGHT / 4);
                let bin = &mut bins[(4 * (row / bh) + col / bw) as usize];
                let distance = (2 * (col % bw) + 1 - bw).pow(2) + (2 * (row % bh) + 1 - bh).pow(2);
                if bin.is_none_or(|(best, _)| distance < best) {
                    *bin = Some((distance, pixel));
                }
            }
        }
        bins.into_iter()
            .chain(colors)
            .flatten()
            .map(|(_, pixel)| pixel)
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .map(|((y, x), color)| (x, y, color))
    }
}

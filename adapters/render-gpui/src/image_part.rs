//! Layers whose tile is a part of their picture (`part` of an image paint).

use crate::raster::{Pixel, Sampler};
use gpui::RenderImage;
use serde_json::Value;
use std::sync::Arc;

/// `x y width height` in shares of the picture.
type Shares = [f32; 4];

pub(crate) fn of(paint: &Value) -> Option<Shares> {
    let part = paint.get("part")?.as_array()?;
    let share = |at: usize| part.get(at)?.as_f64().map(|share| share as f32);
    let shares = [share(0)?, share(1)?, share(2)?, share(3)?];
    (shares[2] > 0.0 && shares[3] > 0.0).then_some(shares)
}

/// The size of the tile that shows the part, for a picture of this size.
pub(crate) fn of_size(paint: &Value, (width, height): (f32, f32)) -> (f32, f32) {
    match of(paint) {
        Some([.., across, down]) => (width * across, height * down),
        None => (width, height),
    }
}

/// How large the whole picture is when the tile has this size.
pub(crate) fn whole_size(part: Shares, (width, height): (f32, f32)) -> (f32, f32) {
    (width / part[2], height / part[3])
}

/// The colours of the part. A point near its edge mixes with the picture around it, and past
/// the picture its edge pixels go on, as SwiftUI `ImagePaint` does on macOS 26.5.
pub(crate) struct Part<'a> {
    pub(crate) picture: Sampler<'a>,
    pub(crate) part: Shares,
    /// Each point takes its nearest pixel.
    pub(crate) nearest: bool,
}

impl Part<'_> {
    pub(crate) fn sample(&self, x: f32, y: f32, tile: (f32, f32)) -> Pixel {
        let (width, height) = whole_size(self.part, tile);
        let (mut x, mut y) = (x + self.part[0] * width, y + self.part[1] * height);
        if let (
            true,
            Sampler::Image {
                width: columns,
                height: rows,
                ..
            },
        ) = (self.nearest, &self.picture)
        {
            let middle = |at: f32, side: f32, count: u32| {
                let texel = side / count as f32;
                ((at / texel).floor() + 0.5) * texel
            };
            (x, y) = (middle(x, width, *columns), middle(y, height, *rows));
        }
        self.picture.sample(x, y, width, height)
    }

    /// The tile as a picture of its own, for a layer that a transform draws.
    pub(crate) fn sprite(&self, columns: u32, rows: u32) -> Option<Arc<RenderImage>> {
        let tile = (columns as f32, rows as f32);
        let mut out = Vec::with_capacity(columns as usize * rows as usize * 4);
        for row in 0..rows {
            for column in 0..columns {
                let pixel = self.sample(column as f32 + 0.5, row as f32 + 0.5, tile);
                let alpha = pixel[3];
                let byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
                let straight = |value: f32| if alpha > 0.0 { byte(value / alpha) } else { 0 };
                out.extend([
                    straight(pixel[2]),
                    straight(pixel[1]),
                    straight(pixel[0]),
                    byte(alpha),
                ]);
            }
        }
        image::RgbaImage::from_raw(columns, rows, out).map(crate::render_image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::{self, Raster};
    use gpui::{Bounds, point, px, size};
    use serde_json::json;

    /// A picture 24 pixels wide whose red says the column, ten for each.
    fn part(nearest: bool) -> Part<'static> {
        let texel = |column: u32| [0, 0, (column * 10) as u8, 255];
        Part {
            picture: Sampler::Image {
                width: 24,
                height: 1,
                bytes: (0..24).flat_map(texel).collect(),
                repeats: false,
            },
            part: [0.5, 0.0, 1.0, 1.0],
            nearest,
        }
    }

    #[test]
    fn a_part_mixes_with_its_surroundings_and_its_edge_goes_on() {
        // `ImagePaint` on macOS 26.5: the middle of the picture begins between pixels 11 and
        // 12, and right of the picture its last pixel stays.
        let red = |part: Part<'_>, x: f32| part.sample(x, 0.5, (48.0, 1.0))[0] * 255.0;
        assert!((red(part(false), 0.0) - 115.0).abs() < 0.01);
        assert!((red(part(false), 2.0) - 125.0).abs() < 0.01);
        assert!((red(part(true), 1.9) - 120.0).abs() < 0.01);
        assert!((red(part(false), 40.0) - 230.0).abs() < 0.01);
        assert_eq!(
            of_size(&json!({"part": [0, 0, 0.5, 2]}), (8.0, 8.0)),
            (4.0, 16.0)
        );
    }

    #[test]
    fn a_repeated_part_shows_the_pixels_swiftui_shows() {
        // Red says the column of the picture and green its row.
        let dir = std::env::temp_dir().join(format!("dui-image-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("ramp.png");
        let ramp = |x: u32, y: u32| image::Rgba([x as u8 * 10, y as u8 * 10, 0, 255]);
        image::RgbaImage::from_fn(24, 16, ramp)
            .save(&path)
            .expect("picture");
        let area = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(48.0), px(24.0)),
        };
        let mut raster = Raster::new(area, 1.0).expect("raster");
        // `ImagePaint` of a half of the picture from an eighth.
        let layer = json!({
            "paint": {"kind": "image", "part": [0.125, 0.125, 0.5, 0.5],
                "reference": {"kind": "project", "path": path}},
            "position": {
                "x": {"alignment": 0, "offset": {"value": 2.875, "unit": "dp"}},
                "y": {"alignment": 0, "offset": {"value": 1.875, "unit": "dp"}}}
        });
        raster::layer(
            &mut raster,
            &layer,
            area,
            &Default::default(),
            &Default::default(),
            ("borderBox", "borderBox"),
            Default::default(),
            |pixel, ink| *pixel = ink,
        )
        .expect("layer");
        std::fs::remove_dir_all(&dir).expect("removed");
        let shown = |at: usize, channel: usize| raster.pixels[at][channel] * 25.5 + 0.5;
        // Measured with `ImageRenderer` on macOS 26.5, as places in the picture.
        for (x, place) in [12.6, 13.6, 14.6, 3.6, 4.6, 5.6].into_iter().enumerate() {
            assert!((shown(x, 0) - place).abs() < 0.06, "{x}: {}", shown(x, 0));
        }
        for (y, place) in [8.6, 9.6, 2.6, 3.6, 4.6].into_iter().enumerate() {
            assert!(
                (shown(y * 48, 1) - place).abs() < 0.06,
                "{y}: {}",
                shown(y * 48, 1)
            );
        }
    }
}

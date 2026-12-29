//! Probe in points relative to the panel, before removing its status bar.
//! Measurements use RGB even when the screenshot contains alpha.
use super::*;
use std::{
    collections::BTreeMap,
    io::{BufReader, BufWriter},
};
type Rgb = [u8; 3];
fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn spread(a: Rgb, b: Rgb) -> u8 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(y))
        .max()
        .unwrap_or_default()
}
pub(super) fn round(value: f64) -> f64 {
    let low = value.floor();
    if value - low < 0.5 { low } else { value.ceil() }
}
fn near(value: f64) -> f64 {
    round(value * 10000.) / 10000.
}
fn middle(samples: impl Iterator<Item = f64>) -> f64 {
    let (weight, total) = samples
        .enumerate()
        .fold((0., 0.), |(weight, total), (i, v)| {
            (weight + v * (i as f64 + 0.5), total + v)
        });
    weight / total
}
#[derive(Debug, PartialEq)]
pub(super) struct Mark {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    area: f64,
    left_y: f64,
    right_y: f64,
    top_x: f64,
    bottom_x: f64,
    color: String,
}
pub(super) struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<Rgb>,
}
impl Picture {
    pub(super) fn read(path: &Path) -> Result<Self> {
        let decoder = png::Decoder::new(BufReader::new(fs::File::open(path)?));
        let mut reader = decoder.read_info()?;
        let info = reader.info();
        if info.bit_depth != png::BitDepth::Eight
            || info.interlaced
            || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
        {
            return Err(format!(
                "{}: unsupported PNG encoding bitDepth={} colorType={} interlace={}",
                path.display(),
                info.bit_depth as u8,
                info.color_type as u8,
                u8::from(info.interlaced)
            )
            .into());
        }
        let mut bytes = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
        let frame = reader.next_frame(&mut bytes)?;
        let pixels = bytes[..frame.buffer_size()]
            .chunks_exact(frame.color_type.samples())
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            pixels,
        })
    }
    pub(super) fn write(&self, path: &Path) -> Result {
        let file = BufWriter::new(fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width.try_into()?, self.height.try_into()?);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        let rgba = self
            .pixels
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect::<Vec<_>>();
        writer.write_image_data(&rgba)?;
        writer.finish()?;
        Ok(())
    }
    fn pixel(&self, x: isize, y: isize) -> Result<Rgb> {
        let index = usize::try_from(y * self.width as isize + x)?;
        self.pixels
            .get(index)
            .copied()
            .ok_or_else(|| format!("pixel outside picture at {x} {y}").into())
    }
    pub(super) fn color(&self, scale: f64, [ox, oy]: [f64; 2], [x, y]: [f64; 2]) -> Result<String> {
        Ok(hex(self.pixel(
            ((ox + x) * scale).floor() as isize,
            ((oy + y) * scale).floor() as isize,
        )?))
    }
    pub(super) fn cut(&self, scale: f64, rect: [f64; 4], status_bar: f64) -> Result<Self> {
        let [left, top, w, h] = rect.map(|v| round(v * scale) as isize);
        let width = usize::try_from(w)?;
        let height = usize::try_from(h)?;
        let mut pixels = Vec::with_capacity(width * height);
        let rows = (scale * status_bar) as isize;
        for row in 0..h {
            let y = top + row.max(rows - 1);
            for x in left..left + w {
                pixels.push(self.pixel(x, y).unwrap_or([0; 3]));
            }
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
    pub(super) fn remove_grip(&mut self, scale: f64, rect: [f64; 4]) {
        let [x, y, w, h] = rect.map(|v| (v * scale) as usize);
        for row in y..(y + h).min(self.height) {
            if x > 0 && x < self.width {
                let start = row * self.width + x;
                let page = self.pixels[start - 1];
                self.pixels[start..start + w.min(self.width - x)].fill(page);
            }
        }
    }
    pub(super) fn mark(
        &self,
        scale: f64,
        [ox, oy]: [f64; 2],
        [x, y, width, height]: [f64; 4],
    ) -> Result<Mark> {
        let [left, top, w, h] = [ox + x, oy + y, width, height].map(|v| round(v * scale) as isize);
        let mut colors = Vec::new();
        let mut counts = BTreeMap::new();
        for row in top..top + h {
            for column in left..left + w {
                let pixel = self.pixel(column, row)?;
                *counts.entry(pixel).or_insert(0usize) += 1;
                colors.push(pixel);
            }
        }
        // In a tie, keep the first pixel encountered in reading order.
        let ground = colors
            .iter()
            .copied()
            .reduce(|a, b| if counts[&b] > counts[&a] { b } else { a })
            .ok_or("Reduce of empty array with no initial value")?;
        let distance = |color| spread(color, ground);
        let ink = colors
            .iter()
            .copied()
            .fold(ground, |a, b| if distance(b) > distance(a) { b } else { a });
        let full = distance(ink);
        if full < 6 {
            return Err(format!("nothing is drawn at {x} {y} {width} {height}").into());
        }
        let cover = colors
            .into_iter()
            .map(|c| {
                let share = f64::from(distance(c)) / f64::from(full);
                if share < 0.04 { 0. } else { share }
            })
            .collect::<Vec<_>>();
        let w = w as usize;
        let mut bounds = [w, 0, h as usize, 0];
        for (index, &v) in cover.iter().enumerate() {
            if v > 0.12 {
                let (col, row) = (index % w, index / w);
                bounds = [
                    bounds[0].min(col),
                    bounds[1].max(col),
                    bounds[2].min(row),
                    bounds[3].max(row),
                ];
            }
        }
        let [x0, x1, y0, y1] = bounds;
        let at_x = left as f64 / scale - ox;
        let at_y = top as f64 / scale - oy;
        let column = |i| middle(cover.iter().copied().skip(i).step_by(w));
        let row = |i: usize| middle(cover[i * w..i * w + w].iter().copied());
        Ok(Mark {
            x: near(at_x + x0 as f64 / scale),
            y: near(at_y + y0 as f64 / scale),
            width: near((x1 - x0 + 1) as f64 / scale),
            height: near((y1 - y0 + 1) as f64 / scale),
            area: near(cover.iter().sum::<f64>() / (scale * scale)),
            left_y: near(at_y + column(x0) / scale),
            right_y: near(at_y + column(x1) / scale),
            top_x: near(at_x + row(y0) / scale),
            bottom_x: near(at_x + row(y1) / scale),
            color: hex(ink),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measures_partial_edges_and_preserves_the_first_ink_at_a_tie() -> Result {
        let mut pixels = vec![[255; 3]; 36];
        pixels[7] = [0, 0, 255];
        pixels[8] = [255, 0, 0];
        pixels[13] = [127; 3];
        pixels[14] = [250; 3];
        let p = Picture {
            width: 6,
            height: 6,
            pixels,
        };
        let mark = p.mark(2., [0., 0.], [0., 0., 3., 3.])?;
        assert_eq!(
            mark,
            Mark {
                x: 0.5,
                y: 0.5,
                width: 1.,
                height: 1.,
                area: 0.6255,
                left_y: 0.9171,
                right_y: 0.75,
                top_x: 1.,
                bottom_x: 0.75,
                color: "#0000ff".into()
            }
        );
        assert_eq!(p.color(2., [0., 0.], [0.99, 0.51])?, "#0000ff");
        assert_eq!(
            p.mark(2., [0., 0.], [1.5, 1.5, 1., 1.])
                .expect_err("blank")
                .to_string(),
            "nothing is drawn at 1.5 1.5 1 1"
        );
        Ok(())
    }
    #[test]
    fn the_cut_repeats_the_last_status_row_and_extends_the_page_over_the_grip() -> Result {
        let mut p = Picture {
            width: 4,
            height: 4,
            pixels: (0..16).map(|v| [v; 3]).collect(),
        };
        p.remove_grip(2., [1., 1., 1., 1.]);
        let cut = p.cut(2., [0.5, 0., 1.5, 2.], 1.)?;
        assert_eq!(
            cut.pixels,
            [5, 6, 7, 5, 6, 7, 9, 9, 9, 13, 13, 13].map(|v| [v; 3])
        );
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("cut.png");
        cut.write(&path)?;
        let read = Picture::read(&path)?;
        assert_eq!((read.width, read.height, read.pixels), (3, 4, cut.pixels));
        Ok(())
    }
}
impl From<Mark> for record::Value {
    fn from(mark: Mark) -> Self {
        use super::record::{Value, record};
        record![
            ("x", mark.x),
            ("y", mark.y),
            ("width", mark.width),
            ("height", mark.height),
            ("area", mark.area),
            ("leftY", mark.left_y),
            ("rightY", mark.right_y),
            ("topX", mark.top_x),
            ("bottomX", mark.bottom_x),
            ("color", mark.color)
        ]
    }
}

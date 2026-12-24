//! Pictures and where two of them differ.

use std::{fs::File, io::BufReader};

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}

impl Picture {
    pub fn read(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|error| format!("{path}: {error}"))?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let size = reader
            .output_buffer_size()
            .ok_or("the picture is too large")?;
        let mut bytes = vec![0; size];
        let frame = reader
            .next_frame(&mut bytes)
            .map_err(|error| error.to_string())?;
        let samples = frame.color_type.samples();
        if samples < 3 {
            return Err(format!("{path}: a gray picture"));
        }
        let pixels = bytes[..frame.buffer_size()]
            .chunks_exact(samples)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            pixels,
        })
    }

    /// Whether the color at a place is more than `limit` outside of what is around the same
    /// place in `other`, so that antialiasing does not count.
    fn outside(&self, other: &Self, x: usize, y: usize, limit: u8) -> bool {
        let own = self.pixels[y * self.width + x];
        if own == other.pixels[y * self.width + x] {
            return false;
        }
        let (mut low, mut high) = ([255_u8; 3], [0_u8; 3]);
        for row in y.saturating_sub(1)..=(y + 1).min(self.height - 1) {
            for column in x.saturating_sub(1)..=(x + 1).min(self.width - 1) {
                let near = other.pixels[row * self.width + column];
                for c in 0..3 {
                    low[c] = low[c].min(near[c]);
                    high[c] = high[c].max(near[c]);
                }
            }
        }
        (0..3).any(|c| {
            own[c] < low[c].saturating_sub(limit) || own[c] > high[c].saturating_add(limit)
        })
    }

    /// The places that differ, by the rule of the other picture comparisons of this repository.
    pub fn differing(&self, other: &Self, limit: u8) -> Result<Vec<(usize, usize)>, String> {
        if (self.width, self.height) != (other.width, other.height) {
            return Err("the pictures have different sizes".to_owned());
        }
        let places = (0..self.height).flat_map(|y| (0..self.width).map(move |x| (x, y)));
        Ok(places
            .filter(|&(x, y)| self.outside(other, x, y, limit) || other.outside(self, x, y, limit))
            .collect())
    }
}

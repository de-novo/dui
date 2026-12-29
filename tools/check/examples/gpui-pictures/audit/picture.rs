use super::{Path, Result, require};
use crate::image::{self, Image};
impl Image {
    pub(super) fn read(path: impl AsRef<Path>) -> Result<Self> {
        image::read(path.as_ref())
    }

    pub(super) fn dimensions(&self, width: usize, height: usize) -> Result<()> {
        require(
            (self.width, self.height) == (width, height),
            format!(
                "expected {width}x{height}, got {}x{}",
                self.width, self.height
            ),
        )
    }

    fn pixel(&self, i: usize) -> &[u8] {
        &self.pixels[i * self.channels..][..self.channels]
    }

    pub(super) fn alpha(&self, i: usize) -> u8 {
        self.pixel(i).get(3).copied().unwrap_or(255)
    }

    pub(super) fn changes(&self, other: &Self) -> Result<Vec<u8>> {
        image::exact_marks(self, other, 2)
    }

    pub(super) fn rgb_changes(&self, other: &Self) -> Result<usize> {
        Ok(count(&self.changes(other)?))
    }

    pub(super) fn alpha_changes(&self, other: &Self) -> usize {
        (0..self.width * self.height)
            .filter(|&i| self.alpha(i) != other.alpha(i))
            .count()
    }

    pub(super) fn quadrants(&self, other: &Self) -> Result<[usize; 4]> {
        let mut counts = [0; 4];
        for (i, mark) in image::marks(self, other, 24)?.into_iter().enumerate() {
            if mark != 0 {
                let right = 2 * (i % self.width) >= self.width;
                let bottom = 2 * (i / self.width) >= self.height;
                counts[usize::from(right) + 2 * usize::from(bottom)] += 1;
            }
        }
        Ok(counts)
    }
}

pub(super) fn count(mask: &[u8]) -> usize {
    mask.iter().map(|&v| usize::from(v)).sum()
}

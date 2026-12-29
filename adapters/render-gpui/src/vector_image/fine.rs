//! Small drawings on a finer canvas.
//!
//! tiny-skia tells sixteen parts of a pixel apart and puts an edge up to an eighth of a pixel
//! beside its place, which shows in an icon. So a small drawing of shapes is drawn several
//! times larger and averaged. What is left to Chrome are the few straight pieces that it
//! makes of a round line.

use super::{SMALL, work};
use resvg::tiny_skia::{Pixmap, Transform};

/// How many times larger a small drawing is drawn on each side.
const STEPS: u32 = 4;

/// How many pixels of the canvas make one of the image, across and down.
pub(super) fn steps(root: &usvg::Group, transform: Transform, pixels: f32) -> u32 {
    let more = (STEPS * STEPS) as f32;
    let small = (work(root, transform, pixels) + pixels) * more <= SMALL;
    if small && smooth(root) { STEPS } else { 1 }
}

/// Whether a group has nothing but shapes with smooth edges. Text and pictures stand on whole
/// pixels, and `crispEdges` fills them.
fn smooth(group: &usvg::Group) -> bool {
    group.filters().is_empty()
        && group.clip_path().is_none_or(|clip| smooth(clip.root()))
        && group.mask().is_none_or(|mask| smooth(mask.root()))
        && group.children().iter().all(|node| match node {
            usvg::Node::Group(inner) => smooth(inner),
            usvg::Node::Path(path) => path.rendering_mode().use_shape_antialiasing(),
            usvg::Node::Image(_) | usvg::Node::Text(_) => false,
        })
}

/// The canvas with each `steps` by `steps` of its pixels made one.
pub(super) fn averaged(canvas: Pixmap, steps: u32) -> Option<Pixmap> {
    if steps == 1 {
        return Some(canvas);
    }
    let mut out = Pixmap::new(canvas.width() / steps, canvas.height() / steps)?;
    let side = steps as usize;
    let (from, to) = (canvas.width() as usize, out.width() as usize);
    let all = canvas.data().as_chunks::<4>().0;
    let count = steps * steps;
    for (index, pixel) in out.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (left, top) = (index % to * side, index / to * side);
        let mut sum = [0; 4];
        for row in top..top + side {
            for part in &all[row * from + left..][..side] {
                for (sum, value) in sum.iter_mut().zip(part) {
                    *sum += u32::from(*value);
                }
            }
        }
        *pixel = sum.map(|sum| ((sum + count / 2) / count) as u8);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use crate::vector_image::Vector;

    /// The ink of an icon of 16 pixels in Chrome 161.
    const CHROME: [[u8; 16]; 16] = [
        [0, 0, 0, 0, 0, 0, 47, 103, 114, 74, 6, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 65, 212, 255, 255, 255, 255, 223, 80, 0, 0, 0, 0],
        [
            0, 0, 17, 159, 255, 175, 82, 31, 17, 67, 149, 198, 1, 40, 219, 53,
        ],
        [0, 0, 188, 236, 89, 0, 0, 0, 0, 0, 0, 0, 44, 234, 206, 13],
        [0, 60, 255, 55, 0, 0, 0, 0, 0, 0, 0, 48, 238, 202, 14, 0],
        [0, 203, 168, 0, 0, 0, 0, 0, 0, 0, 53, 241, 202, 12, 0, 0],
        [
            40, 255, 49, 0, 0, 34, 38, 0, 0, 55, 242, 195, 11, 19, 233, 31,
        ],
        [
            84, 255, 4, 0, 0, 140, 246, 66, 60, 243, 189, 10, 0, 6, 255, 78,
        ],
        [
            71, 255, 13, 0, 0, 6, 178, 251, 251, 183, 8, 0, 0, 19, 255, 73,
        ],
        [29, 255, 56, 0, 0, 0, 6, 178, 177, 5, 0, 0, 0, 67, 255, 27],
        [0, 211, 160, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 161, 240, 0],
        [0, 82, 254, 57, 0, 0, 0, 0, 0, 0, 0, 0, 43, 254, 121, 0],
        [0, 1, 165, 246, 76, 0, 0, 0, 0, 0, 0, 56, 226, 188, 1, 0],
        [
            0, 0, 0, 141, 255, 168, 95, 20, 21, 75, 139, 253, 159, 6, 0, 0,
        ],
        [
            0, 0, 0, 0, 46, 130, 216, 255, 255, 253, 218, 110, 0, 0, 0, 0,
        ],
        [0, 0, 0, 0, 0, 0, 0, 46, 47, 6, 0, 0, 0, 0, 0, 0],
    ];

    fn alpha(inside: &str) -> Vec<u8> {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16' \
             viewBox='0 0 24 24' fill='none' stroke='#000' stroke-width='2' \
             stroke-linecap='round' stroke-linejoin='round'>{inside}</svg>"
        );
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let pixels = vector.pixels(16, 16).expect("pixels");
        pixels.as_chunks::<4>().0.iter().map(|p| p[3]).collect()
    }

    #[test]
    fn an_icon_has_the_edges_that_chrome_gives_it() {
        let drawn = alpha("<path d='M21.801 10A10 10 0 1 1 17 3.335'/><path d='m9 11 3 3L22 4'/>");
        let apart = CHROME.as_flattened().iter().zip(&drawn);
        let sum: u32 = apart
            .map(|(chrome, dui)| u32::from(chrome.abs_diff(*dui)))
            .sum();
        // Drawn at its own size it is 10 apart in the mean.
        assert!(sum <= 7 * 256, "{sum}");
    }

    #[test]
    fn crisp_edges_stay_on_whole_pixels() {
        let line = |more: &str| alpha(&format!("<path d='M0 4.6H24' {more}/>"));
        let partly = |alpha: &[u8]| alpha.iter().any(|alpha| (1..255).contains(alpha));
        assert!(partly(&line("")));
        assert!(!partly(&line("shape-rendering='crispEdges'")));
    }
}

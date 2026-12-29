//! SVG files used as images: in `img`, backgrounds, masks and borders.
//!
//! An SVG image is drawn at the size it is shown at, so it stays sharp. When that size has
//! other proportions than the file, a file with a `viewBox` keeps its drawing's proportions
//! as `preserveAspectRatio` says, and one without is stretched (SVG 2 §8.2, CSS Images 3
//! §4.3).
use resvg::tiny_skia::{Pixmap, Transform};
use std::sync::Arc;
use usvg::roxmltree;

use crate::svg_baselines::Baselines;

mod fine;

/// An SVG image and what the file says about its size.
pub(crate) struct Vector {
    tree: usvg::Tree,
    /// The text of the drawing, which stands on whole pixels of the size it is drawn at.
    baselines: Option<Baselines>,
    view: Option<View>,
    natural: Natural,
}

/// The natural size of an image. An image without a size of its own has at most proportions,
/// and a size of zero when it has not even those (CSS Images 3 §4.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Natural {
    pub(crate) size: (f32, f32),
    pub(crate) sized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    area: [f32; 4],
    /// Where the drawing lies in the spare room on each axis, from 0 to 1.
    align: Option<(f32, f32)>,
    /// `slice`: the drawing covers the image instead of fitting into it.
    slice: bool,
}

impl Natural {
    /// The size to draw at in an area when the style asks for no other (CSS Images 3 §4.4).
    pub(crate) fn default_size(self, area: (f32, f32)) -> (f32, f32) {
        let (width, height) = self.size;
        if self.sized {
            return self.size;
        }
        if width <= 0.0 || height <= 0.0 {
            return area;
        }
        let scale = (area.0 / width).min(area.1 / height);
        (width * scale, height * scale)
    }
}

impl View {
    fn read(root: roxmltree::Node) -> Option<Self> {
        let numbers: Vec<f32> = root
            .attribute("viewBox")?
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().ok())
            .collect::<Option<_>>()?;
        let area: [f32; 4] = numbers.try_into().ok()?;
        if area[2] <= 0.0 || area[3] <= 0.0 {
            return None;
        }
        let mut words = root
            .attribute("preserveAspectRatio")
            .unwrap_or_default()
            .split_ascii_whitespace();
        let part = |word: &str| match word {
            "Min" => Some(0.0),
            "Mid" => Some(0.5),
            "Max" => Some(1.0),
            _ => None,
        };
        let align = match words.next() {
            Some("none") => None,
            Some(word) => word
                .strip_prefix('x')
                .and_then(|word| word.split_once('Y'))
                .and_then(|(x, y)| part(x).zip(part(y)))
                .or(Some((0.5, 0.5))),
            None => Some((0.5, 0.5)),
        };
        Some(Self {
            area,
            align,
            slice: words.next() == Some("slice"),
        })
    }

    /// Scale and offset on each axis from the view box to an image of `size`.
    fn place(&self, size: (f32, f32)) -> [f32; 4] {
        let [x, y, width, height] = self.area;
        let (mut sx, mut sy) = (size.0 / width, size.1 / height);
        let mut offset = (0.0, 0.0);
        if let Some((ax, ay)) = self.align {
            let scale = if self.slice { sx.max(sy) } else { sx.min(sy) };
            (sx, sy) = (scale, scale);
            offset = (
                (size.0 - width * scale) * ax,
                (size.1 - height * scale) * ay,
            );
        }
        [sx, sy, offset.0 - x * sx, offset.1 - y * sy]
    }
}

impl Vector {
    /// Reads a drawing whose text already stands where it is drawn.
    pub(crate) fn placed(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            baselines: None,
            ..Self::read(bytes)?
        })
    }

    /// Reads an SVG file, or `None` when the bytes are something else.
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        if !text.contains("<svg") {
            return None;
        }
        let tree = usvg::Tree::from_str(text, &crate::svg_options(text)).ok()?;
        let document = roxmltree::Document::parse_with_options(
            text,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..roxmltree::ParsingOptions::default()
            },
        )
        .ok()?;
        let root = document.root_element();
        // A percentage is no natural length (SVG 2 §8.7).
        let length = |name: &str, length: f32| {
            root.attribute(name)
                .is_some_and(|value| !value.trim().ends_with('%') && value.trim() != "auto")
                .then_some(length)
        };
        let view = View::read(root);
        let ratio = view.map(|view| view.area[2] / view.area[3]);
        let natural = match (
            length("width", tree.size().width()),
            length("height", tree.size().height()),
            ratio,
        ) {
            (Some(width), Some(height), _) => ((width, height), true),
            (Some(width), None, Some(ratio)) => ((width, width / ratio), true),
            (None, Some(height), Some(ratio)) => ((height * ratio, height), true),
            (None, None, Some(ratio)) => ((ratio, 1.0), false),
            (Some(_), None, None) | (None, Some(_) | None, None) => ((0.0, 0.0), false),
        };
        Some(Self {
            baselines: Baselines::read(text, &tree),
            tree,
            view,
            natural: Natural {
                size: natural.0,
                sized: natural.1,
            },
        })
    }

    pub(crate) fn natural(&self) -> Natural {
        self.natural
    }

    /// The part `[left, top, columns, rows]` of an inline drawing on `whole` pixels, `unit` of
    /// which are one CSS px. It is a part of the page, so without a `viewBox` it keeps its size
    /// in a larger box.
    pub(crate) fn begin(
        &self,
        whole: (u32, u32),
        [left, top, columns, rows]: [u32; 4],
        unit: f32,
    ) -> Option<Sheet> {
        let transform = match self.view {
            Some(_) => self.fitted((whole.0 as f32, whole.1 as f32)),
            None => Transform::from_scale(unit, unit),
        };
        let transform = transform.post_translate(-(left as f32), -(top as f32));
        self.sheet((columns, rows), transform)
    }

    /// The pixels of an inline drawing of `size` CSS pixels that `onto` puts on a canvas of
    /// `columns` by `rows`: a turned or enlarged drawing is drawn there and not resampled.
    pub(crate) fn through(
        &self,
        size: (f32, f32),
        onto: Transform,
        (columns, rows): (u32, u32),
    ) -> Option<Vec<u8>> {
        let own = match self.view {
            Some(_) => self.fitted(size),
            None => Transform::identity(),
        };
        self.draw(columns, rows, own.post_concat(onto))
    }

    /// Whether an inline drawing of `size` CSS pixels, each `scale` pixels long, is drawn in the
    /// time of a frame.
    pub(crate) fn is_quick(&self, size: (f32, f32), scale: f32) -> bool {
        let pixels = size.0 * size.1 * scale * scale;
        let transform = self.fitted((size.0 * scale, size.1 * scale));
        pixels <= SMALL && work(self.tree.root(), transform, pixels) <= SMALL
    }

    fn sheet(&self, (columns, rows): (u32, u32), transform: Transform) -> Option<Sheet> {
        let moved = (self.baselines.as_ref()).and_then(|text| text.tree(transform));
        let root = moved.as_ref().unwrap_or(&self.tree).root();
        let fine = fine::steps(root, transform, columns as f32 * rows as f32);
        Some(Sheet {
            pixmap: Pixmap::new(columns.max(LEAST_SIDE) * fine, rows.max(LEAST_SIDE) * fine)?,
            size: (columns, rows),
            fine,
            transform: transform.post_scale(fine as f32, fine as f32),
            moved,
            drawn: 0,
        })
    }

    /// The pixels of a part of a drawing, drawn by the library in one go.
    #[cfg(test)]
    pub(crate) fn at_once(&self, whole: (u32, u32), tile: [u32; 4], unit: f32) -> Vec<u8> {
        let mut sheet = self.begin(whole, tile, unit).expect("a canvas");
        let tree = sheet.moved.as_ref().unwrap_or(&self.tree);
        resvg::render(tree, sheet.transform, &mut sheet.pixmap.as_mut());
        sheet.pixels().expect("pixels")
    }

    /// Draws on until all is drawn, or until `late` between two elements. Returns whether all
    /// is drawn.
    pub(crate) fn go_on(&self, sheet: &mut Sheet, late: impl Fn() -> bool) -> bool {
        let tree = sheet.moved.as_ref().unwrap_or(&self.tree);
        let canvas = &mut sheet.pixmap.as_mut();
        let mut parts = Vec::new();
        elements(tree.root(), sheet.transform, &mut parts);
        let pixels = sheet.size.0 as f32 * sheet.size.1 as f32 * (sheet.fine * sheet.fine) as f32;
        if work(tree.root(), sheet.transform, pixels) <= SMALL {
            resvg::render(tree, sheet.transform, canvas);
            return true;
        }
        for (element, transform) in parts.iter().skip(sheet.drawn) {
            resvg::render_node(element, *transform, canvas);
            sheet.drawn += 1;
            if sheet.drawn < parts.len() && late() {
                return false;
            }
        }
        true
    }

    /// The image at `columns` by `rows` pixels as an atlas sprite.
    pub(crate) fn sprite(&self, columns: u32, rows: u32) -> Option<Arc<gpui::RenderImage>> {
        sprite(columns, rows, self.pixels(columns, rows)?)
    }

    /// The image at `columns` by `rows` pixels, as straight-alpha BGRA bytes.
    pub(crate) fn pixels(&self, columns: u32, rows: u32) -> Option<Vec<u8>> {
        self.draw(columns, rows, self.fitted((columns as f32, rows as f32)))
    }

    /// Puts the image on `shown` pixels, across and down.
    fn fitted(&self, shown: (f32, f32)) -> Transform {
        let own = (self.tree.size().width(), self.tree.size().height());
        match self.view {
            // The tree already maps the view box to the file's own size.
            Some(view) => {
                let (from, to) = (view.place(own), view.place(shown));
                let (sx, sy) = (to[0] / from[0], to[1] / from[1]);
                Transform::from_row(sx, 0.0, 0.0, sy, to[2] - from[2] * sx, to[3] - from[3] * sy)
            }
            None => Transform::from_scale(shown.0 / own.0, shown.1 / own.1),
        }
    }

    fn draw(&self, columns: u32, rows: u32, transform: Transform) -> Option<Vec<u8>> {
        let mut sheet = self.sheet((columns, rows), transform)?;
        self.go_on(&mut sheet, || false);
        sheet.pixels()
    }
}

/// A canvas that a vector image is drawn on, one element after the other.
pub(crate) struct Sheet {
    pixmap: Pixmap,
    size: (u32, u32),
    /// How many pixels of the canvas make one of the image, across and down.
    fine: u32,
    transform: Transform,
    /// The drawing with its text moved, when it has some.
    moved: Option<usvg::Tree>,
    /// How many elements are drawn.
    drawn: usize,
}

impl Sheet {
    /// The pixels as straight-alpha BGRA bytes.
    fn pixels(self) -> Option<Vec<u8>> {
        let (columns, rows) = self.size;
        let mut data = cut(fine::averaged(self.pixmap, self.fine)?, columns, rows);
        for pixel in data.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in pixel.iter_mut().take(3) {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
            pixel.swap(0, 2);
        }
        Some(data)
    }

    /// The pixels as an atlas sprite.
    pub(crate) fn sprite(self) -> Option<Arc<gpui::RenderImage>> {
        let (columns, rows) = self.size;
        sprite(columns, rows, self.pixels()?)
    }
}

/// The elements of a group in the order they are drawn, each with the transform to give
/// [`resvg::render_node`] so that it stands where it does in the whole image, but for the last
/// bits of the numbers: less than a thousandth of a pixel.
fn elements<'a>(
    group: &'a usvg::Group,
    transform: Transform,
    out: &mut Vec<(&'a usvg::Node, Transform)>,
) {
    for node in group.children() {
        if let usvg::Node::Group(inner) = node
            && !inner.should_isolate()
        {
            elements(inner, transform.pre_concat(inner.transform()), out);
            continue;
        }
        // A line without a stroke has no box and shows nothing.
        if let Some(corner) = node.abs_layer_bounding_box() {
            out.push((node, transform.pre_translate(corner.x(), corner.y())));
        }
    }
}

/// About how many pixels are written to draw a group on a canvas of `pixels`: those in the
/// box of each element, and again for each layer, mask, clip and filter over them.
fn work(group: &usvg::Group, transform: Transform, pixels: f32) -> f32 {
    let scale = transform.sx * transform.sy - transform.kx * transform.ky;
    let mut sum = 0.0;
    for node in group.children() {
        let area = node.abs_layer_bounding_box().map_or(0.0, |area| {
            (area.width() * area.height() * scale.abs()).max(1.0)
        });
        let usvg::Node::Group(inner) = node else {
            sum += area.min(pixels);
            continue;
        };
        sum += work(inner, transform, pixels);
        if inner.should_isolate() {
            let filters: usize = (inner.filters().iter())
                .map(|filter| filter.primitives().len())
                .sum();
            let mask = inner.mask();
            let layers = 1 + filters + usize::from(mask.is_some());
            let layers = layers + usize::from(inner.clip_path().is_some());
            sum += area.min(LAYER * pixels) * layers as f32;
            sum += mask.map_or(0.0, |mask| work(mask.root(), transform, pixels));
        }
    }
    sum
}

/// The largest layer that resvg makes, in canvases: five on each side.
const LAYER: f32 = 25.0;

/// The [`work`] up to which a drawing is drawn at once: some milliseconds.
const SMALL: f32 = 1_048_576.0;

/// The least side of the canvas a drawing is rasterized on: tiny-skia 0.12 leaves out every
/// stroke thinner than a pixel on a canvas of one or two pixels.
const LEAST_SIDE: u32 = 3;

/// The first `columns` by `rows` pixels of `pixmap`.
fn cut(pixmap: Pixmap, columns: u32, rows: u32) -> Vec<u8> {
    let stride = pixmap.width() as usize * 4;
    let shown = columns as usize * 4;
    let mut data = pixmap.take();
    if shown < stride {
        data = data
            .chunks_exact(stride)
            .flat_map(|row| &row[..shown])
            .copied()
            .collect();
    }
    data.truncate(shown * rows as usize);
    data
}

/// An atlas sprite of straight-alpha BGRA bytes.
fn sprite(columns: u32, rows: u32, pixels: Vec<u8>) -> Option<Arc<gpui::RenderImage>> {
    Some(crate::render_image(image::RgbaImage::from_raw(
        columns, rows, pixels,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(attributes: &str) -> Vector {
        Vector::read(
            format!(
                "<svg xmlns='http://www.w3.org/2000/svg' {attributes}>\
                 <rect width='20' height='10' fill='#0000ff'/></svg>"
            )
            .as_bytes(),
        )
        .expect("svg")
    }

    /// The columns of the middle row that are blue, as `(first, last)`.
    fn blue(vector: &Vector, columns: u32, rows: u32) -> (usize, usize) {
        let data = vector.pixels(columns, rows).expect("pixels");
        let row = &data[(rows / 2 * columns * 4) as usize..][..columns as usize * 4];
        let filled: Vec<usize> = (0..columns as usize)
            .filter(|&x| row[x * 4 + 3] > 127)
            .collect();
        (filled[0], filled[filled.len() - 1])
    }

    #[test]
    fn a_view_box_keeps_the_proportions_of_a_stretched_image() {
        // Chrome, a 20 by 10 blue file in a 60 by 10 `img` with `object-fit: fill`.
        let view = "width='20' height='10' viewBox='0 0 20 10'";
        assert_eq!(blue(&read(view), 60, 10), (20, 39));
        let start = format!("{view} preserveAspectRatio='xMinYMid'");
        assert_eq!(blue(&read(&start), 60, 10), (0, 19));
        let slice = format!("{view} preserveAspectRatio='xMidYMid slice'");
        assert_eq!(blue(&read(&slice), 60, 10), (0, 59));
        let none = format!("{view} preserveAspectRatio='none'");
        assert_eq!(blue(&read(&none), 60, 10), (0, 59));
        assert_eq!(blue(&read("width='20' height='10'"), 60, 10), (0, 59));
    }

    #[test]
    fn a_file_draws_the_pictures_that_it_holds_itself() {
        let file = |href: &str| {
            let text = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'>\
                 <image x='5' width='10' height='10' href=\"{href}\"/></svg>"
            );
            let file = Vector::read(text.as_bytes()).expect("svg");
            file.pixels(20, 10).expect("pixels")
        };
        let square = "data:image/svg+xml;base64,\
            PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHdpZHRoPScxMCcgaGVpZ2h0PScxMCc+\
            PHJlY3Qgd2lkdGg9JzEwJyBoZWlnaHQ9JzEwJyBmaWxsPScjZmYwMDAwJy8+PC9zdmc+";
        let pixel = |data: &[u8], x: usize| data[(5 * 20 + x) * 4..][..4].to_vec();
        let drawn = file(square);
        assert_eq!(pixel(&drawn, 2)[3], 0);
        assert_eq!(pixel(&drawn, 10), [0, 0, 255, 255]);
        // A browser fetches nothing for a picture file.
        assert!(file("square.png").iter().all(|&part| part == 0));
    }

    #[test]
    fn a_file_without_a_size_has_only_proportions() {
        let natural = read("viewBox='0 0 20 10'").natural();
        assert!(!natural.sized);
        assert_eq!(natural.default_size((60.0, 10.0)), (20.0, 10.0));
        let size = |attributes: &str| read(attributes).natural().default_size((60.0, 10.0));
        assert_eq!(size("width='20' height='10'"), (20.0, 10.0));
        assert_eq!(size("width='30' viewBox='0 0 20 10'"), (30.0, 15.0));
        assert_eq!(
            size("width='100%' height='10' viewBox='0 0 40 10'"),
            (40.0, 10.0)
        );
        assert_eq!(size(""), (60.0, 10.0));
        assert!(Vector::read(b"\x89PNG").is_none());
    }

    #[test]
    fn a_turned_drawing_has_the_pixels_of_the_upright_one() {
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8' \
                   viewBox='0 0 24 24'><path fill='none' stroke='#000' stroke-width='3' \
                   d='M4 5h15v7'/></svg>";
        let vector = Vector::read(svg.as_bytes()).expect("svg");
        let side = 8;
        let drawn = |onto| {
            let pixels = vector.through((8.0, 8.0), onto, (8, 8)).expect("pixels");
            let alpha = pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[3]);
            alpha.collect::<Vec<_>>()
        };
        let upright = drawn(Transform::identity());
        assert_eq!(
            vector
                .pixels(8, 8)
                .expect("pixels")
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .collect::<Vec<_>>(),
            upright
        );
        // A quarter turn puts the point (x, y) at (8 - y, x).
        let turned = drawn(Transform::from_row(0.0, 1.0, -1.0, 0.0, 8.0, 0.0));
        for (index, alpha) in upright.iter().enumerate() {
            let (x, y) = (index % side, index / side);
            let found = turned[x * side + side - 1 - y];
            // The rasterizer counts across and down in different ways.
            assert!(alpha.abs_diff(found) <= 4, "{x} {y}: {alpha} {found}");
        }
        assert!(upright.iter().any(|&alpha| alpha > 200));
    }

    #[test]
    fn a_thin_stroke_shows_in_a_drawing_of_two_pixels() {
        let alpha = |columns: u32, rows: u32| -> Vec<u8> {
            let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='6' height='6'>\
                       <path fill='none' stroke='#000' stroke-width='0.9' \
                       d='M0.5 1.5L1.5 0.5'/></svg>";
            Vector::read(svg.as_bytes())
                .expect("svg")
                .draw(columns, rows, Transform::identity())
                .expect("pixels")
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .collect()
        };
        let whole = alpha(6, 6);
        assert!(whole[1] > 0 && whole[6] > 0, "{whole:?}");
        for (columns, rows) in [(6, 2), (2, 6), (2, 2), (6, 1)] {
            let expected: Vec<u8> = whole
                .as_chunks::<6>()
                .0
                .iter()
                .take(rows as usize)
                .flat_map(|row| &row[..columns as usize])
                .copied()
                .collect();
            assert_eq!(alpha(columns, rows), expected, "{columns}x{rows}");
        }
    }
}

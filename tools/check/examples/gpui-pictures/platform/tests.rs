//! Checks of the rules on small pictures and models.

mod ledgers;
mod pictures;
mod places;
mod shapes;
mod texts;

use super::{
    Result,
    json::{Json, obj},
    pixels::{Color, Frame},
};
use crate::image::Image;
use std::path::Path;

const WHITE: Color = [255; 3];
const BLACK: Color = [0; 3];
const BLUE: Color = [0, 0, 255];

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn frame(x: i32, y: i32, width: i32, height: i32) -> Frame {
    Frame::of(&obj! { "x" => x, "y" => y, "width" => width, "height" => height })
}

/// A rect of one color: its place, its size and its color.
type Block = ([usize; 2], [usize; 2], Color);

/// A picture of one ground with blocks on it, the later ones over the earlier.
fn picture([width, height]: [usize; 2], ground: Color, blocks: &[Block]) -> Image {
    let color_at = |at: usize| {
        let (column, row) = (at % width, at / width);
        let mut over = blocks.iter().rev();
        let block = over.find(|([x, y], [wide, high], _)| {
            (*x..x + wide).contains(&column) && (*y..y + high).contains(&row)
        });
        block.map_or(ground, |(_, _, color)| *color)
    };
    let pixels = (0..width * height).flat_map(color_at).map(|one| one as u8);
    Image {
        width,
        height,
        channels: 3,
        pixels: pixels.collect(),
    }
}

/// A JSON value written with single quotes.
fn json(text: &str) -> Result<Json> {
    super::json::parse(&text.replace('\'', "\""))
}

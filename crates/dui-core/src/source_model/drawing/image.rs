//! Pictures inside a drawing: what an image command draws and an image paint repeats.

use super::{Drawing, PictureExecution};
use serde::{Deserialize, Serialize};

/// The picture an image command draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DrawImageSource {
    /// Another drawing, such as a canvas drawn onto this one.
    Drawing {
        drawing: Box<Drawing>,
        /// The drawing was made once with this many pixels in a unit, and is drawn from those
        /// (UIKit `UIGraphicsImageRendererFormat.scale`). Absent for one that can be drawn at
        /// any size.
        #[serde(
            default,
            rename = "pixelsPerUnit",
            skip_serializing_if = "Option::is_none"
        )]
        pixels_per_unit: Option<f64>,
    },
    /// An image file of the archive, by its asset path.
    Asset {
        asset: String,
        /// How a program of the app made the file, when one did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        execution: Option<Box<PictureExecution>>,
    },
    /// A direct child of the element, by its id, painted as a picture of its layout box: a
    /// view the app draws into its drawing (SwiftUI `Canvas` symbols). It is painted only
    /// where a command draws it.
    Element { element: String },
}

/// A picture as paint. The tile, `sourceRect` of the picture, fills the rectangle `x`, `y`,
/// `width`, `height`, which `matrix` moves, in the space of the current transform; an
/// absent side has the picture's own length, as in an image command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawImagePaint {
    pub image: DrawImageSource,
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default = "super::one", skip_serializing_if = "super::is_one")]
    pub pixels_per_unit: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_rect: Option<[f64; 4]>,
    /// `a b c d e f`, as in SVG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matrix: Option<[f64; 6]>,
    pub tile_x: DrawTile,
    pub tile_y: DrawTile,
    #[serde(default, skip_serializing_if = "DrawInterpolation::is_low")]
    pub interpolation: DrawInterpolation,
}

/// How an image paint continues past its rectangle on one axis: with its edge pixels
/// (`pad`), again (`repeat`), again in turn mirrored (`reflect`) or not at all (`decal`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawTile {
    Pad,
    Repeat,
    Reflect,
    #[default]
    Decal,
}

impl DrawTile {
    pub fn is_decal(&self) -> bool {
        *self == Self::Decal
    }
}

/// How a picture is read between its pixels: the nearest one (`none`), mixed from the
/// nearest four (`low`), from smaller copies too when it shrinks (`medium`), or by a cubic
/// when it grows (`high`). `stepped` is how Core Graphics enlarges a picture: from the nearest
/// four, sharper than `low`, at places rounded to eighths of a pixel; a smaller picture is first
/// resampled to whole pixels by the kernel of Lanczos with two lobes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawInterpolation {
    None,
    #[default]
    Low,
    Medium,
    High,
    Stepped,
}

impl DrawInterpolation {
    pub fn is_low(&self) -> bool {
        *self == Self::Low
    }
}

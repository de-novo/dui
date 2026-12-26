//! Compositing of two premultiplied pixels. Layer styles and drawing commands
//! name these operations separately. Only the arithmetic is common.
//! <https://www.w3.org/TR/compositing-1/#porterduffcompositingoperators>
//! <https://api.flutter.dev/flutter/dart-ui/BlendMode.html>
use crate::raster::Pixel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator {
    Clear,
    Source,
    Destination,
    SourceOver,
    DestinationOver,
    SourceIn,
    DestinationIn,
    SourceOut,
    DestinationOut,
    SourceAtop,
    DestinationAtop,
    Xor,
    Plus,
    Modulate,
}

impl Operator {
    /// The layer vocabulary. Ordinary source-over already has a fast path.
    pub(crate) fn layer(mode: &str) -> Option<Self> {
        Some(match mode {
            "clear" => Self::Clear,
            "source" => Self::Source,
            "destination" => Self::Destination,
            "destination-over" => Self::DestinationOver,
            "source-in" => Self::SourceIn,
            "destination-in" => Self::DestinationIn,
            "source-out" => Self::SourceOut,
            "destination-out" => Self::DestinationOut,
            "source-atop" => Self::SourceAtop,
            "destination-atop" => Self::DestinationAtop,
            "xor" => Self::Xor,
            "plus" => Self::Plus,
            "modulate" => Self::Modulate,
            _ => return None,
        })
    }

    pub(crate) fn apply(self, destination: Pixel, source: Pixel) -> Pixel {
        let (s, d) = (source[3], destination[3]);
        let (from, onto) = match self {
            Self::Clear => return [0.0; 4],
            Self::Source => return source,
            Self::Destination => return destination,
            Self::SourceOver => (1.0, 1.0 - s),
            Self::DestinationOver => (1.0 - d, 1.0),
            Self::SourceIn => (d, 0.0),
            Self::DestinationIn => (0.0, s),
            Self::SourceOut => (1.0 - d, 0.0),
            Self::DestinationOut => (0.0, 1.0 - s),
            Self::SourceAtop => (d, 1.0 - s),
            Self::DestinationAtop => (1.0 - d, s),
            Self::Xor => (1.0 - d, 1.0 - s),
            Self::Plus => (1.0, 1.0),
            // Unlike multiply, this multiplies alpha as well as premultiplied RGB.
            Self::Modulate => return std::array::from_fn(|i| source[i] * destination[i]),
        };
        std::array::from_fn(|i| (source[i] * from + destination[i] * onto).min(1.0))
    }
}

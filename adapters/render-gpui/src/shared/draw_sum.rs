//! Porter-Duff operators that add two weighted terms (Compositing and Blending 1 §9.1):
//! `lighter` S + D, `xor` S·(1−αd) + D·(1−αs), `source-atop` S·αd + D·(1−αs) and
//! `destination-atop` D·αs + S·(1−αd), on premultiplied colors. A mask weighs one picture
//! only, so these are written as a filter on the layer: the layer so far is the filter's
//! source graphic, the new command an `feImage` of it, and `feComposite` adds them with the
//! operator's weights (Filter Effects 1 §15.12, where `atop` and `xor` are the Porter-Duff
//! operators and `arithmetic` with k2 = k3 = 1 is the clamped sum). The filter works in
//! sRGB, as Canvas 2D composites.
//!
//! Under a clip of coverage `c` the layer becomes D·(1−c) + op(D, S)·c. For `lighter`,
//! `xor` and `source-atop` that equals op(D, S·c), the operator applied to the clipped
//! source; for `destination-atop` it does not, so that one is reported under a clip.

use dui_core::source_model::DrawBlend;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sum {
    Lighter,
    Xor,
    SourceAtop,
    DestinationAtop,
}

impl Sum {
    /// The sum a blend asks for, when it is one.
    pub(super) fn of(blend: DrawBlend) -> Option<Self> {
        use DrawBlend as B;
        match blend {
            B::Lighter => Some(Self::Lighter),
            B::Xor => Some(Self::Xor),
            B::SourceAtop => Some(Self::SourceAtop),
            B::DestinationAtop => Some(Self::DestinationAtop),
            B::SourceOver
            | B::SourceIn
            | B::SourceOut
            | B::DestinationOver
            | B::DestinationIn
            | B::DestinationOut
            | B::Copy
            | B::Clear
            | B::Multiply
            | B::Screen
            | B::Overlay
            | B::Darken
            | B::Lighten
            | B::ColorDodge
            | B::ColorBurn
            | B::HardLight
            | B::SoftLight
            | B::Difference
            | B::Exclusion
            | B::Hue
            | B::Saturation
            | B::Color
            | B::Luminosity
            | B::Modulate => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Lighter => "lighter",
            Self::Xor => "xor",
            Self::SourceAtop => "source-atop",
            Self::DestinationAtop => "destination-atop",
        }
    }

    /// The `feComposite` that combines the source `s` with the layer `d`.
    fn primitive(self) -> &'static str {
        match self {
            Self::Lighter => {
                "<feComposite in=\"s\" in2=\"SourceGraphic\" operator=\"arithmetic\" k1=\"0\" \
                 k2=\"1\" k3=\"1\" k4=\"0\"/>"
            }
            Self::Xor => "<feComposite in=\"s\" in2=\"SourceGraphic\" operator=\"xor\"/>",
            Self::SourceAtop => "<feComposite in=\"s\" in2=\"SourceGraphic\" operator=\"atop\"/>",
            Self::DestinationAtop => {
                "<feComposite in=\"SourceGraphic\" in2=\"s\" operator=\"atop\"/>"
            }
        }
    }
}

/// The layer after `source` is added onto `destination` with `sum`, inside the clip path
/// `clip` when there is one, or `None` when the clip makes it another mix. `id` names the
/// filter and the source it reads; `size` is the drawing's, which the filter covers.
pub(super) fn composite(
    sum: Sum,
    (defs, id): (&mut String, &str),
    size: (f64, f64),
    (destination, source): (&str, &str),
    clip: Option<&str>,
) -> Option<String> {
    let source = match (clip, sum) {
        (None, _) => source.to_owned(),
        (Some(_), Sum::DestinationAtop) => return None,
        (Some(clip), Sum::Lighter | Sum::Xor | Sum::SourceAtop) => {
            format!("<g clip-path=\"url(#{clip})\">{source}</g>")
        }
    };
    let (width, height) = size;
    let _ = write!(
        defs,
        "<g id=\"{id}-source\">{source}</g><filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" \
         primitiveUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{width}\" \
         height=\"{height}\" color-interpolation-filters=\"sRGB\"><feImage href=\"#{id}-source\" \
         result=\"s\"/>{}</filter>",
        sum.primitive()
    );
    // A clear rectangle gives the layer the drawing's extent when it holds nothing yet.
    Some(format!(
        "<g filter=\"url(#{id})\"><rect width=\"{width}\" height=\"{height}\" fill=\"#000\" \
         fill-opacity=\"0\"/>{destination}</g>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sum: Sum, clip: Option<&str>) -> (Option<String>, String) {
        let mut defs = String::new();
        let layer = composite(sum, (&mut defs, "f"), (10.0, 10.0), ("<D/>", "<S/>"), clip);
        (layer, defs)
    }

    #[test]
    fn the_layer_is_filtered_with_the_source_as_an_image() {
        let (layer, defs) = run(Sum::Lighter, None);
        let layer = layer.expect("layer");
        assert!(layer.starts_with("<g filter=\"url(#f)\">") && layer.ends_with("<D/></g>"));
        assert!(defs.starts_with("<g id=\"f-source\"><S/></g>"));
        assert!(defs.contains("operator=\"arithmetic\" k1=\"0\" k2=\"1\" k3=\"1\" k4=\"0\""));
        assert!(defs.contains("color-interpolation-filters=\"sRGB\""));
        let (_, defs) = run(Sum::DestinationAtop, None);
        assert!(defs.contains("in=\"SourceGraphic\" in2=\"s\" operator=\"atop\""));
    }

    #[test]
    fn under_a_clip_the_source_is_clipped_or_the_operator_reported() {
        let (_, defs) = run(Sum::Xor, Some("c"));
        assert!(defs.starts_with("<g id=\"f-source\"><g clip-path=\"url(#c)\"><S/></g></g>"));
        assert_eq!(run(Sum::DestinationAtop, Some("c")).0, None);
    }
}

//! Porter-Duff operators of drawing commands that SVG can write exactly with masks
//! (Compositing and Blending 1 §9.1, <https://drafts.fxtf.org/compositing-1/#porterduffcompositingoperators>).
//! Each operator weighs the source shape `S` and what the layer already holds `D` by the
//! other's alpha or its complement, and an alpha mask is exactly that factor:
//!
//! - `source-in` S·αd, `source-out` S·(1−αd);
//! - `destination-in` D·αs, `destination-out` D·(1−αs);
//! - `destination-over` D over S, and `copy` S alone.
//!
//! The operators that add two weighted terms (`source-atop`, `destination-atop`, `xor`,
//! `lighter`) are not a mask; `draw_sum` writes them. As the HTML Standard asks of Canvas 2D,
//! compositing changes only the inside of the clip; outside it the layer keeps `D`. At the
//! antialiased edge of a clip that mixes `D` with the result by coverage, which a mask
//! writes exactly for the `destination-*` operators; `source-in`, `source-out` and `copy`
//! under a clip are reported.

use dui_core::source_model::DrawBlend;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    SourceIn,
    SourceOut,
    DestinationIn,
    DestinationOut,
    DestinationOver,
    Copy,
}

impl Operator {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::SourceIn => "source-in",
            Self::SourceOut => "source-out",
            Self::DestinationIn => "destination-in",
            Self::DestinationOut => "destination-out",
            Self::DestinationOver => "destination-over",
            Self::Copy => "copy",
        }
    }

    /// The operator of a blend when it is one of the mask operators.
    pub(super) fn of(blend: DrawBlend) -> Option<Self> {
        use DrawBlend as B;
        match blend {
            B::SourceIn => Some(Self::SourceIn),
            B::SourceOut => Some(Self::SourceOut),
            B::DestinationIn => Some(Self::DestinationIn),
            B::DestinationOut => Some(Self::DestinationOut),
            B::DestinationOver => Some(Self::DestinationOver),
            B::Copy => Some(Self::Copy),
            B::SourceOver
            | B::SourceAtop
            | B::DestinationAtop
            | B::Xor
            | B::Lighter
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
}

/// Where the masks go: the drawing's `defs`, its id counter and its size, which is the
/// region every mask covers.
pub(super) struct Masks<'a> {
    pub(super) defs: &'a mut String,
    pub(super) next_id: &'a mut usize,
    pub(super) size: (f64, f64),
}

impl Masks<'_> {
    /// The layer after `source` is composited onto `destination` with `operator`, inside
    /// the clip path `clip` when there is one, or `None` when the clip makes it a sum.
    pub(super) fn composite(
        &mut self,
        operator: Operator,
        destination: &str,
        source: &str,
        clip: Option<&str>,
    ) -> Option<String> {
        let Some(clip) = clip else {
            return Some(match operator {
                Operator::SourceIn => masked(&self.alpha(destination), source),
                Operator::SourceOut => masked(&self.inverse(destination), source),
                Operator::DestinationIn => masked(&self.alpha(source), destination),
                Operator::DestinationOut => masked(&self.inverse(source), destination),
                Operator::DestinationOver => format!("{source}{destination}"),
                Operator::Copy => source.to_owned(),
            });
        };
        // With clip coverage `c` the layer becomes D·(1−c) + op·c. When `op` is D·m this
        // is D·(1 − c·(1−m)), one mask; `destination-over` is D over S·c. The others mix
        // two colors by coverage, which needs a sum that SVG cannot write.
        let within = |content: &str| format!("<g clip-path=\"url(#{clip})\">{content}</g>");
        match operator {
            Operator::DestinationIn | Operator::DestinationOut => {
                let black = self.full("black");
                let kept = match operator {
                    Operator::DestinationIn => self.inverse(source),
                    Operator::DestinationOut
                    | Operator::SourceIn
                    | Operator::SourceOut
                    | Operator::DestinationOver
                    | Operator::Copy => self.alpha(source),
                };
                let lost = within(&masked(&kept, &black));
                let white = self.full("white");
                let mask = self.mask("luminance", &format!("{white}{lost}"));
                Some(masked(&mask, destination))
            }
            Operator::DestinationOver => Some(format!("{}{destination}", within(source))),
            Operator::SourceIn | Operator::SourceOut | Operator::Copy => None,
        }
    }

    fn id(&mut self) -> String {
        *self.next_id += 1;
        format!("dui-draw-composite-{}", self.next_id)
    }

    fn full(&self, fill: &str) -> String {
        let (width, height) = self.size;
        format!("<rect width=\"{width}\" height=\"{height}\" fill=\"{fill}\"/>")
    }

    fn mask(&mut self, kind: &str, content: &str) -> String {
        let id = self.id();
        let (width, height) = self.size;
        let _ = write!(
            self.defs,
            "<mask id=\"{id}\" mask-type=\"{kind}\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" \
             width=\"{width}\" height=\"{height}\">{content}</mask>"
        );
        id
    }

    /// A mask that lets through `content`'s alpha.
    fn alpha(&mut self, content: &str) -> String {
        self.mask("alpha", content)
    }

    /// A mask that lets through one minus `content`'s alpha: white, with `content`'s
    /// coverage painted black over it.
    fn inverse(&mut self, content: &str) -> String {
        let coverage = self.alpha(content);
        let black = self.full("black");
        let white = self.full("white");
        self.mask(
            "luminance",
            &format!("{white}<g mask=\"url(#{coverage})\">{black}</g>"),
        )
    }
}

fn masked(mask: &str, content: &str) -> String {
    format!("<g mask=\"url(#{mask})\">{content}</g>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(operator: Operator, clip: Option<&str>) -> (Option<String>, String) {
        let mut defs = String::new();
        let mut next_id = 0;
        let layer = Masks {
            defs: &mut defs,
            next_id: &mut next_id,
            size: (10.0, 10.0),
        }
        .composite(operator, "<D/>", "<S/>", clip);
        (layer, defs)
    }

    #[test]
    fn each_operator_weighs_one_side_by_the_other() {
        let (layer, defs) = run(Operator::SourceIn, None);
        let layer = layer.expect("layer");
        assert_eq!(layer, "<g mask=\"url(#dui-draw-composite-1)\"><S/></g>");
        assert!(defs.contains("mask-type=\"alpha\"") && defs.contains("<D/>"));
        let (layer, defs) = run(Operator::DestinationOut, None);
        let layer = layer.expect("layer");
        assert_eq!(layer, "<g mask=\"url(#dui-draw-composite-2)\"><D/></g>");
        assert!(defs.contains("mask-type=\"luminance\""));
        assert_eq!(
            run(Operator::DestinationOver, None).0.as_deref(),
            Some("<S/><D/>")
        );
        assert_eq!(run(Operator::Copy, None).0.as_deref(), Some("<S/>"));
        assert_eq!(Operator::of(DrawBlend::Xor), None);
    }

    #[test]
    fn outside_the_clip_the_layer_keeps_what_it_held() {
        let (layer, defs) = run(Operator::DestinationOut, Some("c"));
        // One luminance mask on D: white, less the source's coverage inside the clip.
        assert_eq!(
            layer.as_deref(),
            Some("<g mask=\"url(#dui-draw-composite-2)\"><D/></g>")
        );
        assert!(defs.contains("<g clip-path=\"url(#c)\"><g mask=\"url(#dui-draw-composite-1)\">"));
        assert_eq!(
            run(Operator::DestinationOver, Some("c")).0.as_deref(),
            Some("<g clip-path=\"url(#c)\"><S/></g><D/>")
        );
        assert_eq!(run(Operator::SourceIn, Some("c")).0, None);
    }
}

//! Paints and strokes of a drawing as SVG paint servers and attributes.

use super::markup::Markup;
use dui_core::source_model as sm;
use std::fmt::Write as _;

impl Markup<'_> {
    /// The `style` of a blend, or `None` with an issue for an operator SVG has no
    /// equivalent of.
    pub(super) fn blend(&mut self, blend: sm::DrawBlend) -> Option<String> {
        match blend_mode(blend) {
            Ok(None) => Some(String::new()),
            Ok(Some(mode)) => Some(format!(" style=\"mix-blend-mode:{mode}\"")),
            Err(name) => {
                self.issue(
                    name,
                    "this compositing operator has no SVG equivalent and is not drawn",
                );
                None
            }
        }
    }

    /// The paint server or color of `paint` and its opacity.
    pub(super) fn paint(&mut self, paint: &sm::DrawPaint) -> Option<(String, f64)> {
        use sm::DrawPaintSource as P;
        if let Some((name, reason)) = unwritten(paint) {
            self.issue(name, reason);
            return None;
        }
        let (stops, open, spread) = match &paint.source {
            P::Color { color } => {
                let (rgb, alpha) = rgba(color);
                return Some((rgb, alpha * paint.opacity));
            }
            P::LinearGradient {
                x0,
                y0,
                x1,
                y1,
                stops,
                spread,
                ..
            } => (
                stops.clone(),
                format!("linearGradient x1=\"{x0}\" y1=\"{y0}\" x2=\"{x1}\" y2=\"{y1}\""),
                *spread,
            ),
            P::RadialGradient {
                x0,
                y0,
                r0,
                x1,
                y1,
                r1,
                stops,
                spread,
                ..
            } => {
                // Past the start circle the cone of a repeated gradient goes on repeating,
                // which an SVG gradient from the apex cannot say.
                if !spread.is_pad() && *r0 != 0.0 {
                    self.issue(
                        "radialGradient",
                        "a repeated radial gradient whose start circle has a radius is not drawn",
                    );
                    return None;
                }
                let Some((stops, open)) = cone_apex([*x0, *y0, *r0], [*x1, *y1, *r1], stops) else {
                    self.issue(
                        "radialGradient",
                        "a start circle that is not inside the end circle and smaller has no \
                         SVG equivalent",
                    );
                    return None;
                };
                (stops, open, *spread)
            }
            P::ConicGradient { .. }
            | P::Mesh(_)
            | P::MeshGradient(_)
            | P::Image(_)
            | P::Composite { .. }
            | P::Backdrop => {
                return None;
            }
        };
        let id = self.id("paint");
        let kind = open.split(' ').next().unwrap_or_default().to_owned();
        let spread = match spread {
            // `unwritten` keeps `decal` out.
            sm::DrawSpread::Pad | sm::DrawSpread::Decal => "pad",
            sm::DrawSpread::Repeat => "repeat",
            sm::DrawSpread::Reflect => "reflect",
        };
        let _ = write!(
            self.defs,
            "<{open} id=\"{id}\" gradientUnits=\"userSpaceOnUse\" spreadMethod=\"{spread}\">"
        );
        for stop in &stops {
            let (rgb, alpha) = rgba(&stop.color);
            let _ = write!(
                self.defs,
                "<stop offset=\"{}\" stop-color=\"{rgb}\" stop-opacity=\"{alpha}\"/>",
                stop.offset
            );
        }
        let _ = write!(self.defs, "</{kind}>");
        Some((format!("url(#{id})"), paint.opacity))
    }
}

/// A two-circle gradient (the HTML Standard's `createRadialGradient`) as an SVG radial
/// gradient from a focal point. The circles of the gradient form a cone; drawn from its
/// apex, where the radius is zero, the same circles carry the stops at offsets moved by
/// the part of the cone before the start circle, and that part keeps the first color.
/// `usvg` reads no `fr`, so the start radius cannot be given directly. `None` when the
/// apex is not inside the end circle, which SVG would move.
pub(super) fn cone_apex(
    [x0, y0, r0]: [f64; 3],
    [x1, y1, r1]: [f64; 3],
    stops: &[sm::DrawStop],
) -> Option<(Vec<sm::DrawStop>, String)> {
    if r1 <= r0 {
        return None;
    }
    let apex = -r0 / (r1 - r0);
    let (fx, fy) = (x0 + apex * (x1 - x0), y0 + apex * (y1 - y0));
    if (fx - x1).hypot(fy - y1) >= r1 {
        return None;
    }
    let moved = |offset: f64| (offset - apex) / (1.0 - apex);
    let mut out: Vec<sm::DrawStop> = stops
        .first()
        .map(|first| sm::DrawStop {
            offset: 0.0,
            color: first.color.clone(),
        })
        .into_iter()
        .collect();
    out.extend(stops.iter().map(|stop| sm::DrawStop {
        offset: moved(stop.offset),
        color: stop.color.clone(),
    }));
    Some((
        out,
        format!("radialGradient fx=\"{fx}\" fy=\"{fy}\" cx=\"{x1}\" cy=\"{y1}\" r=\"{r1}\""),
    ))
}

/// `#rrggbbaa` as an SVG color and its alpha.
pub(super) fn rgba(color: &str) -> (String, f64) {
    let digits = color.trim_start_matches('#');
    let alpha = digits
        .get(6..8)
        .and_then(|alpha| u8::from_str_radix(alpha, 16).ok())
        .map_or(1.0, |alpha| f64::from(alpha) / 255.0);
    (format!("#{}", digits.get(..6).unwrap_or("000000")), alpha)
}

pub(super) fn stroke_attributes(stroke: &sm::DrawStroke) -> String {
    let cap = match stroke.cap {
        sm::DrawLineCap::Butt => "butt",
        sm::DrawLineCap::Round => "round",
        sm::DrawLineCap::Square => "square",
    };
    let join = match stroke.join {
        sm::DrawLineJoin::Miter => "miter",
        sm::DrawLineJoin::Round => "round",
        sm::DrawLineJoin::Bevel => "bevel",
    };
    let mut text = format!(
        " stroke-width=\"{}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"{join}\" stroke-miterlimit=\"{}\"",
        stroke.width, stroke.miter_limit
    );
    if stroke.dash.iter().any(|dash| *dash > 0.0) {
        let dashes: Vec<String> = stroke.dash.iter().map(f64::to_string).collect();
        let _ = write!(
            text,
            " stroke-dasharray=\"{}\" stroke-dashoffset=\"{}\"",
            dashes.join(" "),
            stroke.dash_offset
        );
    }
    text
}

/// The `mix-blend-mode` of a blend, `None` for plain source-over, or the name of an
/// operator SVG has no equivalent of.
pub(super) fn blend_mode(blend: sm::DrawBlend) -> Result<Option<&'static str>, &'static str> {
    use sm::DrawBlend as B;
    Ok(Some(match blend {
        B::SourceOver => return Ok(None),
        B::Multiply => "multiply",
        B::Screen => "screen",
        B::Overlay => "overlay",
        B::Darken => "darken",
        B::Lighten => "lighten",
        B::ColorDodge => "color-dodge",
        B::ColorBurn => "color-burn",
        B::HardLight => "hard-light",
        B::SoftLight => "soft-light",
        B::Difference => "difference",
        B::Exclusion => "exclusion",
        B::Hue => "hue",
        B::Saturation => "saturation",
        B::Color => "color",
        B::Luminosity => "luminosity",
        B::SourceIn => return Err("source-in"),
        B::SourceOut => return Err("source-out"),
        B::SourceAtop => return Err("source-atop"),
        B::DestinationOver => return Err("destination-over"),
        B::DestinationIn => return Err("destination-in"),
        B::DestinationOut => return Err("destination-out"),
        B::DestinationAtop => return Err("destination-atop"),
        B::Copy => return Err("copy"),
        B::Xor => return Err("xor"),
        B::Lighter => return Err("lighter"),
        B::Clear => return Err("clear"),
        B::Modulate => return Err("modulate"),
    }))
}

/// Why a paint has no SVG paint server, when it has none.
fn unwritten(paint: &sm::DrawPaint) -> Option<(&'static str, &'static str)> {
    use sm::DrawPaintSource as P;
    let (space, spread) = match &paint.source {
        P::Color { .. } => return None,
        P::LinearGradient {
            color_space,
            spread,
            ..
        }
        | P::RadialGradient {
            color_space,
            spread,
            ..
        } => (color_space, spread),
        P::ConicGradient { .. } => return Some(("conicGradient", "SVG has no conic gradient")),
        P::Mesh(_) => return Some(("mesh", "SVG has no colors at the corners of triangles")),
        P::MeshGradient(_) => return Some(("meshGradient", "SVG has no colors on a bent grid")),
        P::Image(_) => return Some(("image", "a picture as paint is not an SVG paint server")),
        P::Composite { .. } => return Some(("composite", "SVG has no paint of two paints")),
        P::Backdrop => return Some(("backdrop", "SVG has no paint of the backdrop")),
    };
    if !space.is_srgb() {
        return Some((
            "colorSpace",
            "SVG gradients do not mix colors in linear light",
        ));
    }
    if *spread == sm::DrawSpread::Decal {
        return Some(("spread", "an SVG gradient covers the whole shape"));
    }
    paint
        .dither
        .then_some(("dither", "SVG shapes are not dithered"))
}

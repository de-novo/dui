//! The bounds that the model's schema gives the values of a drawing.
use super::read::{Read, invalid};
use dui_core::source_model::{
    DrawCommand as C, DrawFilter, DrawImagePaint, DrawImageSource, DrawPaint,
    DrawPaintSource as Source, Drawing,
};

fn unit(n: f64) -> bool {
    (0. ..=1.).contains(&n)
}
fn lengths<const N: usize>(all: [Option<f64>; N]) -> bool {
    all.into_iter().flatten().all(|n| n >= 0.)
}

fn filter(filter: &DrawFilter) -> bool {
    match filter {
        DrawFilter::Blur {
            std_deviation_x: x,
            std_deviation_y: y,
            ..
        } => *x >= 0. && *y >= 0.,
        DrawFilter::Shadow { std_deviation, .. } => *std_deviation >= 0.,
        DrawFilter::AlphaThreshold { min, max, .. } => unit(*min) && unit(*max),
        DrawFilter::Offset { .. } | DrawFilter::ColorMatrix { .. } => true,
    }
}

fn source(paint: &Source) -> bool {
    match paint {
        Source::Image(image) => {
            let DrawImagePaint {
                width,
                height,
                pixels_per_unit,
                ..
            } = image.as_ref();
            lengths([*width, *height]) && *pixels_per_unit > 0.
        }
        Source::MeshGradient(mesh) => mesh.width > 0. && mesh.height > 0.,
        Source::Composite {
            destination,
            source: over,
            ..
        } => source(destination) && source(over),
        Source::Color { .. }
        | Source::LinearGradient { .. }
        | Source::RadialGradient { .. }
        | Source::ConicGradient { .. }
        | Source::Mesh(_)
        | Source::Backdrop => true,
    }
}
fn paint(paint: &DrawPaint) -> bool {
    source(&paint.source)
}

fn command(command: &C) -> bool {
    match command {
        C::Image {
            width,
            height,
            anchor,
            pixels_per_unit,
            ..
        } => lengths([*width, *height]) && anchor.iter().all(|n| unit(*n)) && *pixels_per_unit > 0.,
        C::TextBox {
            width,
            height,
            anchor,
            line_height,
            paint: ink,
            ..
        } => {
            lengths([*width, *height, *line_height])
                && anchor.iter().all(|n| unit(*n))
                && paint(ink)
        }
        C::BeginLayer { filters, .. } => filters.iter().all(filter),
        C::Fill { paint: ink, .. } | C::Stroke { paint: ink, .. } | C::Text { paint: ink, .. } => {
            paint(ink)
        }
        C::Save
        | C::Restore
        | C::Transform { .. }
        | C::SetTransform { .. }
        | C::Clip { .. }
        | C::Clear { .. }
        | C::Content
        | C::EndLayer
        | C::Unsupported { .. } => true,
    }
}

pub fn check(drawing: &Drawing) -> Read<()> {
    if let Some(at) = drawing.first_non_finite() {
        return invalid(format!("{at} must be a number"));
    }
    for (at, one) in drawing.commands.iter().enumerate() {
        let mut holds = command(one);
        one.each_image(&mut |image| {
            if let DrawImageSource::Drawing {
                pixels_per_unit: Some(n),
                ..
            } = image
            {
                holds &= *n > 0.
            }
        });
        if !holds {
            return invalid(format!("/commands/{at} is outside its range"));
        }
    }
    Ok(())
}

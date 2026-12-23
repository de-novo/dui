//! Builds the model operation of each transform function.

use dui_core::source_model as m;

pub(super) fn px(value: f64) -> m::Length {
    m::Length {
        value,
        unit: m::LengthUnit::Px,
    }
}

/// A depth length: percentages are not allowed on the z axis.
pub(super) fn depth(
    raw: &str,
    parse_length: &impl Fn(&str) -> Option<m::Length>,
) -> Option<m::Length> {
    parse_length(raw).filter(|length| length.unit != m::LengthUnit::Percent)
}

fn nonzero_depth(length: m::Length) -> Option<m::Length> {
    (length.value != 0.0).then_some(length)
}

pub(super) fn translate(x: m::Length, y: m::Length, z: Option<m::Length>) -> m::TransformOperation {
    m::TransformOperation::Translate(m::TranslateOperation {
        translate: m::TranslateAxes {
            x,
            y,
            z: z.and_then(nonzero_depth),
        },
    })
}

pub(super) fn scale(x: f64, y: f64, z: f64) -> m::TransformOperation {
    m::TransformOperation::Scale(m::ScaleOperation {
        scale: m::ScaleAxes {
            x,
            y,
            z: (z != 1.0).then_some(z),
        },
    })
}

pub(super) fn rotate(degrees: f64) -> m::TransformOperation {
    m::TransformOperation::Rotate(m::RotateOperation {
        rotate: m::RotateDegrees {
            degrees: if degrees == 0.0 { 0.0 } else { degrees },
        },
    })
}

/// A rotation around `[x, y, z]`. A rotation around the positive or negative z axis is the
/// planar rotation, so it keeps the 2D form.
pub(super) fn rotate_axis(x: f64, y: f64, z: f64, degrees: f64) -> m::TransformOperation {
    if x == 0.0 && y == 0.0 {
        // CSS Transforms 2 §12: a vector without a direction rotates nothing. The operation
        // stays in the list, because any transform forms a stacking context.
        let turn = if z == 0.0 { 0.0 } else { z.signum() * degrees };
        return rotate(turn);
    }
    m::TransformOperation::Rotate3d(m::Rotate3dOperation {
        rotate3d: m::RotateAxisDegrees { x, y, z, degrees },
    })
}

pub(super) fn skew(x: f64, y: f64) -> m::TransformOperation {
    m::TransformOperation::Skew(m::SkewOperation {
        skew: m::SkewDegrees { x, y },
    })
}

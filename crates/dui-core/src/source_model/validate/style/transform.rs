//! Transform operations.

use crate::source_model::length::LengthUnit;
use crate::source_model::transform::TransformOperation;
use crate::source_model::validate::check::Check;

impl<'a> Check<'a> {
    pub(in crate::source_model::validate) fn transform_operation(
        &mut self,
        pointer: &str,
        operation: &TransformOperation,
    ) {
        match operation {
            TransformOperation::Translate(translate) => {
                for (axis, length) in [("x", &translate.translate.x), ("y", &translate.translate.y)]
                {
                    if !length.value.is_finite() {
                        self.error(
                            format!("{pointer}/translate/{axis}/value"),
                            "must be a finite number",
                        );
                    }
                }
            }
            TransformOperation::Scale(scale) => {
                for (axis, value) in [("x", scale.scale.x), ("y", scale.scale.y)] {
                    if !value.is_finite() {
                        self.error(format!("{pointer}/scale/{axis}"), "must be a finite number");
                    }
                }
            }
            TransformOperation::Rotate(rotate) => {
                if !rotate.rotate.degrees.is_finite() {
                    self.error(
                        format!("{pointer}/rotate/degrees"),
                        "must be a finite number",
                    );
                }
            }
            TransformOperation::Skew(skew) => {
                self.finite_numbers(
                    &format!("{pointer}/skew"),
                    &[("x", skew.skew.x), ("y", skew.skew.y)],
                );
            }
            TransformOperation::Matrix(matrix) => {
                let m = &matrix.matrix;
                self.finite_numbers(
                    &format!("{pointer}/matrix"),
                    &[
                        ("a", m.a),
                        ("b", m.b),
                        ("c", m.c),
                        ("d", m.d),
                        ("e", m.e),
                        ("f", m.f),
                    ],
                );
            }
            TransformOperation::Rotate3d(rotate) => {
                let r = &rotate.rotate3d;
                self.finite_numbers(
                    &format!("{pointer}/rotate3d"),
                    &[("x", r.x), ("y", r.y), ("z", r.z), ("degrees", r.degrees)],
                );
            }
            TransformOperation::Perspective(perspective) => {
                if let Some(distance) = &perspective.perspective.distance
                    && (!distance.value.is_finite() || distance.value < 0.0)
                {
                    self.error(
                        format!("{pointer}/perspective/distance/value"),
                        "must be a finite nonnegative number",
                    );
                }
                if let Some(sides) = perspective.perspective.longer_sides
                    && (!(sides.is_finite() && sides > 0.0)
                        || perspective.perspective.distance.is_some())
                {
                    self.error(
                        format!("{pointer}/perspective/longerSides"),
                        "must be a finite positive number without a distance beside it",
                    );
                }
            }
            TransformOperation::Matrix3d(matrix) => {
                if matrix.matrix3d.len() != 16 || !matrix.matrix3d.iter().all(|v| v.is_finite()) {
                    self.error(format!("{pointer}/matrix3d"), "must list 16 finite numbers");
                }
            }
            TransformOperation::TranslateInContainer(translate) => {
                let by = &translate.translate_in_container;
                self.finite_numbers(
                    &format!("{pointer}/translateInContainer"),
                    &[("x", by.x), ("y", by.y)],
                );
            }
            TransformOperation::Offset(_) => {}
        }
        if let TransformOperation::Translate(translate) = operation
            && let Some(z) = &translate.translate.z
            && (!z.value.is_finite() || z.unit == LengthUnit::Percent)
        {
            self.error(
                format!("{pointer}/translate/z"),
                "must be a finite length without percentages",
            );
        }
        if let TransformOperation::Scale(scale) = operation
            && scale.scale.z.is_some_and(|z| !z.is_finite())
        {
            self.error(format!("{pointer}/scale/z"), "must be a finite number");
        }
    }
}

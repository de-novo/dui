//! Blending transform lists (CSS Transforms 2 §10).

use super::Blend;
use super::length::mix;
use super::matrix::{self, IDENTITY, Matrix};
use crate::source_model::{
    AffineMatrix, ContainerPercentages, Length, LengthUnit, Matrix3dOperation, MatrixOperation,
    PerspectiveDepth, PerspectiveOperation, Rotate3dOperation, RotateAxisDegrees, RotateDegrees,
    RotateOperation, ScaleAxes, ScaleOperation, SkewDegrees, SkewOperation,
    TransformOperation as Op, TranslateAxes, TranslateInContainerOperation, TranslateOperation,
};

const NEEDS_BOX: &str = "a transform matrix with a relative length needs the laid-out box";

fn px(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn translate(x: Length, y: Length, z: Option<Length>) -> Op {
    Op::Translate(TranslateOperation {
        translate: TranslateAxes { x, y, z },
    })
}

fn rotate(degrees: f64) -> Op {
    Op::Rotate(RotateOperation {
        rotate: RotateDegrees { degrees },
    })
}

fn translate_in_container(x: f64, y: f64) -> Op {
    Op::TranslateInContainer(TranslateInContainerOperation {
        translate_in_container: ContainerPercentages { x, y },
    })
}

/// The operation of the same kind that changes nothing.
fn identity_of(op: &Op) -> Op {
    match op {
        Op::Translate(_) => translate(px(0.0), px(0.0), None),
        Op::Scale(_) => Op::Scale(ScaleOperation {
            scale: ScaleAxes {
                x: 1.0,
                y: 1.0,
                z: None,
            },
        }),
        Op::Rotate(_) => rotate(0.0),
        Op::Skew(_) => Op::Skew(SkewOperation {
            skew: SkewDegrees { x: 0.0, y: 0.0 },
        }),
        Op::Matrix(_) => flat_operation(&IDENTITY),
        Op::Rotate3d(op) => Op::Rotate3d(Rotate3dOperation {
            rotate3d: RotateAxisDegrees {
                degrees: 0.0,
                ..op.rotate3d.clone()
            },
        }),
        Op::Perspective(_) => Op::Perspective(PerspectiveOperation {
            perspective: PerspectiveDepth::default(),
        }),
        Op::Matrix3d(_) => deep_operation(&IDENTITY),
        Op::Offset(op) => Op::Offset(op.clone()),
        Op::TranslateInContainer(_) => translate_in_container(0.0, 0.0),
    }
}

fn flat_operation(m: &Matrix) -> Op {
    Op::Matrix(MatrixOperation {
        matrix: AffineMatrix {
            a: m[0][0],
            b: m[0][1],
            c: m[1][0],
            d: m[1][1],
            e: m[3][0],
            f: m[3][1],
        },
    })
}

fn deep_operation(m: &Matrix) -> Op {
    Op::Matrix3d(Matrix3dOperation {
        matrix3d: m.iter().flatten().copied().collect(),
    })
}

/// The matrix of one operation, if it does not depend on the box or the font.
fn matrix_of(op: &Op) -> Option<Matrix> {
    let pixels = |length: &Length| {
        (length.unit == LengthUnit::Px || length.value == 0.0).then_some(length.value)
    };
    let mut out = IDENTITY;
    match op {
        Op::Translate(op) => {
            let z = op.translate.z.as_ref().map_or(Some(0.0), pixels)?;
            let axes = [pixels(&op.translate.x)?, pixels(&op.translate.y)?, z];
            [out[3][0], out[3][1], out[3][2]] = axes;
        }
        Op::Scale(op) => {
            out[0][0] = op.scale.x;
            out[1][1] = op.scale.y;
            out[2][2] = op.scale.z.unwrap_or(1.0);
        }
        Op::Rotate(op) => out = matrix::turned(turn([0.0, 0.0, 1.0], op.rotate.degrees)),
        Op::Rotate3d(op) => {
            let axis = [op.rotate3d.x, op.rotate3d.y, op.rotate3d.z];
            out = matrix::turned(turn(unit(axis), op.rotate3d.degrees));
        }
        Op::Skew(op) => {
            out[1][0] = op.skew.x.to_radians().tan();
            out[0][1] = op.skew.y.to_radians().tan();
        }
        Op::Matrix(op) => {
            let m = &op.matrix;
            [out[0][0], out[0][1]] = [m.a, m.b];
            [out[1][0], out[1][1]] = [m.c, m.d];
            [out[3][0], out[3][1]] = [m.e, m.f];
        }
        Op::Perspective(op) => {
            if op.perspective.longer_sides.is_some() {
                return None;
            }
            if let Some(distance) = &op.perspective.distance {
                out[2][3] = -1.0 / pixels(distance)?.max(1.0);
            }
        }
        Op::Matrix3d(op) => {
            for (cell, value) in out.iter_mut().flatten().zip(&op.matrix3d) {
                *cell = *value;
            }
        }
        Op::Offset(_) | Op::TranslateInContainer(_) => return None,
    }
    Some(out)
}

fn unit(axis: [f64; 3]) -> [f64; 3] {
    let length = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length == 0.0 {
        return [0.0, 0.0, 1.0];
    }
    axis.map(|v| v / length)
}

fn turn(axis: [f64; 3], degrees: f64) -> matrix::Quaternion {
    let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// The list as CSS writes it, or back. The model keeps the operation that applies first in
/// front, which is the last function of a CSS list.
fn turned_around(ops: &[Op]) -> Vec<Op> {
    ops.iter().rev().cloned().collect()
}

/// The matrix of operations in CSS order.
fn product(ops: &[Op]) -> Option<Matrix> {
    ops.iter().try_fold(IDENTITY, |all, op| {
        Some(matrix::multiply(&all, &matrix_of(op)?))
    })
}

fn blend_matrices(from: &Matrix, to: &Matrix, p: f64) -> Option<Op> {
    let blended = matrix::blend(from, to, p)?;
    Some(if matrix::is_flat(&blended) {
        flat_operation(&blended)
    } else {
        deep_operation(&blended)
    })
}

fn optional(a: &Option<Length>, b: &Option<Length>, p: f64) -> Option<Option<Length>> {
    let zero = Length {
        value: 0.0,
        unit: LengthUnit::Px,
    };
    if a.is_none() && b.is_none() {
        return Some(None);
    }
    let (a, b) = (a.as_ref().unwrap_or(&zero), b.as_ref().unwrap_or(&zero));
    super::length::blend(a, b, p).map(Some)
}

/// Offsets of two units stay exact as two translations in a row.
fn blend_translate(a: &TranslateAxes, b: &TranslateAxes, p: f64) -> Vec<Op> {
    let together = || {
        Some(translate(
            super::length::blend(&a.x, &b.x, p)?,
            super::length::blend(&a.y, &b.y, p)?,
            optional(&a.z, &b.z, p)?,
        ))
    };
    if let Some(op) = together() {
        return vec![op];
    }
    let part = |axes: &TranslateAxes, weight: f64| {
        let scaled = |length: &Length| Length {
            value: length.value * weight,
            unit: length.unit,
        };
        translate(
            scaled(&axes.x),
            scaled(&axes.y),
            axes.z.as_ref().map(scaled),
        )
    };
    vec![part(a, 1.0 - p), part(b, p)]
}

fn axis_of(op: &Op) -> Option<([f64; 3], f64)> {
    match op {
        Op::Rotate(op) => Some(([0.0, 0.0, 1.0], op.rotate.degrees)),
        Op::Rotate3d(op) => {
            let r = &op.rotate3d;
            Some((unit([r.x, r.y, r.z]), r.degrees))
        }
        _ => None,
    }
}

/// CSS Transforms 2 §10.2: around one axis the angle blends; otherwise the turn itself.
fn blend_turns(a: &Op, b: &Op, p: f64) -> Option<Op> {
    let ((from, start), (to, end)) = (axis_of(a)?, axis_of(b)?);
    let around = |axis: [f64; 3], degrees: f64| {
        if axis == [0.0, 0.0, 1.0] {
            return rotate(degrees);
        }
        Op::Rotate3d(Rotate3dOperation {
            rotate3d: RotateAxisDegrees {
                x: axis[0],
                y: axis[1],
                z: axis[2],
                degrees,
            },
        })
    };
    let same = from.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-9);
    if same || start == 0.0 {
        return Some(around(to, mix(start, end, p)));
    }
    if end == 0.0 {
        return Some(around(from, mix(start, end, p)));
    }
    let [x, y, z, w] = matrix::slerp(turn(from, start), turn(to, end), p);
    let half = w.clamp(-1.0, 1.0).acos();
    Some(around(unit([x, y, z]), (2.0 * half).to_degrees()))
}

/// Two distances of the viewer. The matrix entry is the inverse of the distance, and zero
/// without one, so the inverse blends.
fn blend_depth(a: &PerspectiveDepth, b: &PerspectiveDepth, p: f64) -> Option<PerspectiveDepth> {
    let blended = |inverses: [f64; 2]| {
        let value = mix(inverses[0], inverses[1], p);
        if value > 0.0 { Some(1.0 / value) } else { None }
    };
    let sides = [a.longer_sides, b.longer_sides];
    if sides.iter().any(Option::is_some) {
        if a.distance.is_some() || b.distance.is_some() {
            return None;
        }
        return Some(PerspectiveDepth {
            distance: None,
            longer_sides: blended(sides.map(|sides| sides.map_or(0.0, |sides| 1.0 / sides))),
        });
    }
    let inverse = |depth: &PerspectiveDepth| match &depth.distance {
        None => Some(0.0),
        Some(distance) => (distance.unit == LengthUnit::Px).then(|| 1.0 / distance.value.max(1.0)),
    };
    Some(PerspectiveDepth {
        distance: blended([inverse(a)?, inverse(b)?]).map(px),
        longer_sides: None,
    })
}

/// Two operations of one kind, or `None` when their kinds differ.
fn blend_pair(a: &Op, b: &Op, p: f64) -> Option<Vec<Op>> {
    Some(match (a, b) {
        (Op::Translate(a), Op::Translate(b)) => blend_translate(&a.translate, &b.translate, p),
        (Op::Scale(a), Op::Scale(b)) => {
            let z = match (a.scale.z, b.scale.z) {
                (None, None) => None,
                (a, b) => Some(mix(a.unwrap_or(1.0), b.unwrap_or(1.0), p)),
            };
            vec![Op::Scale(ScaleOperation {
                scale: ScaleAxes {
                    x: mix(a.scale.x, b.scale.x, p),
                    y: mix(a.scale.y, b.scale.y, p),
                    z,
                },
            })]
        }
        (Op::Rotate(_) | Op::Rotate3d(_), Op::Rotate(_) | Op::Rotate3d(_)) => {
            vec![blend_turns(a, b, p)?]
        }
        (Op::Skew(a), Op::Skew(b)) => vec![Op::Skew(SkewOperation {
            skew: SkewDegrees {
                x: mix(a.skew.x, b.skew.x, p),
                y: mix(a.skew.y, b.skew.y, p),
            },
        })],
        (Op::Perspective(from), Op::Perspective(to)) => {
            let perspective = blend_depth(&from.perspective, &to.perspective, p)?;
            vec![Op::Perspective(PerspectiveOperation { perspective })]
        }
        (Op::Matrix(_) | Op::Matrix3d(_), Op::Matrix(_) | Op::Matrix3d(_)) => {
            vec![blend_matrices(&matrix_of(a)?, &matrix_of(b)?, p)?]
        }
        (Op::Offset(a), Op::Offset(_)) => vec![Op::Offset(a.clone())],
        (Op::TranslateInContainer(a), Op::TranslateInContainer(b)) => {
            let (a, b) = (&a.translate_in_container, &b.translate_in_container);
            vec![translate_in_container(mix(a.x, b.x, p), mix(a.y, b.y, p))]
        }
        _ => return None,
    })
}

/// The list part of the way between two others (CSS Transforms 1 §11).
pub(super) fn blend(from: &[Op], to: &[Op], p: f64) -> Blend<Vec<Op>> {
    let blended = blend_functions(&turned_around(from), &turned_around(to), p);
    blended.map(|ops| turned_around(&ops))
}

fn blend_functions(from: &[Op], to: &[Op], p: f64) -> Blend<Vec<Op>> {
    let mut out = Vec::new();
    let longest = from.len().max(to.len());
    for index in 0..longest {
        let (a, b) = match (from.get(index), to.get(index)) {
            (Some(a), Some(b)) => (a.clone(), b.clone()),
            (Some(a), None) => (a.clone(), identity_of(a)),
            (None, Some(b)) => (identity_of(b), b.clone()),
            (None, None) => break,
        };
        if let Some(ops) = blend_pair(&a, &b, p) {
            out.extend(ops);
            continue;
        }
        // From the first pair that differs, the rest of both lists blends as one matrix.
        let rest = |list: &[Op]| product(list.get(index..).unwrap_or_default());
        let (Some(a), Some(b)) = (rest(from), rest(to)) else {
            return Blend::Unsupported(NEEDS_BOX);
        };
        return match blend_matrices(&a, &b, p) {
            Some(op) => {
                out.push(op);
                Blend::Value(out)
            }
            None => Blend::Discrete,
        };
    }
    Blend::Value(out)
}

/// `add`: the functions of `over` follow those of `under`.
pub(super) fn add(under: &[Op], over: &[Op]) -> Vec<Op> {
    over.iter().chain(under).cloned().collect()
}

/// `accumulate`: each amount grows by the one of the matching operation; scales grow by how
/// far they are from 1. Lists that do not match are joined.
pub(super) fn accumulate(under: &[Op], over: &[Op]) -> Vec<Op> {
    let joined = || add(under, over);
    if under.len() != over.len() {
        return joined();
    }
    let summed = under.iter().zip(over).map(|(a, b)| match (a, b) {
        (Op::Translate(a), Op::Translate(b)) => {
            let (a, b) = (&a.translate, &b.translate);
            vec![
                translate(a.x.clone(), a.y.clone(), a.z.clone()),
                translate(b.x.clone(), b.y.clone(), b.z.clone()),
            ]
        }
        (Op::Scale(a), Op::Scale(b)) => {
            let sum = |a: f64, b: f64| a + b - 1.0;
            vec![Op::Scale(ScaleOperation {
                scale: ScaleAxes {
                    x: sum(a.scale.x, b.scale.x),
                    y: sum(a.scale.y, b.scale.y),
                    z: a.scale
                        .z
                        .or(b.scale.z)
                        .map(|_| sum(a.scale.z.unwrap_or(1.0), b.scale.z.unwrap_or(1.0))),
                },
            })]
        }
        (Op::Rotate(a), Op::Rotate(b)) => vec![rotate(a.rotate.degrees + b.rotate.degrees)],
        (Op::TranslateInContainer(a), Op::TranslateInContainer(b)) => {
            let (a, b) = (&a.translate_in_container, &b.translate_in_container);
            vec![translate_in_container(a.x + b.x, a.y + b.y)]
        }
        (Op::Skew(a), Op::Skew(b)) => vec![Op::Skew(SkewOperation {
            skew: SkewDegrees {
                x: a.skew.x + b.skew.x,
                y: a.skew.y + b.skew.y,
            },
        })],
        _ => Vec::new(),
    });
    let summed: Vec<Vec<Op>> = summed.collect();
    if summed.iter().any(Vec::is_empty) {
        return joined();
    }
    summed.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn list(value: Value) -> Vec<Op> {
        serde_json::from_value(value).expect("operations")
    }

    fn blended(from: Value, to: Value, p: f64) -> Value {
        let Blend::Value(ops) = blend(&list(from), &list(to), p) else {
            panic!("a value");
        };
        serde_json::to_value(ops).expect("json")
    }

    /// Percentages of the container blend and add up as such; only layout knows their length.
    #[test]
    fn moves_by_the_container_blend_and_accumulate() {
        let by = |x: i32| json!([{"translateInContainer": {"x": x, "y": 0}}]);
        assert_eq!(blended(by(100), by(0), 0.25), by(75));
        assert_eq!(blended(by(100), json!([]), 0.25), by(75));
        let sum = accumulate(&list(by(100)), &list(by(-40)));
        assert_eq!(serde_json::to_value(sum).expect("json"), by(60));
        let scale = json!([{"scale": {"x": 2, "y": 2}}]);
        assert!(matches!(
            blend(&list(by(100)), &list(scale), 0.5),
            Blend::Unsupported(_)
        ));
    }

    #[test]
    fn matching_functions_blend_one_by_one() {
        let from = json!([{"rotate": {"degrees": 0}}]);
        let to = json!([{"scale": {"x": 3, "y": 1}}, {"rotate": {"degrees": 360}}]);
        assert_eq!(
            blended(from, to, 0.5),
            json!([{"scale": {"x": 2, "y": 1}}, {"rotate": {"degrees": 180}}])
        );
    }

    /// CSS `translateX(20px)` to `translateX(80px) rotate(90deg)`: the translations match.
    #[test]
    fn lists_match_from_the_function_that_applies_last() {
        let along = |x: i32| json!({"translate": {"x": {"value": x, "unit": "px"}, "y": {"value": 0, "unit": "px"}}});
        assert_eq!(
            blended(
                json!([along(20)]),
                json!([{"rotate": {"degrees": 90}}, along(80)]),
                0.5
            ),
            json!([{"rotate": {"degrees": 45}}, along(50)])
        );
    }

    #[test]
    fn the_function_that_applies_first_is_the_inner_one_of_the_matrix() {
        let along = json!({"translate": {"x": {"value": 80, "unit": "px"}, "y": {"value": 0, "unit": "px"}}});
        let whole = blended(
            json!([{"scale": {"x": 2, "y": 2}}]),
            json!([{"rotate": {"degrees": 90}}, along]),
            1.0,
        );
        assert_eq!(whole[0]["matrix"]["e"], json!(80));
    }

    #[test]
    fn two_units_of_a_translation_stay_exact() {
        let along = |value: i32, unit: &str| json!([{"translate": {"x": {"value": value, "unit": unit}, "y": {"value": 0, "unit": "px"}}}]);
        let parts = blended(along(100, "percent"), along(40, "px"), 0.25);
        assert_eq!(
            parts[1]["translate"]["x"],
            json!({"value": 75, "unit": "percent"})
        );
        assert_eq!(
            parts[0]["translate"]["x"],
            json!({"value": 10, "unit": "px"})
        );
    }

    #[test]
    fn different_functions_blend_as_matrices_and_need_absolute_lengths() {
        let half = blended(
            json!([{"scale": {"x": 2, "y": 2}}]),
            json!([{"rotate": {"degrees": 90}}]),
            0.5,
        );
        let a = half[0]["matrix"]["a"].as_f64().expect("a");
        assert!((a - 1.5 * 0.5_f64.sqrt()).abs() < 1e-9, "{half}");
        let relative = json!([{"translate": {"x": {"value": 1, "unit": "percent"},
            "y": {"value": 0, "unit": "px"}}}]);
        let turn = json!([{"rotate": {"degrees": 90}}]);
        assert!(matches!(
            blend(&list(relative), &list(turn), 0.5),
            Blend::Unsupported(_)
        ));
    }

    #[test]
    fn perspective_blends_by_its_inverse() {
        let deep =
            |value: i32| json!([{"perspective": {"distance": {"value": value, "unit": "px"}}}]);
        let half = blended(deep(100), deep(300), 0.5);
        let distance = half[0]["perspective"]["distance"]["value"].as_f64();
        assert!((distance.expect("distance") - 150.0).abs() < 1e-9);
    }

    #[test]
    fn accumulating_adds_amounts() {
        let grown = accumulate(
            &list(json!([{"scale": {"x": 2, "y": 2}}, {"rotate": {"degrees": 10}}])),
            &list(json!([{"scale": {"x": 1.5, "y": 1}}, {"rotate": {"degrees": 20}}])),
        );
        assert_eq!(
            serde_json::to_value(grown).expect("json"),
            json!([{"scale": {"x": 2.5, "y": 2}}, {"rotate": {"degrees": 30}}])
        );
    }
}

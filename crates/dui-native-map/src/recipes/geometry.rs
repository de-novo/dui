//! The SDK applies a new step before its receiver. Matrix arithmetic uses
//! the same row-vector operations as the other native geometry readers.
use super::*;
use crate::foundation::matrix::{self, Matrix};

pub(super) fn angle(c: &Call<'_>) -> Option<Answer> {
    let degrees = c
        .scalar("degrees")
        .or_else(|| Some(c.scalar("radians")? * 180. / std::f64::consts::PI))?;
    Some(typed(
        "angle",
        F::object([("degrees", F::object([("value", number(degrees))]))]),
    ))
}
pub(super) fn rect(c: &Call<'_>) -> Option<Answer> {
    let mut out = F::Record(vec![]);
    for k in ["x", "y", "width", "height"] {
        let arg = c
            .args
            .field(k)
            .or_else(|| c.value("size").field(k))
            .or_else(|| c.value("origin").field(k))?;
        let n = arg.at("value").number()?;
        out.put(
            k,
            if arg.has("unit") {
                arg.clone()
            } else {
                F::object([("value", number(n)), ("unit", F::Text("dp".into()))])
            },
        )
    }
    Some(typed("rect", out))
}
fn base(c: &Call<'_>, key: &str) -> Option<Matrix> {
    if c.tag(key) != Some("matrix") {
        return None;
    }
    let v = c
        .value(key)
        .items()
        .iter()
        .map(F::number)
        .collect::<Option<Vec<_>>>()?;
    if v.len() == 16 {
        return v.try_into().ok();
    }
    let [a, b, c, d, x, y, ..] = v.as_slice() else {
        return None;
    };
    Some([
        *a, *b, 0., 0., *c, *d, 0., 0., 0., 0., 1., 0., *x, *y, 0., 1.,
    ])
}
fn receiver(c: &Call<'_>, key: &str) -> Option<Matrix> {
    if c.args.has(key) {
        base(c, key)
    } else {
        Some(matrix::identity())
    }
}
fn component(arg: &F) -> Option<f64> {
    if arg.string("unit") == Some("dp") {
        arg.at("value").number()
    } else {
        scalar(arg)
    }
}
fn displacement(c: &Call<'_>, affine: bool, scale: bool) -> Option<Matrix> {
    let default = if scale { 1. } else { 0. };
    let [x, y, z] = if affine {
        let name = if scale { "scaleX" } else { "translationX" };
        let x = c
            .args
            .field(name)
            .unwrap_or(c.args.at("x"))
            .at("value")
            .number()?;
        [x, c.value("y").number()?, default]
    } else {
        let axis = |k| c.args.field(k).map_or(Some(default), component);
        [axis("x")?, axis("y")?, axis("z")?]
    };
    Some(if scale {
        matrix::scaling(x, y, z)
    } else {
        matrix::translation(x, y, z)
    })
}
fn turn(c: &Call<'_>) -> Option<Matrix> {
    let arg = c.args.at("angle");
    let n = match arg.string("unit") {
        Some("deg") => arg.at("value").number()? * std::f64::consts::PI / 180.,
        Some("rad") => arg.at("value").number()?,
        _ => scalar(arg)?,
    };
    Some(matrix::rotation(
        n,
        c.scalar("x")?,
        c.scalar("y")?,
        c.scalar("z")?,
    ))
}
pub(super) fn transform(recipe: Recipe, c: &Call<'_>) -> Option<Answer> {
    use Recipe::*;
    let result = if matches!(recipe, Affine) {
        let values = ["a", "b", "c", "d", "tx", "ty"].map(|k| component(c.args.at(k)));
        numbers(values.into_iter().collect::<Option<Vec<_>>>()?)
    } else if matches!(recipe, Matrix) {
        let mut values = vec![];
        for i in 1..=4 {
            for j in 1..=4 {
                values.push(c.scalar(&format!("m{i}{j}"))?)
            }
        }
        numbers(values)
    } else if matches!(recipe, MatrixProjection) {
        let m = receiver(c, "m")?;
        numbers([0, 1, 3, 4, 5, 7, 12, 13, 15].map(|i| m[i]))
    } else if matches!(recipe, MatrixFrom) {
        numbers(base(c, "m")?)
    } else if matches!(recipe, MatrixInvert | AffineInvert) {
        let m = base(
            c,
            if matches!(recipe, MatrixInvert) {
                "t"
            } else {
                "self"
            },
        )?;
        numbers(matrix::invert(m).unwrap_or(m))
    } else if matches!(recipe, MatrixConcat | AffineConcat) {
        let (a, b) = if matches!(recipe, MatrixConcat) {
            ("a", "b")
        } else {
            ("self", "t2")
        };
        numbers(matrix::concat(base(c, a)?, base(c, b)?))
    } else {
        let step = if matches!(recipe, AffineRotate) {
            let n = scalar(c.args.field("rotationAngle").unwrap_or(c.args.at("angle")))?;
            matrix::rotation(n, 0., 0., 1.)
        } else if matches!(recipe, MatrixRotate) {
            turn(c)?
        } else {
            displacement(
                c,
                matches!(recipe, AffineTranslate | AffineScale),
                matches!(recipe, AffineScale | MatrixScale),
            )?
        };
        numbers(matrix::concat(step, receiver(c, "self")?))
    };
    Some(typed("matrix", result))
}

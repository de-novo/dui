//! Named SDK value constructors. The host discovers the declaration and
//! resolves its arguments first. Object tags come from the host's type table,
//! never from a similarly named field in a caller's record.
use crate::{FactValue as F, foundation::color::rgba_bytes};
use serde::{Deserialize, Serialize};
mod colors;
mod geometry;
mod gradients;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Recipe {
    Variant,
    Rgb,
    Gray,
    Hsb,
    TimesAlpha,
    WithAlpha,
    Prominence,
    Mix,
    ByAppearance,
    GradientColors,
    GradientStops,
    OwnGradient,
    LinearGradient,
    RadialGradient,
    EllipticalGradient,
    AngularGradient,
    Angle,
    Rect,
    Affine,
    AffineTranslate,
    AffineRotate,
    AffineScale,
    AffineConcat,
    AffineInvert,
    Matrix,
    MatrixTranslate,
    MatrixScale,
    MatrixRotate,
    MatrixConcat,
    MatrixInvert,
    MatrixProjection,
    MatrixFrom,
}

/// The host retains identity for an argument or for the colors of a gradient.
/// A named result goes back through normal SDK lookup, including aliases.
#[derive(Serialize, Debug)]
#[serde(untagged)]
pub enum Answer {
    Typed {
        kind: &'static str,
        value: F,
    },
    Gradient {
        kind: &'static str,
        value: F,
        source: &'static str,
    },
    Selected {
        parameter: &'static str,
    },
    Named {
        api: String,
    },
    Problem {
        reason: String,
    },
}

fn typed(kind: &'static str, value: F) -> Answer {
    Answer::Typed { kind, value }
}
fn problem(reason: impl Into<String>) -> Answer {
    Answer::Problem {
        reason: reason.into(),
    }
}
fn number(n: f64) -> F {
    F::numeric(n)
}
fn numbers(values: impl IntoIterator<Item = f64>) -> F {
    F::List(values.into_iter().map(number).collect())
}
fn scalar(arg: &F) -> Option<f64> {
    if arg.has("unit") {
        return None;
    }
    arg.at("value").number().filter(|n| n.is_finite())
}
fn bytes(value: &F) -> Option<[u8; 4]> {
    rgba_bytes(value.items(), F::number)
}
fn rgba(channels: [u8; 4]) -> F {
    numbers(channels.map(f64::from))
}

struct Call<'a> {
    args: &'a F,
    meta: &'a F,
}
impl Call<'_> {
    fn value(&self, name: &str) -> &F {
        self.args.at(name).at("value")
    }
    fn scalar(&self, name: &str) -> Option<f64> {
        scalar(self.args.at(name))
    }
    fn tag(&self, name: &str) -> Option<&str> {
        self.meta.at("types").string(name)
    }
}

impl Recipe {
    pub fn read(self, input: &F) -> Option<Answer> {
        use Recipe::*;
        let call = Call {
            args: input.at("args"),
            meta: input,
        };
        match self {
            Variant => colors::variant(input),
            ByAppearance => colors::appearance(&call),
            Rgb | Gray | Hsb => colors::components(self, &call),
            TimesAlpha | WithAlpha | Prominence => colors::opacity(self, &call),
            Mix => colors::mix(&call),
            OwnGradient => gradients::own(bytes(call.value("self"))?),
            GradientColors | GradientStops | LinearGradient | RadialGradient
            | EllipticalGradient | AngularGradient => gradients::build(self, &call),
            Angle => geometry::angle(&call),
            Rect => geometry::rect(&call),
            Affine | AffineTranslate | AffineRotate | AffineScale | AffineConcat | AffineInvert
            | Matrix | MatrixTranslate | MatrixScale | MatrixRotate | MatrixConcat
            | MatrixInvert | MatrixProjection | MatrixFrom => geometry::transform(self, &call),
        }
    }
}

#[cfg(test)]
mod tests;

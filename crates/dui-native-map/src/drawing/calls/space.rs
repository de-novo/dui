//! The working list of a drawing, and the space each of its steps runs in. A step
//! whose meaning depends on that space waits for a pass over the finished list.
use super::read::{Halt, Read, invalid};
use crate::drawing::shapes::{Rect, vertices};
use dui_core::source_model::{
    DrawBlend, DrawColorSpace, DrawCommand as C, DrawFillRule, DrawFilter, DrawPaint, DrawPath,
    DrawSegment as S,
};

pub type Matrix = [f64; 6];
pub const IDENTITY: Matrix = [1., 0., 0., 1., 0., 0.];

#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// A filter in the space where its layer begins. `area` is the size of a layer that
/// a blur continues past its edges, when the layer has one of its own.
#[derive(Clone, Debug)]
pub struct Local {
    pub filter: DrawFilter,
    pub area: Option<Size>,
}
impl From<DrawFilter> for Local {
    fn from(filter: DrawFilter) -> Self {
        Self { filter, area: None }
    }
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub opacity: f64,
    pub blend: DrawBlend,
    pub local: Vec<Local>,
    pub filters: Vec<DrawFilter>,
    pub space: DrawColorSpace,
    /// A 3x3 matrix in rows, in the space where the layer begins until it is placed.
    pub projection: Option<[f64; 9]>,
}
impl Layer {
    pub fn new(opacity: f64, blend: DrawBlend) -> Self {
        Self {
            opacity,
            blend,
            local: vec![],
            filters: vec![],
            space: DrawColorSpace::Srgb,
            projection: None,
        }
    }
    pub fn plain() -> Self {
        Self::new(1., DrawBlend::SourceOver)
    }
    pub fn filtered(mut self, local: impl IntoIterator<Item = Local>) -> Self {
        self.local.extend(local);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unless {
    Later,
    Before,
}

#[derive(Clone, Debug)]
pub enum Step {
    Draw(Box<C>),
    Layer(Layer),
    /// A fill of everything the drawing shows, whatever the transform.
    Whole {
        paint: DrawPaint,
        fill_rule: DrawFillRule,
    },
    /// A clip to what lies outside the path.
    Outside {
        path: DrawPath,
        fill_rule: DrawFillRule,
    },
    /// A filter of every later operation (SwiftUI `addFilter`).
    Filter(Layer),
    /// A clip of every later operation to what a layer draws (SwiftUI `clipToLayer`).
    Mask {
        steps: Steps,
        opacity: f64,
        inverse: bool,
    },
    /// The content's place when no call draws it.
    Content(Unless),
}
pub type Steps = Vec<Step>;

impl From<C> for Step {
    fn from(command: C) -> Self {
        Self::Draw(Box::new(command))
    }
}
impl From<Layer> for Step {
    fn from(layer: Layer) -> Self {
        Self::Layer(layer)
    }
}

pub fn save() -> Step {
    C::Save.into()
}
pub fn restore() -> Step {
    C::Restore.into()
}
pub fn end() -> Step {
    C::EndLayer.into()
}
pub fn content() -> Step {
    C::Content.into()
}

pub fn transform(matrix: Matrix) -> Step {
    C::Transform { matrix }.into()
}
pub fn moved(x: f64, y: f64) -> Step {
    transform([1., 0., 0., 1., x, y])
}
pub fn fill(segments: Vec<S>, paint: DrawPaint, fill_rule: DrawFillRule) -> Step {
    C::Fill {
        path: DrawPath { segments },
        paint,
        fill_rule,
    }
    .into()
}
pub fn clip(segments: Vec<S>, fill_rule: DrawFillRule) -> Step {
    C::Clip {
        path: DrawPath { segments },
        fill_rule,
    }
    .into()
}
pub fn unsupported(name: impl Into<String>, reason: impl Into<String>) -> Step {
    C::Unsupported {
        name: name.into(),
        reason: reason.into(),
    }
    .into()
}
/// The steps, or in their place the name of what the model has no form for.
pub fn reported(name: &str, steps: Read<Steps>) -> Read<Steps> {
    match steps {
        Err(Halt::Unmodeled(reason)) => Ok(vec![unsupported(name, reason)]),
        other @ (Ok(_) | Err(Halt::Invalid(_))) => other,
    }
}
pub fn scope(steps: Steps) -> Steps {
    [vec![save()], steps, vec![restore()]].concat()
}
pub fn layered(layer: Layer, steps: Steps) -> Steps {
    [vec![layer.into()], steps, vec![end()]].concat()
}

/// The commands of a list whose waiting steps have all been placed.
pub fn finished(steps: Steps) -> Read<Vec<C>> {
    steps
        .into_iter()
        .map(|step| match step {
            Step::Draw(command) => Ok(*command),
            Step::Layer(l) => Ok(C::BeginLayer {
                opacity: l.opacity,
                blend: l.blend,
                filters: l.filters,
                filter_color_space: l.space,
                projection: l.projection,
            }),
            Step::Whole { .. }
            | Step::Outside { .. }
            | Step::Filter(_)
            | Step::Mask { .. }
            | Step::Content(_) => invalid("a drawing step was not placed"),
        })
        .collect()
}

pub fn multiply([a, b, c, d, e, f]: Matrix, [g, h, i, j, k, l]: Matrix) -> Matrix {
    [
        a * g + c * h,
        b * g + d * h,
        a * i + c * j,
        b * i + d * j,
        a * k + c * l + e,
        b * k + d * l + f,
    ]
}
pub fn invert([a, b, c, d, e, f]: Matrix) -> Option<Matrix> {
    let det = a * d - b * c;
    (det.is_finite() && det.abs() >= 1e-12).then_some([
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * f - d * e) / det,
        (b * e - a * f) / det,
    ])
}

/// Every step replaced by `visit(step, matrix)`, where `matrix` is the transform the
/// step runs under.
pub fn in_space(steps: Steps, mut visit: impl FnMut(Step, Matrix) -> Steps) -> Steps {
    let mut matrix = IDENTITY;
    let mut saved = vec![];
    let mut out = Vec::with_capacity(steps.len());
    for step in steps {
        let next = if let Step::Draw(command) = &step {
            state(command, matrix, &mut saved)
        } else {
            matrix
        };
        out.extend(visit(step, matrix));
        matrix = next;
    }
    out
}
fn state(command: &C, matrix: Matrix, saved: &mut Vec<Matrix>) -> Matrix {
    if let C::Transform { matrix: m } = command {
        return multiply(matrix, *m);
    }
    if let C::SetTransform { matrix: m } = command {
        return *m;
    }
    if *command == C::Save {
        saved.push(matrix)
    }
    if *command == C::Restore {
        return saved.pop().unwrap_or(IDENTITY);
    }
    matrix
}

/// A rectangle around the drawing in the space of `matrix`, wound `times` times.
pub fn around(size: Size, matrix: Matrix, times: i32) -> Option<Vec<S>> {
    let [a, b, c, d, e, f] = invert(matrix)?;
    let mut corners = vertices([-1., -1., size.width + 1., size.height + 1.])
        .map(|[x, y]| [a * x + c * y + e, b * x + d * y + f]);
    if times < 0 {
        corners.reverse()
    }
    let turns = (0..times.unsigned_abs()).flat_map(|_| corners);
    let mut out: Vec<S> = turns.map(super::read::line).collect();
    out[0] = super::read::start(corners[0]);
    out.push(S::Close);
    Some(out)
}

/// Every whole fill as a rectangle around the drawing. Its paint stays in its space.
pub fn place_wholes(steps: Steps, size: Size) -> Steps {
    in_space(steps, |step, matrix| {
        if let Step::Whole { paint, fill_rule } = step {
            around(size, matrix, 1)
                .map(|s| fill(s, paint, fill_rule))
                .into_iter()
                .collect()
        } else {
            vec![step]
        }
    })
}

pub fn grown(r: Rect, by: f64, [x, y]: [f64; 2]) -> Rect {
    Rect {
        left: r.left - by + x,
        top: r.top - by + y,
        right: r.right + by + x,
        bottom: r.bottom + by + y,
    }
}

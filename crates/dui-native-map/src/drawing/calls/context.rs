//! The filters and layer clips that a SwiftUI `GraphicsContext` keeps in its state. The
//! model filters layers, so each later operation is drawn in layers of its own. Measured on
//! macOS 26 (docs/en/source-model.md, Drawings):
//! - a filter works on every later operation alone, a whole `drawLayer` as one;
//! - the filter added last works first, and a clip made after a filter cuts what goes into
//!   the filter, while one made before it cuts what comes out;
//! - a filter's lengths are in the space of the transform when it was added;
//! - the context's opacity and blend mode composite the filtered result;
//! - `drawLayer` starts with none of them.
use super::filters::byte;
use super::read::Read;
use super::space::*;
use dui_core::source_model::{
    DrawBlend, DrawCommand as C, DrawFilter as F, DrawPaint, DrawPaintSource as Source,
};

#[derive(Clone)]
enum Kind {
    Clip(Step),
    Filter(Layer),
    Mask {
        steps: Steps,
        opacity: f64,
        inverse: bool,
    },
}
#[derive(Clone)]
struct Entry {
    kind: Kind,
    matrix: Matrix,
}
#[derive(Clone)]
struct State {
    entries: Vec<Entry>,
    matrix: Matrix,
}
type Look = (f64, DrawBlend);
const PLAIN: Look = (1., DrawBlend::SourceOver);

fn set(matrix: Matrix) -> Step {
    C::SetTransform { matrix }.into()
}

/// The opacity and the blend of an operation that draws.
fn look(step: &mut Step) -> Option<(&mut f64, &mut DrawBlend)> {
    fn of(paint: &mut DrawPaint) -> Option<(&mut f64, &mut DrawBlend)> {
        Some((&mut paint.opacity, &mut paint.blend))
    }
    match step {
        Step::Whole { paint, .. } => of(paint),
        Step::Layer(layer) => Some((&mut layer.opacity, &mut layer.blend)),
        Step::Draw(command) => match command.as_mut() {
            C::Fill { paint, .. }
            | C::Stroke { paint, .. }
            | C::Text { paint, .. }
            | C::TextBox { paint, .. } => of(paint),
            C::Image { opacity, blend, .. } => Some((opacity, blend)),
            C::Save
            | C::Restore
            | C::Transform { .. }
            | C::SetTransform { .. }
            | C::Clip { .. }
            | C::Clear { .. }
            | C::Content
            | C::BeginLayer { .. }
            | C::EndLayer
            | C::Unsupported { .. } => None,
        },
        Step::Outside { .. } | Step::Filter(_) | Step::Mask { .. } | Step::Content(_) => None,
    }
}
/// The operation without its opacity and blend, and those two.
fn split(mut step: Step) -> (Step, Look) {
    let own = look(&mut step).map(|(opacity, blend)| {
        (
            std::mem::replace(opacity, PLAIN.0),
            std::mem::replace(blend, PLAIN.1),
        )
    });
    (step, own.unwrap_or(PLAIN))
}

/// The steps before and after an operation that put one entry of the state around it.
fn around(entry: &Entry, (opacity, blend): Look) -> (Steps, Steps) {
    let space = set(entry.matrix);
    match &entry.kind {
        Kind::Clip(clip) => (vec![space, clip.clone()], vec![]),
        Kind::Filter(layer) => {
            let layer = Layer {
                opacity,
                blend,
                ..layer.clone()
            };
            (vec![space, layer.into()], vec![end()])
        }
        Kind::Mask {
            steps,
            opacity: own,
            inverse,
        } => {
            let cut = if *inverse {
                DrawBlend::DestinationOut
            } else {
                DrawBlend::DestinationIn
            };
            let mut after = vec![space];
            after.extend(layered(Layer::new(*own, cut), steps.clone()));
            after.push(end());
            (vec![Layer::new(opacity, blend).into()], after)
        }
    }
}

/// What opens and closes the entries, the first of them outermost.
fn wrap(entries: &[Entry], mut rest: Look, matrix: Matrix) -> (Steps, Steps) {
    let (mut open, mut close) = (vec![save()], vec![vec![restore()]]);
    for entry in entries {
        let (before, after) = around(entry, rest);
        if !matches!(entry.kind, Kind::Clip(_)) {
            rest = PLAIN
        }
        open.extend(before);
        close.push(after);
    }
    open.push(set(matrix));
    (open, close.into_iter().rev().flatten().collect())
}
fn through(entries: &[Entry], look: Look, matrix: Matrix, body: Steps) -> Steps {
    let (open, close) = wrap(entries, look, matrix);
    [open, body, close].concat()
}

/// The shadow of what a shape leaves empty has the alpha of the shape's color, not the
/// alpha the color leaves over: the shadow of the solid shape in the color times that
/// alpha, and the shape itself over or under it.
fn shaded(state: &State, own: Look, step: &Step) -> Option<Steps> {
    let State { entries, matrix } = state;
    let at = entries
        .iter()
        .rposition(|e| matches!(e.kind, Kind::Filter(_)))?;
    let Kind::Filter(layer) = &entries[at].kind else {
        return None;
    };
    let F::Shadow {
        color,
        std_deviation,
        dx,
        dy,
        above,
        only,
        inverted: true,
    } = &layer.local.first()?.filter
    else {
        return None;
    };
    let mut solid = step.clone();
    let paint = match &mut solid {
        Step::Whole { paint, .. } => paint,
        Step::Draw(command) => match command.as_mut() {
            C::Fill { paint, .. }
            | C::Stroke { paint, .. }
            | C::Text { paint, .. }
            | C::TextBox { paint, .. } => paint,
            C::Save
            | C::Restore
            | C::Transform { .. }
            | C::SetTransform { .. }
            | C::Clip { .. }
            | C::Clear { .. }
            | C::Image { .. }
            | C::Content
            | C::BeginLayer { .. }
            | C::EndLayer
            | C::Unsupported { .. } => return None,
        },
        Step::Layer(_)
        | Step::Outside { .. }
        | Step::Filter(_)
        | Step::Mask { .. }
        | Step::Content(_) => return None,
    };
    let Source::Color { color: ink } = &mut paint.source else {
        return None;
    };
    if ink.ends_with("ff") {
        return None;
    }
    let alpha = f64::from(byte(ink, 7)) / 255.;
    ink.replace_range(7.., "ff");
    let mut shade = entries[at..].to_vec();
    let faded = (f64::from(byte(color, 7)) * alpha).round() as u8;
    let shadow = F::Shadow {
        color: format!("{}{faded:02x}", &color[..7]),
        std_deviation: *std_deviation,
        dx: *dx,
        dy: *dy,
        above: *above,
        only: true,
        inverted: true,
    };
    shade[0].kind = Kind::Filter(Layer {
        local: vec![shadow.into()],
        ..layer.clone()
    });
    let shadow = through(&shade, PLAIN, *matrix, vec![solid]);
    let shape = through(&entries[at + 1..], PLAIN, *matrix, vec![step.clone()]);
    let both = if *only {
        shadow
    } else if *above {
        [shape, shadow].concat()
    } else {
        [shadow, shape].concat()
    };
    let (opacity, blend) = if at > 0 { PLAIN } else { own };
    let body = layered(Layer::new(opacity, blend), both);
    Some(through(&entries[..at], own, *matrix, body))
}

fn draws(step: &Step) -> bool {
    match step {
        Step::Whole { .. } => true,
        Step::Draw(command) => matches!(
            command.as_ref(),
            C::Fill { .. }
                | C::Stroke { .. }
                | C::Text { .. }
                | C::TextBox { .. }
                | C::Image { .. }
                | C::Content
        ),
        Step::Layer(_)
        | Step::Outside { .. }
        | Step::Filter(_)
        | Step::Mask { .. }
        | Step::Content(_) => false,
    }
}

/// The steps with the filters and layer clips of the state written as layers.
pub fn place_context(steps: Steps) -> Read<Steps> {
    if !steps
        .iter()
        .any(|s| matches!(s, Step::Filter(_) | Step::Mask { .. }))
    {
        return Ok(steps);
    }
    let mut state = State {
        entries: vec![],
        matrix: IDENTITY,
    };
    let mut saved = vec![];
    let mut layers = vec![];
    let mut out = vec![];
    for step in steps {
        let deferred = !state.entries.is_empty();
        let matrix = state.matrix;
        let entry = |kind| Entry { kind, matrix };
        match step {
            Step::Filter(layer) => state.entries.push(entry(Kind::Filter(layer))),
            Step::Mask {
                steps,
                opacity,
                inverse,
            } => state.entries.push(entry(Kind::Mask {
                steps: place_context(steps)?,
                opacity,
                inverse,
            })),
            Step::Draw(clip) if deferred && matches!(*clip, C::Clip { .. }) => {
                state.entries.push(entry(Kind::Clip((*clip).into())))
            }
            clip @ Step::Outside { .. } if deferred => state.entries.push(entry(Kind::Clip(clip))),
            Step::Layer(layer) => {
                let mut close = vec![];
                let mut own = Step::Layer(layer);
                if deferred {
                    let (plain, look) = split(own);
                    let (open, after) = wrap(&state.entries, look, matrix);
                    out.extend(open);
                    close = after;
                    own = plain;
                }
                out.push(own);
                layers.push((state.clone(), close));
                state.entries.clear();
            }
            step @ (Step::Draw(_) | Step::Whole { .. }) if deferred && draws(&step) => {
                let (plain, look) = split(step);
                out.extend(
                    shaded(&state, look, &plain).unwrap_or_else(|| {
                        through(&state.entries, look, matrix, vec![plain.clone()])
                    }),
                );
            }
            Step::Draw(command) => {
                let mut close = vec![];
                match command.as_ref() {
                    C::Save => saved.push(state.clone()),
                    C::Restore => state = saved.pop().unwrap_or(state),
                    C::Transform { matrix: m } => state.matrix = multiply(matrix, *m),
                    C::SetTransform { matrix: m } => state.matrix = *m,
                    C::EndLayer => {
                        if let Some((before, after)) = layers.pop() {
                            state = before;
                            close = after;
                        }
                    }
                    C::Clip { .. }
                    | C::Fill { .. }
                    | C::Stroke { .. }
                    | C::Clear { .. }
                    | C::Text { .. }
                    | C::TextBox { .. }
                    | C::Image { .. }
                    | C::Content
                    | C::BeginLayer { .. }
                    | C::Unsupported { .. } => {}
                }
                out.push(Step::Draw(command));
                out.extend(close);
            }
            step @ (Step::Whole { .. } | Step::Outside { .. } | Step::Content(_)) => out.push(step),
        }
    }
    Ok(out)
}

/// The content drawn once: where a call draws it, or else after the last background and
/// before the first foreground.
pub fn place_content(steps: Steps) -> Steps {
    let is = |step: &Step, place| matches!(step, Step::Content(u) if *u == place);
    let drawn = steps
        .iter()
        .any(|s| matches!(s, Step::Draw(c) if **c == C::Content));
    let chosen = steps
        .iter()
        .rposition(|s| is(s, Unless::Later))
        .or_else(|| steps.iter().position(|s| is(s, Unless::Before)))
        .filter(|_| !drawn);
    let of = |(at, step)| match step {
        Step::Content(_) => (chosen == Some(at)).then_some(content()),
        other @ (Step::Draw(_)
        | Step::Layer(_)
        | Step::Whole { .. }
        | Step::Outside { .. }
        | Step::Filter(_)
        | Step::Mask { .. }) => Some(other),
    };
    steps.into_iter().enumerate().filter_map(of).collect()
}

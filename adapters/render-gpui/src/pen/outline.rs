//! A path that can be drawn again at another place and size. A built path of GPUI keeps its
//! curves to itself, so this one also keeps the steps that made it.

use super::recording::Shift;
use gpui::{PathStyle, Pixels, Point, Transform, px};
use std::rc::Rc;

#[derive(Clone, Copy)]
enum Step {
    Move(Point<Pixels>),
    Line(Point<Pixels>),
    Cubic(Point<Pixels>, Point<Pixels>, Point<Pixels>),
    Arc {
        radii: Point<Pixels>,
        large: bool,
        sweep: bool,
        to: Point<Pixels>,
    },
    Close,
}

/// Builds a [`Path`], as [`gpui::PathBuilder`] does.
pub(crate) struct PathBuilder {
    steps: Vec<Step>,
    dashes: Vec<Pixels>,
    transform: Option<Transform>,
    pub(crate) style: PathStyle,
}

/// A path and the steps that made it.
#[derive(Clone)]
pub(crate) struct Path {
    pub(super) shape: gpui::Path,
    source: Rc<PathBuilder>,
}

impl PathBuilder {
    fn of(builder: gpui::PathBuilder) -> Self {
        Self {
            steps: Vec::new(),
            dashes: Vec::new(),
            transform: None,
            style: builder.style,
        }
    }

    pub(crate) fn fill() -> Self {
        Self::of(gpui::PathBuilder::fill())
    }

    pub(crate) fn stroke(width: Pixels) -> Self {
        Self::of(gpui::PathBuilder::stroke(width))
    }

    pub(crate) fn dash_array(mut self, dashes: &[Pixels]) -> Self {
        self.dashes = dashes.to_vec();
        self
    }

    pub(crate) fn move_to(&mut self, to: Point<Pixels>) {
        self.steps.push(Step::Move(to));
    }

    pub(crate) fn line_to(&mut self, to: Point<Pixels>) {
        self.steps.push(Step::Line(to));
    }

    pub(crate) fn cubic_bezier_to(
        &mut self,
        to: Point<Pixels>,
        first: Point<Pixels>,
        second: Point<Pixels>,
    ) {
        self.steps.push(Step::Cubic(to, first, second));
    }

    /// An arc of an ellipse whose axes are those of the page.
    pub(crate) fn arc_to(
        &mut self,
        radii: Point<Pixels>,
        large: bool,
        sweep: bool,
        to: Point<Pixels>,
    ) {
        self.steps.push(Step::Arc {
            radii,
            large,
            sweep,
            to,
        });
    }

    pub(crate) fn close(&mut self) {
        self.steps.push(Step::Close);
    }

    pub(crate) fn add_polygon(&mut self, points: &[Point<Pixels>]) {
        let Some((first, rest)) = points.split_first() else {
            return;
        };
        self.move_to(*first);
        self.steps.extend(rest.iter().copied().map(Step::Line));
        self.close();
    }

    pub(crate) fn transform(&mut self, transform: Transform) {
        self.transform = Some(transform);
    }

    /// The path, or `None` when a point of it is no finite number.
    pub(crate) fn build(self) -> Option<Path> {
        Some(Path {
            shape: self.shape(None)?,
            source: Rc::new(self),
        })
    }

    fn shape(&self, shift: Option<&Shift>) -> Option<gpui::Path> {
        let scale = shift.map_or(1.0, |shift| shift.scale);
        let style = match self.style {
            PathStyle::Stroke(mut options) => {
                options.line_width *= scale;
                PathStyle::Stroke(options)
            }
            PathStyle::Fill(options) => PathStyle::Fill(options),
        };
        let mut path = gpui::PathBuilder::fill().with_style(style);
        for step in &self.steps {
            match *step {
                Step::Move(to) => path.move_to(to),
                Step::Line(to) => path.line_to(to),
                Step::Cubic(to, first, second) => path.cubic_bezier_to(to, first, second),
                Step::Arc {
                    radii,
                    large,
                    sweep,
                    to,
                } => path.arc_to(radii, px(0.0), large, sweep, to),
                Step::Close => path.close(),
            }
        }
        if !self.dashes.is_empty() {
            let dashes: Vec<Pixels> = self.dashes.iter().map(|dash| *dash * scale).collect();
            path = path.dash_array(&dashes);
        }
        match (self.transform, shift.map(Shift::transform)) {
            (Some(own), Some(shift)) => path.transform(own.then(&shift)),
            (Some(only), None) | (None, Some(only)) => path.transform(only),
            (None, None) => {}
        }
        path.build().ok()
    }
}

impl Path {
    /// The path where `shift` puts it.
    pub(super) fn shifted(&self, shift: &Shift) -> Option<gpui::Path> {
        self.source.shape(Some(shift))
    }

    /// The bytes it takes, about.
    pub(super) fn bytes(&self) -> usize {
        // GPUI keeps a curve of six numbers for each step.
        self.source.steps.len() * (size_of::<Step>() + 24) + size_of::<PathBuilder>()
    }
}

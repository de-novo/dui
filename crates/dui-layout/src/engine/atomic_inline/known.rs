//! The independent layouts of atomic inline boxes that one layout has already made.
//!
//! A box is laid out for its smallest, its preferred and its used width, and again when its
//! containing block gets its size. Each of these layouts asks the same of the boxes inside it,
//! so without this the work would grow with the power of the nesting depth. An outermost box is
//! laid out a fixed number of times, so its own layouts are not kept, and those of the boxes
//! inside it are dropped with it.

use crate::{
    engine::{
        layout_pass::Layout, output::LayoutError, root_sizing::RootWidthSpace,
        style_values::length_contains_percentage,
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::{cell::RefCell, collections::BTreeMap};

/// Everything an independent layout depends on, besides the text measurer.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Request {
    // The short facts come first, because the comparison ends at the first difference.
    pub(super) width_space: RootWidthSpace,
    /// `None` when the layout does not depend on it: see [`follows_basis`].
    pub(super) width_basis: Option<f64>,
    pub(super) overrides: Vec<(sm::StyleProperty, sm::StyleValue)>,
    pub(super) env: LayoutEnvironment,
    pub(super) inherited: ComputedStyle,
    pub(super) element: sm::Element,
}

type Outcome = Result<Layout, LayoutError>;

/// The layouts by the model id of their root. They share one text measurer.
#[derive(Default)]
pub(in crate::engine) struct KnownLayouts {
    made: RefCell<BTreeMap<String, Vec<(Request, Outcome)>>>,
    inside_a_box: bool,
}

impl KnownLayouts {
    /// For the boxes inside one outermost box.
    pub(super) fn inside_a_box() -> Self {
        Self {
            inside_a_box: true,
            ..Self::default()
        }
    }

    pub(super) fn is_inside_a_box(&self) -> bool {
        self.inside_a_box
    }

    pub(super) fn get(&self, request: Request, lay_out: impl FnOnce() -> Outcome) -> Outcome {
        let id = request.element.id.clone();
        let known = self.made.borrow().get(&id).and_then(|layouts| {
            let (_, outcome) = layouts.iter().find(|(made, _)| *made == request)?;
            Some(outcome.clone())
        });
        known.unwrap_or_else(|| {
            let outcome = lay_out();
            let mut layouts = self.made.borrow_mut();
            let made = layouts.entry(id).or_default();
            made.push((request, outcome.clone()));
            outcome
        })
    }
}

/// Whether the layout of a box with this style can change with the width of its containing
/// block when its own width is given or asked of its contents.
pub(super) fn follows_basis(style: &ComputedStyle) -> bool {
    use sm::StyleProperty as P;
    !style.unresolved_values.is_empty()
        || style.values.iter().any(|(property, value)| {
            let word = match value {
                sm::StyleValue::Keyword { value } => Some(value.as_str()),
                _ => None,
            };
            length_contains_percentage(value)
                || matches!(property, P::MinWidth | P::MaxWidth)
                    && word.is_some_and(|word| {
                        !matches!(word, "auto" | "none" | "min-content" | "max-content")
                    })
        })
}

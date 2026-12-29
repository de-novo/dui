//! The gutter that a page keeps free in its viewport, decided before any length is resolved.
//!
//! Viewport lengths leave it out (CSS Values 4 §6.1.2.1), and `scrollbar-gutter` and
//! `scrollbar-width` take no lengths, so the root element can be decided first.

use super::element_ctx::CascadePass;
use super::evidence::Tri;
use super::media::style_condition_state;
use super::merged::decide_own_declarations;
use crate::options::Viewport;
use dui_core::source_model as sm;
use sm::StyleProperty as P;

/// The width that the gutter of a page takes from viewport lengths, in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PageGutter {
    Proven(f64),
    /// Its presence or its thickness is not known. No viewport length can be resolved.
    Unproven,
}

impl PageGutter {
    pub(crate) const NONE: Self = Self::Proven(0.0);

    /// The width that `100vw` stands for. Media conditions keep the whole one.
    pub(crate) fn length_width(self, viewport: Viewport) -> Option<f64> {
        match self {
            Self::Proven(gutter) => Some((viewport.width - gutter).max(0.0)),
            Self::Unproven => None,
        }
    }

    /// The viewport that lengths are resolved against.
    pub(super) fn length_viewport(self, viewport: Option<Viewport>) -> Option<Viewport> {
        let viewport = viewport?;
        self.length_width(viewport)
            .map(|width| Viewport { width, ..viewport })
    }
}

/// The gutter of a page whose root element has not been decided yet.
pub(super) fn before_lengths(
    root: &sm::Node,
    pass: CascadePass<'_>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
) -> PageGutter {
    let Some(html) = page_root(root) else {
        return PageGutter::NONE;
    };
    // The root decides these two by its own rules alone.
    let mut alone = sm::Node::Element(sm::Element {
        children: Vec::new(),
        ..html.clone()
    });
    decide_own_declarations(&mut alone, pass);
    of_decided(&alone, pass.viewport, pass.color_scheme, scrollbar)
}

/// Whether a stylesheet or the root itself says anything about a gutter.
pub(super) fn may_exist(root: &sm::Node, table: &sm::BuiltCssCascade) -> bool {
    let declares = |rule: &sm::BuiltCssRule| {
        rule.declarations
            .iter()
            .any(|declaration| declaration.css_property == "scrollbar-gutter")
    };
    page_root(root).is_some_and(|html| {
        html.style
            .iter()
            .any(|declaration| declaration.property == P::ScrollbarGutter)
            || table.rules.iter().any(declares)
    })
}

/// The gutter that the declarations of the root element ask for. Layout decides
/// it by the same rule from the same declarations.
pub(super) fn of_decided(
    root: &sm::Node,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
) -> PageGutter {
    let Some(html) = page_root(root) else {
        return PageGutter::NONE;
    };
    let winner = |property| {
        html.style.iter().rev().find(|declaration| {
            declaration.property == property
                && style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                    != Tri::No
        })
    };
    let proven = |property| match winner(property) {
        None => Some("auto"),
        Some(declaration) => keyword(&declaration.value),
    };
    let own_thickness =
        winner(P::ScrollbarThickness).and_then(|declaration| match declaration.value {
            sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            } if value >= 0.0 => Some(value),
            _ => None,
        });
    let asked = sm::AskedGutter {
        gutter: proven(P::ScrollbarGutter),
        width: proven(P::ScrollbarWidth),
        own_thickness,
        horizontal: matches!(
            proven(P::WritingMode),
            Some("auto" | "horizontal-tb" | "initial" | "inherit")
        ),
    };
    match sm::ViewportGutter::of(asked, scrollbar) {
        None => PageGutter::NONE,
        Some(gutter) if gutter.reasons.is_empty() => PageGutter::Proven(gutter.width()),
        Some(_) => PageGutter::Unproven,
    }
}

/// A gutter belongs to a page, whose component holds the `html` element itself.
fn page_root(root: &sm::Node) -> Option<&sm::Element> {
    match root {
        sm::Node::Element(element) if element.tag == "html" => Some(element),
        _ => None,
    }
}

fn keyword(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Keyword { value } => Some(value),
        sm::StyleValue::Token { resolved, .. } => resolved.as_deref().and_then(keyword),
        _ => None,
    }
}

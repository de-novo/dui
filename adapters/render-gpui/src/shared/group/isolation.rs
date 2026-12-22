//! Which boxes blend with or filter what is behind them, and which ancestor bounds that
//! backdrop.
//!
//! `mix-blend-mode` mixes an element with its backdrop inside the nearest isolated group:
//! every stacking context is isolated (Compositing and Blending 1 §3.2, §3.4).
//! `backdrop-filter` reads what is painted behind the element up to its backdrop root
//! (Filter Effects 2 §3.1): the root element, or an ancestor with a filter, opacity below
//! one, a mask, a clip path, a backdrop filter or a blend mode.
use super::super::{BoxNode, SharedPainter, Values, keyword, number};
use crate::{RValue, effects};

/// The element's blend mode, when it is not `normal`.
pub(super) fn blend_mode(values: &Values) -> Option<&str> {
    keyword(values, "blendMode").filter(|mode| *mode != "normal")
}

/// The standard deviation of the element's backdrop blur in pixels, when it blurs.
/// `Err` when a backdrop filter is set but cannot be read.
pub(super) fn backdrop_blur(values: &Values) -> Result<Option<f32>, ()> {
    match values.get("backdropBlur") {
        None => Ok(None),
        Some(RValue::Length(crate::LengthValue::Px(radius))) if radius.is_finite() => {
            Ok((*radius > 0.0).then_some(*radius))
        }
        Some(RValue::Keyword(keyword)) if keyword == "none" => Ok(None),
        Some(_) => Err(()),
    }
}

/// Whether the element is a stacking context, so an isolated group (CSS 2 §9.9.1,
/// CSS Positioned Layout 3 §4, Compositing and Blending 1 §3.2; a backdrop filter makes
/// one, Filter Effects 2 §3). `parent` holds the
/// parent's values, for flex and grid items with a `z-index`.
pub(super) fn isolates(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    values: &Values,
    parent: Option<&Values>,
) -> bool {
    let z_index = number(values, "zIndex").is_some();
    let position = keyword(values, "position").unwrap_or("static");
    let item = parent
        .and_then(|parent| keyword(parent, "display"))
        .is_some_and(|display| display.contains("flex") || display.contains("grid"));
    effects::forms_stacking_context(values)
        || number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        || values.contains_key("maskBorder")
        || values.contains_key("reflection")
        || painter.context.clips.contains_key(&node.id)
        || matches!(position, "fixed" | "sticky")
        || (z_index && (position != "static" || item))
        || backdrop_blur(values) != Ok(None)
        // Size containment brings layout containment (CSS Containment 3 §4).
        || keyword(values, "containerType").is_some_and(|kind| kind != "normal")
}

/// Whether the element bounds the backdrop of the backdrop filters inside it.
pub(super) fn backdrop_root(painter: &SharedPainter<'_>, node: &BoxNode, values: &Values) -> bool {
    effects::steps(values, painter.env).is_none_or(|steps| !steps.is_empty())
        || number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        || !effects::layers(values, "maskLayers").is_empty()
        || values.contains_key("maskBorder")
        || painter.context.clips.contains_key(&node.id)
        || backdrop_blur(values) != Ok(None)
        || blend_mode(values).is_some()
}

/// The descendants of a box that blend with the backdrop it isolates, or filter the
/// backdrop it is the root of. The box itself counts as isolated and as a backdrop root.
#[derive(Default)]
pub(super) struct Pending<'n> {
    pub(super) blend: Vec<&'n BoxNode>,
    pub(super) backdrop: Vec<&'n BoxNode>,
}

impl<'n> Pending<'n> {
    pub(super) fn of(painter: &SharedPainter<'_>, node: &'n BoxNode) -> Self {
        let empty = Values::new();
        let values = painter.context.styles.get(&node.id).unwrap_or(&empty);
        let mut pending = Self::default();
        pending.walk(painter, node, values, true, true);
        pending
    }

    /// The model property the effect is reported under: backdrop filters first.
    pub(super) fn property(&self) -> Option<&'static str> {
        if !self.backdrop.is_empty() {
            Some("backdropBlur")
        } else if !self.blend.is_empty() {
            Some("blendMode")
        } else {
            None
        }
    }

    fn walk(
        &mut self,
        painter: &SharedPainter<'_>,
        node: &'n BoxNode,
        values: &Values,
        blends: bool,
        filters: bool,
    ) {
        let empty = Values::new();
        for child in &node.children {
            let own = painter.context.styles.get(&child.id).unwrap_or(&empty);
            if blends && blend_mode(own).is_some() {
                self.blend.push(child);
            }
            if filters && backdrop_blur(own) != Ok(None) {
                self.backdrop.push(child);
            }
            let blends = blends && !isolates(painter, child, own, Some(values));
            let filters = filters && !backdrop_root(painter, child, own);
            if blends || filters {
                self.walk(painter, child, own, blends, filters);
            }
        }
    }
}

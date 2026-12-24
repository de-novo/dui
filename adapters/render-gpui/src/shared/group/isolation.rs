//! Which boxes blend with or filter what is behind them, and which ancestor bounds that
//! backdrop.
//!
//! `mix-blend-mode` mixes an element with its backdrop inside the nearest isolated group:
//! every stacking context is isolated (Compositing and Blending 1 §3.2, §3.4). Whether a
//! box is a stacking context is the decision the paint order makes,
//! [`crate::paint_order::stacking_context`]. `backdrop-filter` reads what is painted behind
//! the element up to its backdrop root (Filter Effects 2 §3.1): the root element, or an
//! ancestor with a filter, opacity below one, a mask, a clip path, a backdrop filter or a
//! blend mode.
use super::{behind::Behind, own};
use crate::{
    effects,
    shared::{
        painter::SharedPainter,
        style_values::{Values, keyword, number},
        surface_light,
    },
};
use dui_layout::BoxNode;

/// The element's blend mode, when it is not `normal`.
pub(super) fn blend_mode(values: &Values) -> Option<&str> {
    keyword(values, "blendMode").filter(|mode| *mode != "normal")
}

/// Whether the parent of `node` lays out flex or grid items, so `zIndex` acts on it.
fn item(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    let parent = painter
        .context
        .parents
        .get(&node.id)
        .and_then(|parent| painter.context.styles.get(parent));
    crate::paint_order::lays_out_items(parent)
}

/// Whether the element is a stacking context, so an isolated group.
pub(super) fn isolates(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own(painter, node).is_some_and(|values| {
        crate::paint_order::stacking_context(values, item(painter, node), painter.base_effect(node))
    })
}

/// Whether the element bounds the backdrop of the backdrop filters inside it.
pub(super) fn backdrop_root(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    let Some(values) = own(painter, node) else {
        return false;
    };
    effects::steps(values, painter.env).is_none_or(|steps| !steps.is_empty())
        || number(values, "opacity").is_some_and(|opacity| opacity < 1.0)
        || !effects::layers(values, "maskLayers").is_empty()
        || values.contains_key("maskBorder")
        || painter.context.clips.contains_key(&node.id)
        || Behind::at(painter, node, values) != Ok(None)
        || blend_mode(values).is_some()
}

/// Whether blend modes and backdrop filters inside `node` reach past it to its parent's
/// backdrop: the node itself blends or filters, or something inside it does and the node
/// neither isolates it nor bounds its backdrop. Invisible boxes reach nothing.
fn reaches(painter: &SharedPainter<'_>, node: &BoxNode) -> (bool, bool) {
    if let Some(known) = painter.groups.reaches.borrow().get(&node.id) {
        return *known;
    }
    let found = match own(painter, node) {
        Some(_) if painter.context.opacities.get(&node.id) == Some(&0.0) => (false, false),
        Some(values) => {
            let (blend, backdrop) = inside(painter, node);
            (
                blend_mode(values).is_some() || blend && !isolates(painter, node),
                Behind::at(painter, node, values) != Ok(None)
                    || backdrop && !backdrop_root(painter, node),
            )
        }
        None => inside(painter, node),
    };
    painter
        .groups
        .reaches
        .borrow_mut()
        .insert(node.id.clone(), found);
    found
}

/// Whether light over the box mixes with what is under it.
fn mixes_light(painter: &SharedPainter<'_>, node: &BoxNode) -> bool {
    own(painter, node).is_some_and(|values| surface_light::blend_mode(values).is_some())
}

/// Whether a blend mode, or light over the node, and a backdrop filter inside `node` read the backdrop `node` holds.
pub(super) fn inside(painter: &SharedPainter<'_>, node: &BoxNode) -> (bool, bool) {
    let mixes = mixes_light(painter, node);
    node.children
        .iter()
        .fold((mixes, false), |(blend, backdrop), child| {
            let (b, f) = reaches(painter, child);
            (blend || b, backdrop || f)
        })
}

/// The elements inside `node` that blend with the backdrop it holds, and those that
/// filter it.
#[derive(Default)]
pub(super) struct Pending<'n> {
    pub(super) blend: Vec<&'n BoxNode>,
    /// Those whose light mixes with it.
    pub(super) lit: Vec<&'n BoxNode>,
    pub(super) backdrop: Vec<(&'n BoxNode, Behind)>,
}

impl<'n> Pending<'n> {
    pub(super) fn of(painter: &SharedPainter<'_>, node: &'n BoxNode) -> Self {
        let mut pending = Self::default();
        let (blend, backdrop) = inside(painter, node);
        if mixes_light(painter, node) {
            pending.lit.push(node);
        }
        pending.walk(painter, node, blend, backdrop);
        pending
    }

    /// The model property the effect is reported under: backdrop filters first.
    pub(super) fn property(&self) -> Option<&'static str> {
        if let Some((_, behind)) = self.backdrop.first() {
            Some(behind.property())
        } else if !self.blend.is_empty() {
            Some("blendMode")
        } else if !self.lit.is_empty() {
            Some("surfaceLightingBlend")
        } else {
            None
        }
    }

    fn walk(
        &mut self,
        painter: &SharedPainter<'_>,
        node: &'n BoxNode,
        blends: bool,
        filters: bool,
    ) {
        for child in &node.children {
            let (blend, backdrop) = reaches(painter, child);
            let (blend, backdrop) = (blends && blend, filters && backdrop);
            if !blend && !backdrop {
                continue;
            }
            let values = own(painter, child);
            if blend && values.and_then(blend_mode).is_some() {
                self.blend.push(child);
            }
            if backdrop
                && let Some(behind) =
                    values.and_then(|values| Behind::at(painter, child, values).ok()?)
            {
                self.backdrop.push((child, behind));
            }
            if blend && !isolates(painter, child) && mixes_light(painter, child) {
                self.lit.push(child);
            }
            let blend = blend && (values.is_none() || !isolates(painter, child));
            let backdrop = backdrop && !backdrop_root(painter, child);
            if blend || backdrop {
                self.walk(painter, child, blend, backdrop);
            }
        }
    }
}

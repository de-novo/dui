//! Fill layers painted over the content of a box (`foregroundLayers`: Android and Compose
//! `foreground`, Flutter `foregroundDecoration`).
//!
//! The layers are laid out like the box's `fillLayers`: each over its own origin and clip
//! box, with the box's rounded corners. Paint order places them after the box's descendants
//! (`paint_order`). A box split over columns or lines gets them on each part, cut where the
//! box is cut.

use super::{
    clips::with_clip,
    fragment_parts,
    painter::{SharedPainter, hidden},
    style_values::{Values, frame},
};
use crate::{RValue, RenderEnv, paint_order::Painted};
use gpui::Window;

/// Whether `foregroundLayers` is drawn, and why not. `None` for other properties.
pub(crate) fn support(
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    (property == "foregroundLayers").then(|| match values.get(property) {
        None => Ok(()),
        Some(RValue::Keyword(keyword)) if matches!(keyword.as_str(), "none" | "border") => Ok(()),
        Some(RValue::FillLayers(layers)) => {
            crate::fill_layers::unsupported_layer(layers, env).map_or(Ok(()), Err)
        }
        Some(_) => Err("expected none, border or a fill layer list"),
    })
}

impl<'a> SharedPainter<'a> {
    /// Paints the foreground layers of a box over what is painted already.
    pub(super) fn paint_foreground(&self, of: &Painted<'a>, window: &mut Window) {
        let node = of.node;
        let values = self.values(node);
        if hidden(&values) {
            return;
        }
        let layers = values.get("foregroundLayers");
        let draw = |part: &dui_layout::BoxNode, window: &mut Window| {
            if let Some(RValue::FillLayers(layers)) = layers {
                crate::fill_layers::paint(
                    of.opacity,
                    frame(part),
                    layers,
                    &values,
                    self.env,
                    window,
                );
            } else if matches!(layers, Some(RValue::Keyword(name)) if name == "border") {
                self.paint_border_lines(part, &values, of.opacity, window);
            }
        };
        let clone = super::style_values::keyword(&values, "boxDecorationBreak") == Some("clone");
        let Some(last) = node
            .inline_fragments
            .len()
            .checked_sub(1)
            .filter(|&last| last > 0)
        else {
            if node.block_fragments.is_empty() {
                with_clip(window, frame(node), Default::default(), |window| {
                    draw(node, window)
                });
            }
            for index in 0..node.block_fragments.len() {
                let (part, visible) = fragment_parts::block_part(node, index, clone);
                with_clip(window, visible, Default::default(), |window| {
                    draw(&part, window)
                });
            }
            return;
        };
        for index in 0..=last {
            let (part, visible) = fragment_parts::inline_part(node, index, clone);
            let mask = crate::transform::local_mask(window);
            let clip = if clone {
                mask
            } else {
                fragment_parts::inline_clip(
                    &node.inline_fragments[index],
                    visible,
                    mask,
                    window.scale_factor(),
                )
            };
            with_clip(window, clip, Default::default(), |window| {
                draw(&part, window)
            });
        }
    }
}
